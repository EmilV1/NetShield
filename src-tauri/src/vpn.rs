use crate::models::{
    AppSettings, RuleAction, RuleMatchType, RoutingRule, ServerNode, SplitTunnelConfig,
    SplitTunnelMode, VpnProtocol,
};
use serde_json::{json, Value};
use std::net::IpAddr;
use std::time::{Duration, Instant};
use tokio::net::{lookup_host, TcpStream};

pub fn build_xray_config(
    node: &ServerNode,
    settings: &AppSettings,
    routing_rules: &[RoutingRule],
) -> Value {
    let netshield_inbounds = json!([
        {
            "tag": "socks-in",
            "port": settings.socks_port,
            "listen": "127.0.0.1",
            "protocol": "socks",
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls", "quic"],
                "routeOnly": false
            },
            "settings": {
                "auth": "noauth",
                "udp": true
            }
        },
        {
            "tag": "http-in",
            "port": settings.http_port,
            "listen": "127.0.0.1",
            "protocol": "http",
            "sniffing": {
                "enabled": true,
                "destOverride": ["http", "tls", "quic"],
                "routeOnly": false
            },
            "settings": {
                "allowTransparent": false
            }
        }
    ]);

    if node.protocol == VpnProtocol::XrayJson {
        if let Some(raw_cfg) = node.params.get("xray_config").and_then(|v| v.as_object()) {
            let mut cfg = raw_cfg.clone();
            cfg.remove("remarks");
            cfg.remove("meta");
            cfg.insert("inbounds".to_string(), netshield_inbounds);

            // Ensure direct & block outbounds exist
            let outbounds = cfg
                .entry("outbounds".to_string())
                .or_insert_with(|| json!([]));
            if let Some(arr) = outbounds.as_array_mut() {
                let has_direct = arr
                    .iter()
                    .any(|o| o.get("tag").and_then(|t| t.as_str()) == Some("direct"));
                if !has_direct {
                    arr.push(json!({
                        "tag": "direct",
                        "protocol": "freedom",
                        "settings": { "domainStrategy": "UseIP" }
                    }));
                }
                let has_block = arr
                    .iter()
                    .any(|o| o.get("tag").and_then(|t| t.as_str()) == Some("block"));
                if !has_block {
                    arr.push(json!({
                        "tag": "block",
                        "protocol": "blackhole",
                        "settings": { "response": { "type": "http" } }
                    }));
                }
            }

            // Prepend user custom routing rules (and private LAN bypass if enabled)
            let mut prefix_rules: Vec<Value> = Vec::new();
            for r in routing_rules.iter().filter(|r| r.enabled) {
                let pattern = r.pattern.trim();
                if pattern.is_empty() {
                    continue;
                }
                let outbound_tag = match r.action {
                    RuleAction::Proxy => "proxy",
                    RuleAction::Direct => "direct",
                    RuleAction::Block => "block",
                };
                let key = match r.match_type {
                    RuleMatchType::Domain => "domain",
                    RuleMatchType::Ip => "ip",
                };
                prefix_rules.push(json!({
                    "type": "field",
                    key: [pattern],
                    "outboundTag": outbound_tag
                }));
            }
            if settings.bypass_lan {
                prefix_rules.push(json!({
                    "type": "field",
                    "ip": ["geoip:private"],
                    "outboundTag": "direct"
                }));
            }

            if !prefix_rules.is_empty() {
                let routing = cfg
                    .entry("routing".to_string())
                    .or_insert_with(|| json!({ "domainStrategy": "IPIfNonMatch", "rules": [] }));
                if let Some(rules_val) = routing.as_object_mut().and_then(|m| {
                    Some(m.entry("rules".to_string()).or_insert_with(|| json!([])))
                }) {
                    if let Some(existing) = rules_val.as_array_mut() {
                        prefix_rules.append(existing);
                        *existing = prefix_rules;
                    }
                }
            }

            return Value::Object(cfg);
        }
    }

    let mut rules: Vec<Value> = Vec::new();

    // Custom user rules
    for r in routing_rules.iter().filter(|r| r.enabled) {
        let pattern = r.pattern.trim();
        if pattern.is_empty() {
            continue;
        }
        let outbound_tag = match r.action {
            RuleAction::Proxy => "proxy",
            RuleAction::Direct => "direct",
            RuleAction::Block => "block",
        };
        let key = match r.match_type {
            RuleMatchType::Domain => "domain",
            RuleMatchType::Ip => "ip",
        };
        rules.push(json!({
            "type": "field",
            key: [pattern],
            "outboundTag": outbound_tag
        }));
    }

    if settings.bypass_lan {
        rules.push(json!({
            "type": "field",
            "ip": ["geoip:private"],
            "outboundTag": "direct"
        }));
    }

    if settings.bypass_ru {
        rules.push(json!({
            "type": "field",
            "domain": ["geosite:category-ru"],
            "outboundTag": "direct"
        }));
        rules.push(json!({
            "type": "field",
            "ip": ["geoip:ru"],
            "outboundTag": "direct"
        }));
    }

    // Fallback to proxy
    rules.push(json!({
        "type": "field",
        "network": "tcp,udp",
        "outboundTag": "proxy"
    }));

    json!({
        "log": {
            "loglevel": "warning"
        },
        "inbounds": netshield_inbounds,
        "outbounds": [
            build_xray_outbound(node),
            {
                "tag": "direct",
                "protocol": "freedom",
                "settings": {
                    "domainStrategy": "UseIP"
                }
            },
            {
                "tag": "block",
                "protocol": "blackhole",
                "settings": {
                    "response": { "type": "http" }
                }
            }
        ],
        "routing": {
            "domainStrategy": "IPIfNonMatch",
            "rules": rules
        }
    })
}

pub fn extract_xray_outbound_hosts(node: &ServerNode) -> Vec<String> {
    let mut hosts = Vec::new();
    if node.protocol == VpnProtocol::XrayJson {
        if let Some(outbounds) = node
            .params
            .get("xray_config")
            .and_then(|c| c.get("outbounds"))
            .and_then(|o| o.as_array())
        {
            for ob in outbounds {
                let proto = ob
                    .get("protocol")
                    .and_then(|p| p.as_str())
                    .unwrap_or("")
                    .to_lowercase();
                if matches!(proto.as_str(), "freedom" | "blackhole" | "dns" | "loopback") {
                    continue;
                }
                if let Some(settings) = ob.get("settings") {
                    if let Some(arr) = settings.get("vnext").and_then(|v| v.as_array()) {
                        for item in arr {
                            if let Some(a) = item.get("address").and_then(|x| x.as_str()) {
                                if !a.is_empty() && !hosts.contains(&a.to_string()) {
                                    hosts.push(a.to_string());
                                }
                            }
                        }
                    }
                    if let Some(arr) = settings.get("servers").and_then(|v| v.as_array()) {
                        for item in arr {
                            if let Some(a) = item.get("address").and_then(|x| x.as_str()) {
                                if !a.is_empty() && !hosts.contains(&a.to_string()) {
                                    hosts.push(a.to_string());
                                }
                            }
                        }
                    }
                    if let Some(a) = settings.get("address").and_then(|x| x.as_str()) {
                        if !a.is_empty() && !hosts.contains(&a.to_string()) {
                            hosts.push(a.to_string());
                        }
                    }
                }
            }
        }
    }
    if hosts.is_empty() && !node.address.is_empty() && node.address != "0.0.0.0" {
        hosts.push(node.address.clone());
    }
    hosts
}

fn str_param<'a>(params: &'a Value, key: &str) -> &'a str {
    params.get(key).and_then(|v| v.as_str()).unwrap_or("")
}

fn build_xray_outbound(node: &ServerNode) -> Value {
    let p = &node.params;
    let stream_settings = build_xray_stream_settings(node);

    match node.protocol {
        VpnProtocol::Vless => {
            let flow = str_param(p, "flow");
            let enc_raw = str_param(p, "encryption");
            let encryption = if enc_raw.is_empty() { "none" } else { enc_raw };
            let mut user = json!({
                "id": str_param(p, "uuid"),
                "encryption": encryption
            });
            if !flow.is_empty() {
                user["flow"] = json!(flow);
            }
            json!({
                "tag": "proxy",
                "protocol": "vless",
                "settings": {
                    "vnext": [{
                        "address": node.address,
                        "port": node.port,
                        "users": [user]
                    }]
                },
                "streamSettings": stream_settings
            })
        }
        VpnProtocol::Vmess => {
            let alter_id = p.get("alterId").and_then(|v| v.as_u64()).unwrap_or(0);
            let cipher = str_param(p, "cipher");
            json!({
                "tag": "proxy",
                "protocol": "vmess",
                "settings": {
                    "vnext": [{
                        "address": node.address,
                        "port": node.port,
                        "users": [{
                            "id": str_param(p, "uuid"),
                            "alterId": alter_id,
                            "security": if cipher.is_empty() { "auto" } else { cipher }
                        }]
                    }]
                },
                "streamSettings": stream_settings
            })
        }
        VpnProtocol::Trojan => {
            json!({
                "tag": "proxy",
                "protocol": "trojan",
                "settings": {
                    "servers": [{
                        "address": node.address,
                        "port": node.port,
                        "password": str_param(p, "password")
                    }]
                },
                "streamSettings": stream_settings
            })
        }
        VpnProtocol::Shadowsocks => {
            json!({
                "tag": "proxy",
                "protocol": "shadowsocks",
                "settings": {
                    "servers": [{
                        "address": node.address,
                        "port": node.port,
                        "method": str_param(p, "method"),
                        "password": str_param(p, "password")
                    }]
                },
                "streamSettings": {
                    "network": "tcp"
                }
            })
        }
        VpnProtocol::XrayJson => {
            // Unreachable in normal flow because build_xray_config handles XrayJson directly.
            json!({
                "tag": "proxy",
                "protocol": "freedom",
                "settings": {}
            })
        }
    }
}

fn build_xray_stream_settings(node: &ServerNode) -> Value {
    let p = &node.params;
    let raw_net = str_param(p, "network");
    let network = if raw_net.is_empty() { "tcp" } else { raw_net };
    let security = str_param(p, "security");
    let sni = {
        let s = str_param(p, "sni");
        if s.is_empty() {
            node.address.as_str()
        } else {
            s
        }
    };
    let fp = {
        let f = str_param(p, "fp");
        if f.is_empty() { "chrome" } else { f }
    };
    let alpn_raw = str_param(p, "alpn");
    let alpn: Vec<&str> = alpn_raw
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let insecure = p.get("insecure").and_then(|v| v.as_bool()).unwrap_or(false);

    let mut stream = json!({
        "network": network
    });

    if security == "reality" {
        let mut reality = json!({
            "show": false,
            "fingerprint": fp,
            "serverName": sni,
            "publicKey": str_param(p, "pbk"),
            "shortId": str_param(p, "sid")
        });
        let spx = str_param(p, "spx");
        if !spx.is_empty() {
            reality["spiderX"] = json!(spx);
        }
        stream["security"] = json!("reality");
        stream["realitySettings"] = reality;
    } else if security == "tls" {
        let mut tls = json!({
            "serverName": sni,
            "allowInsecure": insecure,
            "fingerprint": fp
        });
        if !alpn.is_empty() {
            tls["alpn"] = json!(alpn);
        }
        stream["security"] = json!("tls");
        stream["tlsSettings"] = tls;
    } else {
        stream["security"] = json!("none");
    }

    let path = str_param(p, "path");
    let host = str_param(p, "host");
    let service_name = str_param(p, "serviceName");
    let mode = str_param(p, "mode");
    let header_type = str_param(p, "headerType");

    match network {
        "ws" => {
            let mut ws = json!({
                "path": if path.is_empty() { "/" } else { path }
            });
            if !host.is_empty() {
                ws["headers"] = json!({ "Host": host });
            }
            stream["wsSettings"] = ws;
        }
        "grpc" => {
            stream["grpcSettings"] = json!({
                "serviceName": service_name,
                "multiMode": mode == "multi"
            });
        }
        "httpupgrade" => {
            let mut hu = json!({
                "path": if path.is_empty() { "/" } else { path }
            });
            if !host.is_empty() {
                hu["host"] = json!(host);
            }
            stream["httpupgradeSettings"] = hu;
        }
        "xhttp" | "splithttp" => {
            let mut xh = json!({
                "path": if path.is_empty() { "/" } else { path }
            });
            if !host.is_empty() {
                xh["host"] = json!(host);
            }
            if !mode.is_empty() {
                xh["mode"] = json!(mode);
            }
            stream["xhttpSettings"] = xh;
        }
        "tcp" if header_type == "http" => {
            stream["tcpSettings"] = json!({
                "header": {
                    "type": "http",
                    "request": {
                        "path": [if path.is_empty() { "/" } else { path }],
                        "headers": {
                            "Host": if host.is_empty() { vec![] } else { vec![host] }
                        }
                    }
                }
            });
        }
        _ => {}
    }

    stream
}

/// Generates a sing-box 1.12.x configuration that routes TUN traffic into Xray's local SOCKS5 port.
pub fn build_singbox_tun_config(
    socks_port: u16,
    vpn_server_ip: Option<&str>,
    split_tunnel: &SplitTunnelConfig,
) -> Value {
    let mut rules: Vec<Value> = vec![
        json!({ "action": "sniff" }),
        json!({ "protocol": "dns", "action": "hijack-dns" }),
        json!({
            "process_name": ["xray.exe", "sing-box.exe", "netshield.exe"],
            "outbound": "direct"
        }),
        json!({
            "ip_is_private": true,
            "outbound": "direct"
        }),
    ];

    if let Some(ip) = vpn_server_ip {
        let trimmed = ip.trim();
        if !trimmed.is_empty() {
            if let Ok(addr) = trimmed.parse::<IpAddr>() {
                let cidr = match addr {
                    IpAddr::V4(_) => format!("{addr}/32"),
                    IpAddr::V6(_) => format!("{addr}/128"),
                };
                rules.push(json!({
                    "ip_cidr": [cidr],
                    "outbound": "direct"
                }));
            }
        }
    }

    let final_outbound = if split_tunnel.enabled && !split_tunnel.apps.is_empty() {
        let apps: Vec<String> = split_tunnel
            .apps
            .iter()
            .map(|a| a.trim().to_string())
            .filter(|a| !a.is_empty())
            .collect();
        if !apps.is_empty() {
            match split_tunnel.mode {
                SplitTunnelMode::Exclude => {
                    rules.push(json!({
                        "process_name": apps,
                        "outbound": "direct"
                    }));
                    "socks-out"
                }
                SplitTunnelMode::Include => {
                    rules.push(json!({
                        "process_name": apps,
                        "outbound": "socks-out"
                    }));
                    "direct"
                }
            }
        } else {
            "socks-out"
        }
    } else {
        "socks-out"
    };

    json!({
        "log": {
            "level": "warn",
            "timestamp": true
        },
        "dns": {
            "servers": [
                {
                    "tag": "remote-dns",
                    "type": "https",
                    "server": "1.1.1.1",
                    "detour": "socks-out"
                },
                {
                    "tag": "local-dns",
                    "type": "local"
                }
            ],
            "final": "remote-dns",
            "strategy": "ipv4_only"
        },
        "inbounds": [
            {
                "type": "tun",
                "tag": "tun-in",
                "interface_name": "netshield-tun",
                "address": ["172.19.0.1/30"],
                "auto_route": true,
                "strict_route": true,
                "stack": "mixed"
            }
        ],
        "outbounds": [
            {
                "type": "socks",
                "tag": "socks-out",
                "server": "127.0.0.1",
                "server_port": socks_port,
                "version": "5"
            },
            {
                "type": "direct",
                "tag": "direct"
            }
        ],
        "route": {
            "auto_detect_interface": true,
            "default_domain_resolver": "local-dns",
            "rules": rules,
            "final": final_outbound
        }
    })
}

pub async fn resolve_host_ips(host: &str) -> Vec<String> {
    if let Ok(ip) = host.trim().parse::<IpAddr>() {
        return vec![ip.to_string()];
    }
    let query = format!("{}:443", host.trim());
    let result = match tokio::time::timeout(Duration::from_secs(4), lookup_host(query)).await {
        Ok(Ok(addrs)) => {
            let mut ips: Vec<String> = Vec::new();
            for a in addrs {
                let s = a.ip().to_string();
                if !ips.contains(&s) {
                    ips.push(s);
                }
            }
            ips
        }
        _ => Vec::new(),
    };
    result
}

pub fn build_xray_ping_config(node: &ServerNode, http_port: u16) -> Value {
    let http_inbound = json!({
        "tag": "http-ping",
        "port": http_port,
        "listen": "127.0.0.1",
        "protocol": "http",
        "settings": {
            "allowTransparent": false
        }
    });

    if node.protocol == VpnProtocol::XrayJson {
        if let Some(raw_cfg) = node.params.get("xray_config").and_then(|v| v.as_object()) {
            let mut cfg = raw_cfg.clone();
            cfg.remove("remarks");
            cfg.remove("meta");
            cfg.insert("log".to_string(), json!({ "loglevel": "none" }));
            cfg.insert("inbounds".to_string(), json!([http_inbound]));
            return Value::Object(cfg);
        }
    }

    json!({
        "log": {
            "loglevel": "none"
        },
        "inbounds": [http_inbound],
        "outbounds": [build_xray_outbound(node)],
        "routing": {
            "domainStrategy": "AsIs",
            "rules": [
                {
                    "type": "field",
                    "network": "tcp,udp",
                    "outboundTag": "proxy"
                }
            ]
        }
    })
}

pub async fn http_proxy_ping(http_port: u16, timeout_ms: u64) -> Option<u32> {
    let proxy = reqwest::Proxy::all(format!("http://127.0.0.1:{http_port}")).ok()?;
    let client = reqwest::Client::builder()
        .proxy(proxy)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_millis(timeout_ms))
        .build()
        .ok()?;

    let urls = [
        "http://www.gstatic.com/generate_204",
        "http://cp.cloudflare.com/generate_204",
    ];
    for url in urls {
        let start = Instant::now();
        if let Ok(resp) = client.get(url).send().await {
            let code = resp.status().as_u16();
            if (200..400).contains(&code) {
                return Some(start.elapsed().as_millis().max(1) as u32);
            }
        }
    }
    None
}

struct PingChildCleanup {
    child: std::process::Child,
    cfg_path: std::path::PathBuf,
}

impl Drop for PingChildCleanup {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.cfg_path);
    }
}

pub async fn real_server_ping(node: &ServerNode, timeout_ms: u64) -> Option<u32> {
    use std::process::{Command, Stdio};

    let vpn_dir = crate::storage::vpn_resources_dir();
    let xray_exe = vpn_dir.join("xray.exe");
    if !xray_exe.exists() {
        return None;
    }

    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
        listener.local_addr().ok()?.port()
    };

    let temp_dir = std::env::temp_dir().join("netshield_ping");
    std::fs::create_dir_all(&temp_dir).ok()?;
    let cfg_path = temp_dir.join(format!("ping_{}.json", uuid::Uuid::new_v4()));
    let cfg = build_xray_ping_config(node, port);
    std::fs::write(&cfg_path, serde_json::to_string(&cfg).ok()?).ok()?;

    let mut cmd = Command::new(&xray_exe);
    cmd.args(["run", "-c", &cfg_path.to_string_lossy()])
        .env("XRAY_LOCATION_ASSET", &vpn_dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }

    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(_) => {
            let _ = std::fs::remove_file(&cfg_path);
            return None;
        }
    };
    let mut guard = PingChildCleanup { child, cfg_path };

    // Wait until local HTTP proxy port starts listening (up to 1500ms)
    let addr = format!("127.0.0.1:{port}");
    let mut ready = false;
    for _ in 0..60 {
        if let Ok(Some(_)) = guard.child.try_wait() {
            return None;
        }
        if tokio::time::timeout(Duration::from_millis(50), TcpStream::connect(&addr))
            .await
            .map(|r| r.is_ok())
            .unwrap_or(false)
        {
            ready = true;
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    if !ready {
        return None;
    }

    http_proxy_ping(port, timeout_ms).await
}

pub async fn tcp_ping(address: &str, port: u16, timeout_ms: u64) -> Option<u32> {
    let target = format!("{address}:{port}");
    let start = Instant::now();
    let res = tokio::time::timeout(Duration::from_millis(timeout_ms), TcpStream::connect(&target))
        .await;
    match res {
        Ok(Ok(_stream)) => Some(start.elapsed().as_millis().max(1) as u32),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
pub fn set_system_proxy(enabled: bool, http_port: u16) -> Result<(), String> {
    use windows_sys::Win32::Networking::WinInet::{
        InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
    };
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let key = hkcu
        .open_subkey_with_flags(
            r"Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            winreg::enums::KEY_SET_VALUE,
        )
        .map_err(|e| format!("Не удалось открыть реестр прокси: {e}"))?;

    if enabled {
        let server = format!("127.0.0.1:{http_port}");
        key.set_value("ProxyEnable", &1u32)
            .map_err(|e| format!("Ошибка записи ProxyEnable: {e}"))?;
        key.set_value("ProxyServer", &server)
            .map_err(|e| format!("Ошибка записи ProxyServer: {e}"))?;
        key.set_value(
            "ProxyOverride",
            &"localhost;127.*;10.*;172.16.*;192.168.*;<local>",
        )
        .map_err(|e| format!("Ошибка записи ProxyOverride: {e}"))?;
    } else {
        let _ = key.set_value("ProxyEnable", &0u32);
    }

    unsafe {
        InternetSetOptionW(std::ptr::null_mut(), INTERNET_OPTION_SETTINGS_CHANGED, std::ptr::null_mut(), 0);
        InternetSetOptionW(std::ptr::null_mut(), INTERNET_OPTION_REFRESH, std::ptr::null_mut(), 0);
    }

    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn set_system_proxy(_enabled: bool, _http_port: u16) -> Result<(), String> {
    Ok(())
}
