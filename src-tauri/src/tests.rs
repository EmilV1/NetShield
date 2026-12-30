use crate::models::{AppSettings, SplitTunnelConfig, SplitTunnelMode, VpnProtocol, ZapretGameFilter};
use crate::parser::{parse_share_uri, parse_subscription_userinfo};
use crate::storage::{vpn_resources_dir, zapret_resources_dir};
use crate::vpn::{build_singbox_tun_config, build_xray_config};
use crate::zapret::list_strategies;
use std::fs;
use std::process::Command;

#[test]
fn test_parse_vless_reality() {
    let uri = "vless://11111111-2222-3333-4444-555555555555@example.com:443?encryption=none&security=reality&sni=www.google.com&fp=chrome&pbk=abc123pbk&sid=deadbeef&flow=xtls-rprx-vision&type=tcp#DE%20Frankfurt";
    let node = parse_share_uri(uri, None).expect("vless should parse");
    assert_eq!(node.protocol, VpnProtocol::Vless);
    assert_eq!(node.address, "example.com");
    assert_eq!(node.port, 443);
    assert_eq!(node.name, "DE Frankfurt");
    assert_eq!(node.params["security"], "reality");
    assert_eq!(node.params["pbk"], "abc123pbk");
    assert_eq!(node.params["flow"], "xtls-rprx-vision");
}

#[test]
fn test_parse_trojan_and_ss() {
    let trojan = "trojan://secretpass@tr.example.com:8443?security=tls&sni=cdn.example.com&type=ws&path=/ws#NL%201";
    let t = parse_share_uri(trojan, None).expect("trojan should parse");
    assert_eq!(t.protocol, VpnProtocol::Trojan);
    assert_eq!(t.port, 8443);
    assert_eq!(t.name, "NL 1");

    // base64("aes-256-gcm:mypassword") = "YWVzLTI1Ni1nY206bXlwYXNzd29yZA=="
    let ss = "ss://YWVzLTI1Ni1nY206bXlwYXNzd29yZA==@ss.example.com:8388#FI%20Helsinki";
    let s = parse_share_uri(ss, None).expect("ss should parse");
    assert_eq!(s.protocol, VpnProtocol::Shadowsocks);
    assert_eq!(s.params["method"], "aes-256-gcm");
    assert_eq!(s.params["password"], "mypassword");
}

#[test]
fn test_parse_vmess() {
    use base64::{engine::general_purpose, Engine as _};
    let payload = r#"{"v":"2","ps":"US East","add":"us.example.com","port":"443","id":"aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee","aid":"0","scy":"auto","net":"ws","type":"none","host":"us.example.com","path":"/vm","tls":"tls"}"#;
    let uri = format!("vmess://{}", general_purpose::STANDARD.encode(payload));
    let node = parse_share_uri(&uri, None).expect("vmess should parse");
    assert_eq!(node.protocol, VpnProtocol::Vmess);
    assert_eq!(node.name, "US East");
    assert_eq!(node.port, 443);
    assert_eq!(node.params["security"], "tls");
}

#[test]
fn test_parse_subscription_userinfo() {
    let info = parse_subscription_userinfo("upload=100; download=200; total=1000; expire=1800000000");
    assert_eq!(info.upload, Some(100));
    assert_eq!(info.download, Some(200));
    assert_eq!(info.total, Some(1000));
    assert_eq!(info.expire, Some(1800000000));
}

#[test]
fn test_zapret_bat_parsing() {
    use crate::models::YoutubeWsMode;
    use crate::zapret::{get_zapret_version, parse_bat_to_args_ex};

    assert_eq!(get_zapret_version(), "2.0.0");

    let list = list_strategies();
    assert_eq!(list.len(), 24, "expected 24 zapret 2.0.0 .bat strategies, got {:?}", list);

    let dir = zapret_resources_dir();
    let gf = ZapretGameFilter::default();

    let args1 = parse_bat_to_args_ex(
        &dir.join("general.bat"),
        &dir,
        &gf,
        &YoutubeWsMode::WsDisorder,
        true,
    )
    .expect("general.bat 2.0.0 should parse");
    assert_eq!(args1.first().map(|s| s.as_str()), Some("--chdir"));
    assert!(args1.iter().any(|a| a.starts_with("--wf-tcp-out=")));
    assert!(args1.iter().any(|a| a.contains("list-general.txt")));
    assert!(args1.iter().any(|a| a.contains("zapret-lib.lua")));
    assert!(args1.iter().any(|a| a.contains("GooglevideoWS")));
    assert!(!args1.iter().any(|a| a.contains("%BIN%")));
    assert!(!args1.iter().any(|a| a.contains("%LUA%")));
    assert!(!args1.iter().any(|a| a.contains("%GameFilterTCP%")));
    assert!(!args1.iter().any(|a| a.contains("%YoutubeWSOptions%")));
    assert!(!args1.iter().any(|a| a.contains("%YoutubeWSProfile%")));

    let args2 = parse_bat_to_args_ex(
        &dir.join("general (FAKE TLS AUTO).bat"),
        &dir,
        &gf,
        &YoutubeWsMode::Disabled,
        false,
    )
    .expect("general (FAKE TLS AUTO).bat 2.0.0 should parse");
    assert!(args2.iter().any(|a| a.contains("--lua-init=")));
    assert!(!args2.iter().any(|a| a.contains("GooglevideoWS")));
}

#[test]
fn test_xray_and_singbox_configs_validate_with_real_binaries() {
    let uri = "vless://11111111-2222-3333-4444-555555555555@1.2.3.4:443?encryption=none&security=reality&sni=www.google.com&fp=chrome&pbk=k8nQ8y8k2n4zG8Q8y8k2n4zG8Q8y8k2n4zG8Q8y8k2k&sid=01020304&flow=xtls-rprx-vision&type=tcp#Test";
    let node = parse_share_uri(uri, None).unwrap();
    let settings = AppSettings::default();
    let vpn_dir = vpn_resources_dir();

    // Validate Xray config
    let xray_cfg = build_xray_config(&node, &settings, &[]);
    let temp_dir = std::env::temp_dir().join("netshield_test");
    fs::create_dir_all(&temp_dir).unwrap();
    let xray_path = temp_dir.join("xray_test.json");
    fs::write(&xray_path, serde_json::to_string_pretty(&xray_cfg).unwrap()).unwrap();

    let xray_out = Command::new(vpn_dir.join("xray.exe"))
        .args(["run", "-test", "-c", &xray_path.to_string_lossy()])
        .env("XRAY_LOCATION_ASSET", &vpn_dir)
        .output()
        .expect("failed to execute xray.exe");
    assert!(
        xray_out.status.success(),
        "xray validation failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&xray_out.stdout),
        String::from_utf8_lossy(&xray_out.stderr)
    );

    // Validate sing-box 1.12.12 TUN config
    let split = SplitTunnelConfig {
        enabled: true,
        mode: SplitTunnelMode::Exclude,
        apps: vec!["steam.exe".to_string()],
    };
    let sb_cfg = build_singbox_tun_config(settings.socks_port, Some("1.2.3.4"), &split);
    let sb_path = temp_dir.join("singbox_test.json");
    fs::write(&sb_path, serde_json::to_string_pretty(&sb_cfg).unwrap()).unwrap();

    let sb_out = Command::new(vpn_dir.join("sing-box.exe"))
        .args(["check", "-c", &sb_path.to_string_lossy()])
        .output()
        .expect("failed to execute sing-box.exe");
    assert!(
        sb_out.status.success(),
        "sing-box check failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&sb_out.stdout),
        String::from_utf8_lossy(&sb_out.stderr)
    );

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_normalize_subscription_url() {
    use crate::parser::normalize_subscription_url;
    assert_eq!(
        normalize_subscription_url("happ://add/https://example.com/sub/demoToken123"),
        "https://example.com/sub/demoToken123"
    );
    assert_eq!(
        normalize_subscription_url("v2raytun://import/https%3A%2F%2Fexample.com%2Fsub"),
        "https://example.com/sub"
    );
    assert_eq!(
        normalize_subscription_url("  https://example.com/sub  "),
        "https://example.com/sub"
    );
}

#[test]
fn test_parse_xray_json_subscription_and_validate() {
    use crate::parser::parse_xray_json_subscription;
    let raw = serde_json::json!([
        {
            "remarks": "DE Frankfurt",
            "meta": { "serverDescription": "test" },
            "log": { "loglevel": "warning" },
            "inbounds": [{ "port": 10808, "protocol": "socks", "tag": "socks" }],
            "outbounds": [
                {
                    "tag": "proxy",
                    "protocol": "vless",
                    "settings": {
                        "vnext": [{
                            "address": "1.2.3.4",
                            "port": 443,
                            "users": [{ "id": "11111111-2222-3333-4444-555555555555", "encryption": "none" }]
                        }]
                    },
                    "streamSettings": {
                        "network": "tcp",
                        "security": "reality",
                        "realitySettings": {
                            "serverName": "www.google.com",
                            "fingerprint": "chrome",
                            "publicKey": "k8nQ8y8k2n4zG8Q8y8k2n4zG8Q8y8k2n4zG8Q8y8k2k",
                            "shortId": "01020304"
                        }
                    }
                },
                { "tag": "direct", "protocol": "freedom" },
                { "tag": "block", "protocol": "blackhole" }
            ],
            "routing": { "domainStrategy": "IPIfNonMatch", "rules": [] }
        }
    ]);

    let nodes = parse_xray_json_subscription(&raw, Some("sub-1".to_string()));
    assert_eq!(nodes.len(), 1);
    assert_eq!(nodes[0].name, "DE Frankfurt");
    assert_eq!(nodes[0].protocol, VpnProtocol::XrayJson);
    assert_eq!(nodes[0].address, "1.2.3.4");
    assert_eq!(nodes[0].port, 443);

    let cfg = build_xray_config(&nodes[0], &AppSettings::default(), &[]);
    assert!(cfg.get("remarks").is_none());
    assert!(cfg.get("meta").is_none());

    let vpn_dir = vpn_resources_dir();
    let temp_dir = std::env::temp_dir().join("netshield_test_json");
    fs::create_dir_all(&temp_dir).unwrap();
    let xray_path = temp_dir.join("xray_json_sub.json");
    fs::write(&xray_path, serde_json::to_string_pretty(&cfg).unwrap()).unwrap();

    let xray_out = Command::new(vpn_dir.join("xray.exe"))
        .args(["run", "-test", "-c", &xray_path.to_string_lossy()])
        .env("XRAY_LOCATION_ASSET", &vpn_dir)
        .output()
        .expect("failed to execute xray.exe");
    assert!(
        xray_out.status.success(),
        "xray json sub validation failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&xray_out.stdout),
        String::from_utf8_lossy(&xray_out.stderr)
    );
    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_tg_link_and_stats_parsing() {
    use crate::models::TgProxyConfig;
    use crate::storage::tg_resources_dir;
    use crate::tgproxy::{build_tg_link, parse_stats_line};

    let cfg = TgProxyConfig {
        host: "127.0.0.1".to_string(),
        port: 1443,
        secret: "00112233445566778899aabbccddeeff".to_string(),
        ..Default::default()
    };
    assert_eq!(
        build_tg_link(&cfg),
        "tg://proxy?server=127.0.0.1&port=1443&secret=dd00112233445566778899aabbccddeeff"
    );

    let stats = parse_stats_line(
        "2026-12-30 19:48:21  INFO   tg-mtproto-proxy  stats: total=15 active=3 ws=13 h2=0 cf=2 up=238.0KB down=75.6MB",
    )
    .expect("stats line should parse");
    assert_eq!(stats.total_sessions, 15);
    assert_eq!(stats.active_sessions, 3);
    assert_eq!(stats.ws_count, 13);
    assert_eq!(stats.cf_count, 2);
    assert_eq!(stats.upload, "238.0KB");
    assert_eq!(stats.download, "75.6MB");

    assert!(tg_resources_dir().join("TgWsProxy.exe").exists());
}

#[test]
fn test_semver_comparison() {
    use crate::updater::{is_newer_version, parse_semver};
    assert_eq!(parse_semver("v1.2.3"), (1, 2, 3));
    assert_eq!(parse_semver("1.0"), (1, 0, 0));
    assert!(is_newer_version("1.1.0", "1.0.0"));
    assert!(is_newer_version("v2.0.0", "1.9.9"));
    assert!(!is_newer_version("1.0.0", "1.0.0"));
    assert!(!is_newer_version("1.0.0", "1.1.0"));
}

#[test]
fn test_hotkey_parsing() {
    use crate::hotkeys::parse_shortcut;
    assert!(parse_shortcut("Ctrl+Alt+V").is_ok());
    assert!(parse_shortcut("F9").is_ok());
    assert!(parse_shortcut("Alt+Shift+Digit1").is_ok());
    assert!(parse_shortcut("").is_err());
}

#[test]
fn test_build_apply_update_script() {
    use crate::updater::build_apply_update_script;
    use std::path::Path;

    let script = build_apply_update_script(
        4242,
        Path::new(r"C:\Temp\User's Dir\new\NetShield.exe"),
        Path::new(r"C:\Apps\NetShield\netshield.exe"),
        Path::new(r"C:\Temp\new\resources"),
        Path::new(r"C:\Apps\NetShield\resources"),
        Path::new(r"C:\Apps\NetShield"),
        Path::new(r"C:\Temp\apply_update.log"),
    );

    assert!(script.contains("$pidToWait = 4242"));
    assert!(script.contains("/R:0 /W:0"));
    assert!(script.contains("WinDivert64.sys"));
    assert!(script.contains("WinDivert.dll"));
    assert!(script.contains("--updated"));
    assert!(script.contains("-WindowStyle Normal"));
    assert!(script.contains("Copy-Item -Force -LiteralPath"));
    assert!(script.contains("for ($try = 1; $try -le 25; $try++)"));
    assert!(script.contains(r"C:\Temp\User''s Dir\new\NetShield.exe"));
}

#[test]
fn test_build_xray_ping_config_validates() {
    use crate::parser::parse_xray_json_subscription;
    use crate::vpn::build_xray_ping_config;

    let vpn_dir = vpn_resources_dir();
    let temp_dir = std::env::temp_dir().join("netshield_test_ping");
    fs::create_dir_all(&temp_dir).unwrap();

    // 1. VLESS node
    let uri = "vless://11111111-2222-3333-4444-555555555555@1.2.3.4:443?encryption=none&security=reality&sni=www.google.com&fp=chrome&pbk=k8nQ8y8k2n4zG8Q8y8k2n4zG8Q8y8k2n4zG8Q8y8k2k&sid=01020304&flow=xtls-rprx-vision&type=tcp#PingTest";
    let vless_node = parse_share_uri(uri, None).unwrap();
    let vless_cfg = build_xray_ping_config(&vless_node, 18991);
    let vless_path = temp_dir.join("ping_vless.json");
    fs::write(&vless_path, serde_json::to_string_pretty(&vless_cfg).unwrap()).unwrap();
    let out1 = Command::new(vpn_dir.join("xray.exe"))
        .args(["run", "-test", "-c", &vless_path.to_string_lossy()])
        .env("XRAY_LOCATION_ASSET", &vpn_dir)
        .output()
        .expect("failed to execute xray.exe");
    assert!(
        out1.status.success(),
        "vless ping config invalid:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out1.stdout),
        String::from_utf8_lossy(&out1.stderr)
    );

    // 2. XrayJson node
    let raw = serde_json::json!([
        {
            "remarks": "JSON Ping",
            "meta": { "serverDescription": "test" },
            "log": { "loglevel": "warning" },
            "inbounds": [{ "port": 10808, "protocol": "socks", "tag": "socks" }],
            "outbounds": [
                {
                    "tag": "proxy",
                    "protocol": "vless",
                    "settings": {
                        "vnext": [{
                            "address": "1.2.3.4",
                            "port": 443,
                            "users": [{ "id": "11111111-2222-3333-4444-555555555555", "encryption": "none" }]
                        }]
                    },
                    "streamSettings": {
                        "network": "tcp",
                        "security": "reality",
                        "realitySettings": {
                            "serverName": "www.google.com",
                            "fingerprint": "chrome",
                            "publicKey": "k8nQ8y8k2n4zG8Q8y8k2n4zG8Q8y8k2n4zG8Q8y8k2k",
                            "shortId": "01020304"
                        }
                    }
                },
                { "tag": "direct", "protocol": "freedom" },
                { "tag": "block", "protocol": "blackhole" }
            ],
            "routing": { "domainStrategy": "IPIfNonMatch", "rules": [] }
        }
    ]);
    let json_node = parse_xray_json_subscription(&raw, None).into_iter().next().unwrap();
    let json_cfg = build_xray_ping_config(&json_node, 18992);
    assert!(json_cfg.get("remarks").is_none());
    assert!(json_cfg.get("meta").is_none());
    let json_path = temp_dir.join("ping_json.json");
    fs::write(&json_path, serde_json::to_string_pretty(&json_cfg).unwrap()).unwrap();
    let out2 = Command::new(vpn_dir.join("xray.exe"))
        .args(["run", "-test", "-c", &json_path.to_string_lossy()])
        .env("XRAY_LOCATION_ASSET", &vpn_dir)
        .output()
        .expect("failed to execute xray.exe");
    assert!(
        out2.status.success(),
        "xray_json ping config invalid:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out2.stdout),
        String::from_utf8_lossy(&out2.stderr)
    );

    let _ = fs::remove_dir_all(&temp_dir);
}
