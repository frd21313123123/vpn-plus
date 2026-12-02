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

impl Profile {
    fn same_subscription_endpoint(&self, other: &Self) -> bool {
        if self.server != other.server || self.port != other.port {
            return false;
        }
        match (&self.config, &other.config) {
            (
                ProtocolConfig::Http { username, .. },
                ProtocolConfig::Http {
                    username: other_user,
                    ..
                },
            )
            | (
                ProtocolConfig::Socks5 { username, .. },
                ProtocolConfig::Socks5 {
                    username: other_user,
                    ..
                },
            ) => username == other_user,
            (config, other_config) => {
                std::mem::discriminant(config) == std::mem::discriminant(other_config)
            }
        }
    }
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

impl AppConfig {
    pub fn merge_subscription(&mut self, imported: Vec<Profile>) -> Vec<Profile> {
        let mut updated = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for mut profile in imported {
            let index = match self
                .profiles
                .iter()
                .position(|saved| saved.same_subscription_endpoint(&profile))
            {
                Some(index) => {
                    // The active selection refers to the saved ID, including after password rotation.
                    profile.id.clone_from(&self.profiles[index].id);
                    self.profiles[index] = profile;
                    index
                }
                None => {
                    self.profiles.push(profile);
                    self.profiles.len() - 1
                }
            };
            if seen.insert(index) {
                updated.push(index);
            }
        }
        updated
            .into_iter()
            .map(|i| self.profiles[i].clone())
            .collect()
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
    if let Some((scheme, rest)) = input.split_once("://") {
        if scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("socks5") {
            return parse_proxy_link(scheme, rest);
        }
    }
    if input.starts_with("vless://") {
        parse_vless_link(input)
    } else if input.starts_with("hysteria2://") || input.starts_with("hy2://") {
        parse_hysteria2_link(input)
    } else if input.contains("[Interface]") && input.contains("[Peer]") {
        parse_amneziawg_ini(input)
    } else {
        Err("Поддерживаются ссылки http://, socks5://, vless://, hy2://, hysteria2:// и конфигурации AmneziaWG. Для URL подписки выберите «Подписка».".into())
    }
}

fn parse_proxy_link(scheme: &str, rest: &str) -> Result<Profile, String> {
    let is_http = scheme.eq_ignore_ascii_case("http");
    let (address, label) = rest.split_once('#').unwrap_or((rest, ""));
    let authority = address.strip_suffix('/').unwrap_or(address);
    if rest.chars().any(char::is_control)
        || authority.chars().any(char::is_whitespace)
        || authority.contains(['/', '?', '\\'])
    {
        return Err(
            "Ожидается адрес прокси без пути и параметров. Для URL подписки выберите «Подписка»."
                .into(),
        );
    }

    let (username, password, endpoint) = match authority.rsplit_once('@') {
        Some((auth, endpoint)) => {
            let (user, pass) = auth.split_once(':').unwrap_or((auth, ""));
            if user.is_empty() || auth.contains('@') {
                return Err("Проверьте имя пользователя и кодирование символа @ (%40).".into());
            }
            (percent_decode(user)?, percent_decode(pass)?, endpoint)
        }
        None => (String::new(), String::new(), authority),
    };

    // Colons inside a bracketed IPv6 literal are part of the address.
    let (host, port) = match endpoint.rsplit_once(':') {
        Some((host, digits)) if !endpoint.ends_with(']') => {
            let port = digits
                .parse::<u16>()
                .ok()
                .filter(|&p| p != 0 && digits.bytes().all(|b| b.is_ascii_digit()))
                .ok_or("Порт прокси должен быть числом от 1 до 65535.")?;
            (host, port)
        }
        _ => (endpoint, if is_http { 80 } else { 1080 }),
    };
    let host =
        url::Host::parse(host).map_err(|_| "Укажите домен, IPv4 или IPv6 в квадратных скобках.")?;
    let name = if label.is_empty() {
        let protocol = if is_http { "HTTP CONNECT" } else { "SOCKS5" };
        format!("{protocol} {host}:{port}")
    } else {
        percent_decode(label)?
    };
    let server = match host {
        url::Host::Ipv6(ip) => ip.to_string(),
        host => host.to_string(),
    };
    let config = if is_http {
        ProtocolConfig::Http { username, password }
    } else {
        ProtocolConfig::Socks5 { username, password }
    };
    Ok(Profile {
        id: generate_uuid(),
        name,
        server,
        port,
        config,
    })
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
            if !h1.is_ascii_hexdigit() || !h2.is_ascii_hexdigit() {
                return Err("Invalid hex in percent encoding".into());
            }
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
    uuid::Uuid::new_v4().to_string()
}

pub async fn fetch_and_parse_subscription(url: &str) -> Result<Vec<Profile>, String> {
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|_| "Не удалось создать клиент подписки.")?;
    fetch_subscription(&client, url).await
}

async fn fetch_subscription(client: &reqwest::Client, input: &str) -> Result<Vec<Profile>, String> {
    let input = input.trim();
    let invalid_url = "Введите HTTP(S)-ссылку на подписку.";
    let (scheme, rest) = input.split_once("://").ok_or(invalid_url)?;
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        || rest.starts_with('/')
        || input.contains('\\')
        || input.chars().any(char::is_whitespace)
    {
        return Err(invalid_url.into());
    }
    let url = url::Url::parse(input).map_err(|_| invalid_url)?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|_| "Не удалось подключиться к серверу подписки.")?;

    if !response.status().is_success() {
        return Err(format!(
            "Сервер подписки вернул HTTP {}.",
            response.status().as_u16()
        ));
    }

    let raw_text = response
        .text()
        .await
        .map_err(|_| "Не удалось прочитать ответ сервера подписки.")?;
    parse_subscription_body(&raw_text)
}

fn parse_subscription_body(body: &str) -> Result<Vec<Profile>, String> {
    let decoded = decode_subscription_body(body);
    let text = decoded.as_deref().unwrap_or(body).trim();
    let lines = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with(['#', ';']));
    let mut profiles = Vec::new();
    if matches!(lines.clone().next(), Some("[Interface]" | "[Peer]")) {
        if let Ok(profile) = parse_amneziawg_ini(text) {
            profiles.push(profile);
        }
    }
    // Entries can include passwords, tokens or private keys, even when malformed.
    profiles.extend(lines.filter_map(|line| parse_profile_string(line).ok()));
    if profiles.is_empty() {
        return Err("В подписке нет поддерживаемых профилей.".into());
    }

    Ok(profiles)
}

fn decode_subscription_body(body: &str) -> Option<String> {
    use base64::{
        engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD},
        Engine,
    };
    if body.contains("://") || body.contains("[Interface]") {
        return None;
    }
    let compact: String = body.split_whitespace().collect();
    [STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD]
        .iter()
        .find_map(|engine| engine.decode(&compact).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
}

#[cfg(test)]
mod tests;
