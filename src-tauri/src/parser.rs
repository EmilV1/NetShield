use crate::models::{ServerNode, VpnProtocol};
use base64::{engine::general_purpose, Engine as _};
use serde_json::{json, Value};
use std::collections::HashMap;
use url::Url;
use uuid::Uuid;

pub fn decode_base64_flexible(input: &str) -> Option<Vec<u8>> {
    let cleaned: String = input
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if cleaned.is_empty() {
        return None;
    }

    let normalized = cleaned.replace('-', "+").replace('_', "/");
    let pad = (4 - (normalized.len() % 4)) % 4;
    let padded = format!("{normalized}{}", "=".repeat(pad));

    general_purpose::STANDARD
        .decode(padded.as_bytes())
        .or_else(|_| general_purpose::URL_SAFE_NO_PAD.decode(cleaned.as_bytes()))
        .or_else(|_| general_purpose::STANDARD_NO_PAD.decode(cleaned.as_bytes()))
        .ok()
}

pub fn percent_decode(s: &str) -> String {
    url::form_urlencoded::parse(format!("k={}", s.replace('+', "%2B")).as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
        .unwrap_or_else(|| s.to_string())
}

fn query_map(url: &Url) -> HashMap<String, String> {
    url.query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

pub fn parse_share_uri(raw: &str, subscription_id: Option<String>) -> Result<ServerNode, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Пустая ссылка".to_string());
    }
    if trimmed.starts_with("vless://") {
        parse_vless(trimmed, subscription_id)
    } else if trimmed.starts_with("vmess://") {
        parse_vmess(trimmed, subscription_id)
    } else if trimmed.starts_with("trojan://") {
        parse_trojan(trimmed, subscription_id)
    } else if trimmed.starts_with("ss://") {
        parse_shadowsocks(trimmed, subscription_id)
    } else {
        Err(format!(
            "Неподдерживаемый протокол: {}",
            trimmed.chars().take(24).collect::<String>()
        ))
    }
}

fn parse_vless(raw: &str, subscription_id: Option<String>) -> Result<ServerNode, String> {
    let url = Url::parse(raw).map_err(|e| format!("Некорректная VLESS ссылка: {e}"))?;
    let uuid = percent_decode(url.username());
    let address = url
        .host_str()
        .ok_or_else(|| "Отсутствует хост в VLESS ссылке".to_string())?
        .trim_matches(|c| c == '[' || c == ']')
        .to_string();
    let port = url.port().unwrap_or(443);
    let q = query_map(&url);

    let name = url
        .fragment()
        .map(percent_decode)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{address}:{port}"));

    let params = json!({
        "uuid": uuid,
        "encryption": q.get("encryption").cloned().unwrap_or_else(|| "none".to_string()),
        "flow": q.get("flow").cloned().unwrap_or_default(),
        "security": q.get("security").cloned().unwrap_or_else(|| "none".to_string()),
        "network": q.get("type").cloned().unwrap_or_else(|| "tcp".to_string()),
        "sni": q.get("sni").cloned().unwrap_or_default(),
        "fp": q.get("fp").cloned().unwrap_or_else(|| "chrome".to_string()),
        "pbk": q.get("pbk").cloned().unwrap_or_default(),
        "sid": q.get("sid").cloned().unwrap_or_default(),
        "spx": q.get("spx").cloned().unwrap_or_default(),
        "alpn": q.get("alpn").cloned().unwrap_or_default(),
        "path": q.get("path").cloned().unwrap_or_default(),
        "host": q.get("host").cloned().unwrap_or_default(),
        "serviceName": q.get("serviceName").cloned().unwrap_or_default(),
        "mode": q.get("mode").cloned().unwrap_or_default(),
        "headerType": q.get("headerType").cloned().unwrap_or_default(),
        "insecure": q.get("allowInsecure").map(|v| v == "1" || v == "true").unwrap_or(false),
    });

    Ok(ServerNode {
        id: Uuid::new_v4().to_string(),
        name,
        protocol: VpnProtocol::Vless,
        address,
        port,
        raw_uri: raw.to_string(),
        subscription_id,
        ping_ms: None,
        params,
    })
}

fn parse_vmess(raw: &str, subscription_id: Option<String>) -> Result<ServerNode, String> {
    let encoded = raw.trim_start_matches("vmess://");
    let decoded = decode_base64_flexible(encoded)
        .ok_or_else(|| "Ошибка декодирования Base64 в VMess ссылке".to_string())?;
    let text = String::from_utf8(decoded)
        .map_err(|_| "VMess JSON не в UTF-8 кодировке".to_string())?;
    let v: Value = serde_json::from_str(&text)
        .map_err(|e| format!("Некорректный JSON внутри VMess ссылки: {e}"))?;

    let address = v
        .get("add")
        .and_then(|x| x.as_str())
        .ok_or_else(|| "Отсутствует поле add в VMess".to_string())?
        .to_string();
    let port = match v.get("port") {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(443) as u16,
        Some(Value::String(s)) => s.parse::<u16>().unwrap_or(443),
        _ => 443,
    };
    let aid = match v.get("aid") {
        Some(Value::Number(n)) => n.as_u64().unwrap_or(0) as u16,
        Some(Value::String(s)) => s.parse::<u16>().unwrap_or(0),
        _ => 0,
    };
    let name = v
        .get("ps")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{address}:{port}"));

    let tls_val = v.get("tls").and_then(|x| x.as_str()).unwrap_or("");
    let security = if tls_val.eq_ignore_ascii_case("tls") {
        "tls"
    } else {
        "none"
    };

    let params = json!({
        "uuid": v.get("id").and_then(|x| x.as_str()).unwrap_or(""),
        "alterId": aid,
        "cipher": v.get("scy").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).unwrap_or("auto"),
        "network": v.get("net").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).unwrap_or("tcp"),
        "security": security,
        "sni": v.get("sni").and_then(|x| x.as_str()).unwrap_or(""),
        "host": v.get("host").and_then(|x| x.as_str()).unwrap_or(""),
        "path": v.get("path").and_then(|x| x.as_str()).unwrap_or(""),
        "headerType": v.get("type").and_then(|x| x.as_str()).unwrap_or("none"),
        "alpn": v.get("alpn").and_then(|x| x.as_str()).unwrap_or(""),
        "fp": v.get("fp").and_then(|x| x.as_str()).unwrap_or(""),
    });

    Ok(ServerNode {
        id: Uuid::new_v4().to_string(),
        name,
        protocol: VpnProtocol::Vmess,
        address,
        port,
        raw_uri: raw.to_string(),
        subscription_id,
        ping_ms: None,
        params,
    })
}

fn parse_trojan(raw: &str, subscription_id: Option<String>) -> Result<ServerNode, String> {
    let url = Url::parse(raw).map_err(|e| format!("Некорректная Trojan ссылка: {e}"))?;
    let password = percent_decode(url.username());
    let address = url
        .host_str()
        .ok_or_else(|| "Отсутствует хост в Trojan ссылке".to_string())?
        .trim_matches(|c| c == '[' || c == ']')
        .to_string();
    let port = url.port().unwrap_or(443);
    let q = query_map(&url);

    let name = url
        .fragment()
        .map(percent_decode)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{address}:{port}"));

    let params = json!({
        "password": password,
        "security": q.get("security").cloned().unwrap_or_else(|| "tls".to_string()),
        "network": q.get("type").cloned().unwrap_or_else(|| "tcp".to_string()),
        "sni": q.get("sni").cloned().unwrap_or_else(|| address.clone()),
        "fp": q.get("fp").cloned().unwrap_or_else(|| "chrome".to_string()),
        "pbk": q.get("pbk").cloned().unwrap_or_default(),
        "sid": q.get("sid").cloned().unwrap_or_default(),
        "alpn": q.get("alpn").cloned().unwrap_or_default(),
        "path": q.get("path").cloned().unwrap_or_default(),
        "host": q.get("host").cloned().unwrap_or_default(),
        "serviceName": q.get("serviceName").cloned().unwrap_or_default(),
        "insecure": q.get("allowInsecure").map(|v| v == "1" || v == "true").unwrap_or(false),
    });

    Ok(ServerNode {
        id: Uuid::new_v4().to_string(),
        name,
        protocol: VpnProtocol::Trojan,
        address,
        port,
        raw_uri: raw.to_string(),
        subscription_id,
        ping_ms: None,
        params,
    })
}

fn parse_shadowsocks(raw: &str, subscription_id: Option<String>) -> Result<ServerNode, String> {
    let without_scheme = raw.trim_start_matches("ss://");
    let (main_part, fragment) = match without_scheme.split_once('#') {
        Some((m, f)) => (m, Some(percent_decode(f))),
        None => (without_scheme, None),
    };
    let main_no_query = main_part.split('?').next().unwrap_or(main_part);

    let (method, password, address, port) = if let Some((userinfo, hostport)) = main_no_query.split_once('@') {
        let cred = if userinfo.contains(':') {
            percent_decode(userinfo)
        } else {
            let bytes = decode_base64_flexible(userinfo)
                .ok_or_else(|| "Ошибка декодирования Base64 учётных данных Shadowsocks".to_string())?;
            String::from_utf8(bytes)
                .map_err(|_| "Учётные данные Shadowsocks не UTF-8".to_string())?
        };
        let (method, password) = cred
            .split_once(':')
            .ok_or_else(|| "Ожидался формат method:password в ss://".to_string())?;
        let (host, port) = split_host_port(hostport)?;
        (method.to_string(), password.to_string(), host, port)
    } else {
        let bytes = decode_base64_flexible(main_no_query)
            .ok_or_else(|| "Ошибка декодирования Base64 Shadowsocks ссылки".to_string())?;
        let decoded = String::from_utf8(bytes)
            .map_err(|_| "Shadowsocks ссылка не UTF-8".to_string())?;
        let (cred, hostport) = decoded
            .split_once('@')
            .ok_or_else(|| "Некорректный формат ss://".to_string())?;
        let (method, password) = cred
            .split_once(':')
            .ok_or_else(|| "Ожидался формат method:password в ss://".to_string())?;
        let (host, port) = split_host_port(hostport)?;
        (method.to_string(), password.to_string(), host, port)
    };

    let name = fragment
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("{address}:{port}"));

    Ok(ServerNode {
        id: Uuid::new_v4().to_string(),
        name,
        protocol: VpnProtocol::Shadowsocks,
        address,
        port,
        raw_uri: raw.to_string(),
        subscription_id,
        ping_ms: None,
        params: json!({
            "method": method,
            "password": password,
        }),
    })
}

fn split_host_port(hostport: &str) -> Result<(String, u16), String> {
    let trimmed = hostport.trim().trim_end_matches('/');
    if trimmed.starts_with('[') {
        let end = trimmed
            .find(']')
            .ok_or_else(|| "Некорректный IPv6 адрес".to_string())?;
        let host = trimmed[1..end].to_string();
        let port_str = trimmed[end + 1..].trim_start_matches(':');
        let port = port_str
            .parse::<u16>()
            .map_err(|_| format!("Некорректный порт: {port_str}"))?;
        Ok((host, port))
    } else {
        let (host, port_str) = trimmed
            .rsplit_once(':')
            .ok_or_else(|| format!("Отсутствует порт в адресе: {trimmed}"))?;
        let port = port_str
            .parse::<u16>()
            .map_err(|_| format!("Некорректный порт: {port_str}"))?;
        Ok((host.to_string(), port))
    }
}

pub fn parse_multiple_uris(text: &str, subscription_id: Option<String>) -> Vec<ServerNode> {
    let candidate_text = if text.contains("://") {
        text.to_string()
    } else if let Some(bytes) = decode_base64_flexible(text) {
        String::from_utf8(bytes).unwrap_or_else(|_| text.to_string())
    } else {
        text.to_string()
    };

    let mut nodes = Vec::new();
    for line in candidate_text.lines() {
        let l = line.trim();
        if l.starts_with("vless://")
            || l.starts_with("vmess://")
            || l.starts_with("trojan://")
            || l.starts_with("ss://")
        {
            if let Ok(node) = parse_share_uri(l, subscription_id.clone()) {
                nodes.push(node);
            }
        }
    }
    nodes
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct SubscriptionUserInfo {
    pub upload: Option<u64>,
    pub download: Option<u64>,
    pub total: Option<u64>,
    pub expire: Option<i64>,
}

pub fn parse_subscription_userinfo(header: &str) -> SubscriptionUserInfo {
    let mut info = SubscriptionUserInfo::default();
    for part in header.split(';') {
        if let Some((k, v)) = part.trim().split_once('=') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            match key.as_str() {
                "upload" => info.upload = val.parse::<u64>().ok(),
                "download" => info.download = val.parse::<u64>().ok(),
                "total" => info.total = val.parse::<u64>().ok(),
                "expire" => info.expire = val.parse::<i64>().ok(),
                _ => {}
            }
        }
    }
    info
}

pub fn parse_profile_title(header: &str) -> Option<String> {
    let trimmed = header.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(b64) = trimmed.strip_prefix("base64:") {
        if let Some(bytes) = decode_base64_flexible(b64) {
            if let Ok(s) = String::from_utf8(bytes) {
                let s = s.trim();
                if !s.is_empty() {
                    return Some(s.to_string());
                }
            }
        }
    }
    Some(percent_decode(trimmed))
}

pub struct FetchedSubscription {
    pub title: Option<String>,
    pub userinfo: SubscriptionUserInfo,
    pub servers: Vec<ServerNode>,
}

pub fn normalize_subscription_url(input: &str) -> String {
    let mut s = input.trim().to_string();
    let prefixes = [
        "happ://add/",
        "happ://import/",
        "v2raytun://import/",
        "hiddify://import/",
        "v2box://import/",
    ];
    let lower = s.to_lowercase();
    for prefix in prefixes {
        if lower.starts_with(prefix) {
            s = s[prefix.len()..].trim().to_string();
            break;
        }
    }
    let s_lower = s.to_lowercase();
    if s_lower.starts_with("https%3a%2f%2f") || s_lower.starts_with("http%3a%2f%2f") {
        s = percent_decode(&s);
    }
    s
}

fn extract_outbound_endpoint(outbound: &Value) -> (String, u16) {
    if let Some(settings) = outbound.get("settings") {
        if let Some(vnext) = settings.get("vnext").and_then(|v| v.as_array()).and_then(|a| a.first()) {
            let addr = vnext.get("address").and_then(|v| v.as_str()).unwrap_or("0.0.0.0");
            let port = vnext.get("port").and_then(|v| v.as_u64()).unwrap_or(443) as u16;
            return (addr.to_string(), port);
        }
        if let Some(srv) = settings.get("servers").and_then(|v| v.as_array()).and_then(|a| a.first()) {
            let addr = srv.get("address").and_then(|v| v.as_str()).unwrap_or("0.0.0.0");
            let port = srv.get("port").and_then(|v| v.as_u64()).unwrap_or(443) as u16;
            return (addr.to_string(), port);
        }
        if let Some(addr) = settings.get("address").and_then(|v| v.as_str()) {
            let port = settings.get("port").and_then(|v| v.as_u64()).unwrap_or(443) as u16;
            return (addr.to_string(), port);
        }
    }
    ("0.0.0.0".to_string(), 443)
}

fn parse_single_xray_json_obj(
    obj: &Value,
    idx: usize,
    subscription_id: Option<String>,
) -> Option<ServerNode> {
    let outbounds = obj.get("outbounds")?.as_array()?;
    let primary = outbounds.iter().find(|ob| {
        let proto = ob
            .get("protocol")
            .and_then(|p| p.as_str())
            .unwrap_or("")
            .to_lowercase();
        !proto.is_empty() && !matches!(proto.as_str(), "freedom" | "blackhole" | "dns" | "loopback")
    })?;

    let display_protocol = primary
        .get("protocol")
        .and_then(|p| p.as_str())
        .unwrap_or("xray")
        .to_lowercase();

    let (address, port) = extract_outbound_endpoint(primary);
    let name = obj
        .get("remarks")
        .and_then(|r| r.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("Server {}", idx + 1));

    Some(ServerNode {
        id: Uuid::new_v4().to_string(),
        name,
        protocol: VpnProtocol::XrayJson,
        address,
        port,
        raw_uri: String::new(),
        subscription_id,
        ping_ms: None,
        params: json!({
            "xray_config": obj,
            "display_protocol": display_protocol,
        }),
    })
}

pub fn parse_xray_json_subscription(value: &Value, subscription_id: Option<String>) -> Vec<ServerNode> {
    let mut nodes = Vec::new();
    match value {
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                if let Some(node) = parse_single_xray_json_obj(item, idx, subscription_id.clone()) {
                    nodes.push(node);
                }
            }
        }
        Value::Object(_) => {
            if let Some(node) = parse_single_xray_json_obj(value, 0, subscription_id) {
                nodes.push(node);
            }
        }
        _ => {}
    }
    nodes
}

pub async fn fetch_subscription(
    url: &str,
    subscription_id: &str,
) -> Result<FetchedSubscription, String> {
    let normalized_url = normalize_subscription_url(url);
    if !normalized_url.starts_with("http://") && !normalized_url.starts_with("https://") {
        return Err(format!(
            "Некорректная ссылка подписки: ожидается http:// или https:// (получено: {})",
            normalized_url.chars().take(48).collect::<String>()
        ));
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("Happ/4.3.0")
        .build()
        .map_err(|e| format!("Ошибка HTTP-клиента: {e}"))?;

    let resp = client
        .get(&normalized_url)
        .send()
        .await
        .map_err(|e| format!("Не удалось загрузить подписку: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Сервер подписки вернул HTTP {}", resp.status()));
    }

    let userinfo = resp
        .headers()
        .get("subscription-userinfo")
        .and_then(|v| v.to_str().ok())
        .map(parse_subscription_userinfo)
        .unwrap_or_default();

    let title = resp
        .headers()
        .get("profile-title")
        .and_then(|v| v.to_str().ok())
        .and_then(parse_profile_title);

    let body = resp
        .text()
        .await
        .map_err(|e| format!("Ошибка чтения ответа подписки: {e}"))?;

    let trimmed = body.trim_start();
    let servers = if trimmed.starts_with('[') || trimmed.starts_with('{') {
        if let Ok(json_val) = serde_json::from_str::<Value>(trimmed) {
            let parsed = parse_xray_json_subscription(&json_val, Some(subscription_id.to_string()));
            if !parsed.is_empty() {
                parsed
            } else {
                parse_multiple_uris(&body, Some(subscription_id.to_string()))
            }
        } else {
            parse_multiple_uris(&body, Some(subscription_id.to_string()))
        }
    } else {
        parse_multiple_uris(&body, Some(subscription_id.to_string()))
    };

    if servers.is_empty() {
        return Err("В ответе подписки не найдено ни одного поддерживаемого сервера (vless/vmess/trojan/ss/xray json)".to_string());
    }

    Ok(FetchedSubscription {
        title,
        userinfo,
        servers,
    })
}
