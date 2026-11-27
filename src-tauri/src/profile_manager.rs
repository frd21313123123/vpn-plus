use std::fs;
use std::path::PathBuf;
use serde::{Serialize, Deserialize};
use crate::sys_utils::get_app_dir;

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(tag = "protocol", rename_all = "lowercase")]
pub enum ProtocolConfig {
    Http { username: String, password: String },
    Socks5 { username: String, password: String },
    Vless {
        uuid: String,
        flow: Option<String>, // e.g. "xtls-rprx-vision"
        sni: String,
        reality_public_key: Option<String>,
        reality_short_id: Option<String>,
    },
    Hysteria2 {
        password: String,
        sni: String,
        insecure: bool,
    },
    Amneziawg {
        local_address: String,
        private_key: String,
        peer_public_key: String,
        preshared_key: Option<String>,
        mtu: u16,
        jc: u16,
        jd: u16,
        jg: u16,
        tb: u16,
        h1: u32,
        h2: u32,
        h3: u32,
        h4: u32,
    },
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub server: String,
    pub port: u16,
    pub config: ProtocolConfig,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AppConfig {
    pub mode: String, // "system_proxy" or "tun"
    pub dns_server: String, // e.g. "8.8.8.8"
    pub profiles: Vec<Profile>,
    pub active_profile_id: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            mode: "system_proxy".to_string(),
            dns_server: "8.8.8.8".to_string(),
            profiles: Vec::new(),
            active_profile_id: None,
        }
    }
}

pub fn get_config_path() -> PathBuf {
    get_app_dir().join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = get_config_path();
    if !path.exists() {
        let default_config = AppConfig::default();
        save_config(&default_config).ok();
        return default_config;
    }

    let content = fs::read_to_string(path).unwrap_or_default();
    serde_json::from_str(&content).unwrap_or_else(|_| AppConfig::default())
}

pub fn save_config(config: &AppConfig) -> Result<(), String> {
    let path = get_config_path();
    let content = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialize config: {}", e))?;
    fs::write(path, content)
        .map_err(|e| format!("Failed to write config file: {}", e))?;
    Ok(())
}

// Helpers for parsing connections
pub fn parse_profile_string(input: &str) -> Result<Profile, String> {
    let input = input.trim();
    if input.starts_with("vless://") {
        parse_vless_link(input)
    } else if input.starts_with("hysteria2://") || input.starts_with("hy2://") {
        parse_hysteria2_link(input)
    } else if input.contains("[Interface]") && input.contains("[Peer]") {
        parse_amneziawg_ini(input)
    } else {
        Err("Unsupported profile format. Provide a VLESS link, Hysteria 2 link, or AmneziaWG configuration file.".to_string())
    }
}

fn parse_vless_link(link: &str) -> Result<Profile, String> {
    // Format: vless://uuid@server:port?query#name
    let stripped = link.strip_prefix("vless://").ok_or("Invalid VLESS link prefix")?;
    
    let parts: Vec<&str> = stripped.split('#').collect();
    let main_part = parts[0];
    let name = if parts.len() > 1 {
        percent_decode(parts[1]).unwrap_or_else(|_| "VLESS Server".to_string())
    } else {
        "VLESS Server".to_string()
    };

    let parts2: Vec<&str> = main_part.split('?').collect();
    let connection_part = parts2[0];
    let query_part = parts2.get(1).cloned().unwrap_or("");

    let parts3: Vec<&str> = connection_part.split('@').collect();
    if parts3.len() != 2 {
        return Err("VLESS link must contain '@'".to_string());
    }
    let uuid = parts3[0].to_string();
    let server_port = parts3[1];

    let host_port_parts: Vec<&str> = server_port.split(':').collect();
    if host_port_parts.len() != 2 {
        return Err("VLESS link server part must be host:port".to_string());
    }
    let server = host_port_parts[0].to_string();
    let port: u16 = host_port_parts[1].parse().map_err(|_| "Invalid VLESS port")?;

    // Parse query params
    let mut flow = None;
    let mut sni = server.clone();
    let mut reality_public_key = None;
    let mut reality_short_id = None;

    for param in query_part.split('&') {
        let kv: Vec<&str> = param.split('=').collect();
        if kv.len() == 2 {
            match kv[0] {
                "flow" => flow = Some(kv[1].to_string()),
                "sni" => sni = kv[1].to_string(),
                "pbk" => reality_public_key = Some(kv[1].to_string()),
                "sid" => reality_short_id = Some(kv[1].to_string()),
                _ => {}
            }
        }
    }

    let config = ProtocolConfig::Vless {
        uuid,
        flow,
        sni,
        reality_public_key,
        reality_short_id,
    };

    Ok(Profile {
        id: generate_uuid(),
        name,
        server,
        port,
        config,
    })
}

fn parse_hysteria2_link(link: &str) -> Result<Profile, String> {
    // Format: hy2://password@server:port?query#name
    let is_hy2_short = link.starts_with("hy2://");
    let prefix = if is_hy2_short { "hy2://" } else { "hysteria2://" };
    let stripped = link.strip_prefix(prefix).ok_or("Invalid Hysteria 2 link prefix")?;

    let parts: Vec<&str> = stripped.split('#').collect();
    let main_part = parts[0];
    let name = if parts.len() > 1 {
        percent_decode(parts[1]).unwrap_or_else(|_| "Hysteria 2 Server".to_string())
    } else {
        "Hysteria 2 Server".to_string()
    };

    let parts2: Vec<&str> = main_part.split('?').collect();
    let connection_part = parts2[0];
    let query_part = parts2.get(1).cloned().unwrap_or("");

    let parts3: Vec<&str> = connection_part.split('@').collect();
    if parts3.len() != 2 {
        return Err("Hysteria 2 link must contain '@'".to_string());
    }
    let password = percent_decode(parts3[0])?;
    let server_port = parts3[1];

    let host_port_parts: Vec<&str> = server_port.split(':').collect();
    if host_port_parts.len() != 2 {
        return Err("Hysteria 2 link server part must be host:port".to_string());
    }
    let server = host_port_parts[0].to_string();
    let port: u16 = host_port_parts[1].parse().map_err(|_| "Invalid Hysteria 2 port")?;

    let mut sni = server.clone();
    let mut insecure = false;

    for param in query_part.split('&') {
        let kv: Vec<&str> = param.split('=').collect();
        if kv.len() == 2 {
            match kv[0] {
                "sni" => sni = kv[1].to_string(),
                "insecure" => insecure = kv[1] == "1" || kv[1] == "true",
                _ => {}
            }
        }
    }

    let config = ProtocolConfig::Hysteria2 {
        password,
        sni,
        insecure,
    };

    Ok(Profile {
        id: generate_uuid(),
        name,
        server,
        port,
        config,
    })
}

fn parse_amneziawg_ini(ini_content: &str) -> Result<Profile, String> {
    let mut private_key = String::new();
    let mut local_address = String::new();
    let mut _dns = String::new();
    let mut mtu = 1420;
    
    // Obfuscation defaults
    let mut jc = 4;
    let mut jd = 1;
    let mut jg = 4;
    let mut tb = 1;
    let mut h1 = 1;
    let mut h2 = 2;
    let mut h3 = 3;
    let mut h4 = 4;

    let mut peer_public_key = String::new();
    let mut preshared_key = None;
    let mut endpoint = String::new();

    let mut current_section = "";

    for line in ini_content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            current_section = &line[1..line.len() - 1];
            continue;
        }

        let kv: Vec<&str> = line.splitn(2, '=').collect();
        if kv.len() != 2 {
            continue;
        }

        let key = kv[0].trim().to_lowercase();
        let val = kv[1].trim();

        match current_section.to_lowercase().as_str() {
            "interface" => {
                match key.as_str() {
                    "privatekey" => private_key = val.to_string(),
                    "address" => local_address = val.to_string(),
                    "dns" => _dns = val.to_string(),
                    "mtu" => mtu = val.parse().unwrap_or(1420),
                    "jc" => jc = val.parse().unwrap_or(4),
                    "jd" => jd = val.parse().unwrap_or(1),
                    "jg" => jg = val.parse().unwrap_or(4),
                    "tb" => tb = val.parse().unwrap_or(1),
                    "h1" => h1 = val.parse().unwrap_or(1),
                    "h2" => h2 = val.parse().unwrap_or(2),
                    "h3" => h3 = val.parse().unwrap_or(3),
                    "h4" => h4 = val.parse().unwrap_or(4),
                    _ => {}
                }
            }
            "peer" => {
                match key.as_str() {
                    "publickey" => peer_public_key = val.to_string(),
                    "presharedkey" => preshared_key = Some(val.to_string()),
                    "endpoint" => endpoint = val.to_string(),
                    _ => {}
                }
            }
            _ => {}
        }
    }

    if private_key.is_empty() || peer_public_key.is_empty() || endpoint.is_empty() {
        return Err("Invalid AmneziaWG config: missing PrivateKey, PublicKey, or Endpoint.".to_string());
    }

    // Split endpoint into server & port
    let endpoint_parts: Vec<&str> = endpoint.split(':').collect();
    if endpoint_parts.len() != 2 {
        return Err("AmneziaWG Endpoint must be host:port".to_string());
    }
    let server = endpoint_parts[0].to_string();
    let port: u16 = endpoint_parts[1].parse().map_err(|_| "Invalid AmneziaWG port")?;

    let config = ProtocolConfig::Amneziawg {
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
    };

    Ok(Profile {
        id: generate_uuid(),
        name: "AmneziaWG Server".to_string(),
        server,
        port,
        config,
    })
}

fn percent_decode(s: &str) -> Result<String, String> {
    let mut bytes = Vec::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let h1 = chars.next().ok_or("Invalid percent encoding")?;
            let h2 = chars.next().ok_or("Invalid percent encoding")?;
            let hex = format!("{}{}", h1, h2);
            let b = u8::from_str_radix(&hex, 16).map_err(|_| "Invalid hex in percent encoding")?;
            bytes.push(b);
        } else {
            bytes.extend_from_slice(c.to_string().as_bytes());
        }
    }
    String::from_utf8(bytes).map_err(|_| "Invalid UTF-8 after percent decoding".to_string())
}

fn generate_uuid() -> String {
    // Generate a simple unique ID for profiles
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{:x}", time)
}

pub async fn fetch_and_parse_subscription(url: &str) -> Result<Vec<Profile>, String> {
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {}", e))?;

    let response = client.get(url)
        .send()
        .await
        .map_err(|e| format!("Network error: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("Server returned error status: {}", response.status()));
    }

    let raw_text = response.text()
        .await
        .map_err(|e| format!("Failed to read response body: {}", e))?;

    let parsed_text = decode_subscription_body(&raw_text)?;

    let mut profiles = Vec::new();
    for line in parsed_text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        match parse_profile_string(line) {
            Ok(p) => profiles.push(p),
            Err(e) => {
                println!("Skipped invalid subscription line: {} (Error: {})", line, e);
            }
        }
    }

    if profiles.is_empty() {
        return Err("No valid configurations found in subscription.".to_string());
    }

    Ok(profiles)
}

fn decode_subscription_body(body: &str) -> Result<String, String> {
    let body_trimmed = body.trim();

    if !body_trimmed.starts_with("vless://") 
       && !body_trimmed.starts_with("hysteria2://") 
       && !body_trimmed.starts_with("hy2://") 
       && !body_trimmed.contains("[Interface]") 
    {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        
        let cleaned: String = body_trimmed.chars()
            .filter(|c| !c.is_whitespace())
            .collect();

        if let Ok(decoded_bytes) = STANDARD.decode(&cleaned) {
            if let Ok(decoded_str) = String::from_utf8(decoded_bytes) {
                return Ok(decoded_str);
            }
        }
    }

    Ok(body.to_string())
}
