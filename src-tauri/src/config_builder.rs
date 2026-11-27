use serde_json::json;
use crate::profile_manager::{Profile, ProtocolConfig};

pub fn build_singbox_config(profile: &Profile, mode: &str, dns_server: &str) -> Result<String, String> {
    // 1. Build Outbound Proxy Configuration
    let proxy_outbound = match &profile.config {
        ProtocolConfig::Http { username, password } | ProtocolConfig::Socks5 { username, password } => {
            let mut outbound = json!({
                "type": "http",
                "tag": "proxy",
                "server": profile.server,
                "server_port": profile.port
            });
            if matches!(&profile.config, ProtocolConfig::Socks5 { .. }) {
                outbound["type"] = json!("socks");
                outbound["version"] = json!("5");
            }
            if !username.is_empty() {
                outbound["username"] = json!(username);
                outbound["password"] = json!(password);
            }
            outbound
        }
        ProtocolConfig::Vless { uuid, flow, sni, reality_public_key, reality_short_id } => {
            let mut tls = json!({
                "enabled": true,
                "server_name": sni,
                "utls": {
                    "enabled": true,
                    "fingerprint": "chrome"
                }
            });

            if let (Some(pbk), Some(sid)) = (reality_public_key, reality_short_id) {
                if !pbk.is_empty() {
                    tls["reality"] = json!({
                        "enabled": true,
                        "public_key": pbk,
                        "short_id": sid
                    });
                }
            }

            let mut outbound = json!({
                "type": "vless",
                "tag": "proxy",
                "server": profile.server,
                "server_port": profile.port,
                "uuid": uuid,
                "tls": tls
            });

            if let Some(f) = flow {
                if !f.is_empty() {
                    outbound["flow"] = json!(f);
                }
            }

            outbound
        }
        ProtocolConfig::Hysteria2 { password, sni, insecure } => {
            json!({
                "type": "hysteria2",
                "tag": "proxy",
                "server": profile.server,
                "server_port": profile.port,
                "password": password,
                "tls": {
                    "enabled": true,
                    "server_name": sni,
                    "insecure": insecure
                }
            })
        }
        ProtocolConfig::Amneziawg {
            local_address,
            private_key,
            peer_public_key,
            preshared_key,
            mtu,
            jc,
            jd,
            jg,
            tb,
            h1,
            h2,
            h3,
            h4,
        } => {
            let mut peer = json!({
                "server": profile.server,
                "server_port": profile.port,
                "public_key": peer_public_key
            });

            if let Some(psk) = preshared_key {
                if !psk.is_empty() {
                    peer["pre_shared_key"] = json!(psk);
                }
            }

            // We generate both prefixed and unprefixed AmneziaWG fields to maximize compatibility
            // with different sing-box versions and custom compilations.
            json!({
                "type": "wireguard",
                "tag": "proxy",
                "server": profile.server,
                "server_port": profile.port,
                "local_address": [local_address],
                "private_key": private_key,
                "peers": [peer],
                "mtu": mtu,
                "jc": jc,
                "jd": jd,
                "jg": jg,
                "tb": tb,
                "h1": h1,
                "h2": h2,
                "h3": h3,
                "h4": h4,
                "amnezia_jc": jc,
                "amnezia_jd": jd,
                "amnezia_jg": jg,
                "amnezia_tb": tb,
                "amnezia_h1": h1,
                "amnezia_h2": h2,
                "amnezia_h3": h3,
                "amnezia_h4": h4
            })
        }
    };

    // 2. Build Inbound Configuration
    let mut inbounds = vec![
        json!({
            "type": "mixed",
            "tag": "mixed-in",
            "listen": "127.0.0.1",
            "listen_port": 2080,
            "sniff": true
        })
    ];

    if mode == "tun" {
        inbounds.push(json!({
            "type": "tun",
            "tag": "tun-in",
            "interface_name": "sing-tun",
            "address": [
                "172.19.0.1/30",
                "fdfe:dcba:9876::1/126"
            ],
            "auto_route": true,
            "strict_route": true,
            "stack": "system",
            "sniff": true,
            "platform": {
                "http_proxy": {
                    "enabled": true,
                    "server": "127.0.0.1",
                    "server_port": 2080
                }
            }
        }));
    }

    // HTTP CONNECT carries TCP. Use DNS over TCP for plain resolver addresses.
    let remote_dns = if matches!(&profile.config, ProtocolConfig::Http { .. }) {
        match dns_server.parse::<std::net::IpAddr>() {
            Ok(ip) => format!("tcp://{}", std::net::SocketAddr::new(ip, 53)),
            Err(_) => dns_server.to_owned(),
        }
    } else {
        dns_server.to_owned()
    };

    // 3. Build Full config
    let config = json!({
        "log": {
            "level": "info",
            "timestamp": true
        },
        "dns": {
            "servers": [
                {
                    "tag": "dns-remote",
                    "address": remote_dns,
                    "detour": "proxy"
                },
                {
                    "tag": "dns-local",
                    "address": "local",
                    "detour": "direct"
                }
            ],
            "rules": [
                {
                    "outbound": "any",
                    "server": "dns-local"
                },
                {
                    "query_type": ["A", "AAAA"],
                    "server": "dns-remote"
                }
            ]
        },
        "inbounds": inbounds,
        "outbounds": [
            proxy_outbound,
            {
                "type": "direct",
                "tag": "direct"
            },
            {
                "type": "block",
                "tag": "block"
            },
            {
                "type": "dns",
                "tag": "dns-out"
            }
        ],
        "route": {
            "rules": [
                {
                    "protocol": "dns",
                    "outbound": "dns-out"
                }
            ],
            "auto_detect_interface": true
        }
    });

    serde_json::to_string_pretty(&config).map_err(|e| format!("Failed to generate config JSON: {}", e))
}
