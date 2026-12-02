use super::*;
use crate::config_builder::build_singbox_config;
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
    Engine,
};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

const AWG: &str = "[Interface]\nPrivateKey = test-private\nAddress = 10.0.0.2/32\n\
                   [Peer]\nPublicKey = test-peer\nEndpoint = wg.example:51820";

#[test]
fn proxy_addresses_and_credentials_reach_the_outbound() {
    for (scheme, kind) in [("http", "http"), ("socks5", "socks")] {
        for (authority, server) in [
            ("proxy.example", "proxy.example"),
            ("192.0.2.10", "192.0.2.10"),
            ("[2001:db8::1]", "2001:db8::1"),
        ] {
            for auth in ["", "test%40user:p%3Aa%2F%23%3F%25+%40@"] {
                let link =
                    format!("{scheme}://{auth}{authority}:3128/#%D0%A2%D0%B5%D1%81%D1%82%20A");
                let profile = parse_profile_string(&link).unwrap();
                assert_eq!(profile.name, "Тест A");
                let config = build_singbox_config(&profile, "system_proxy", "1.1.1.1").unwrap();
                let config: Value = serde_json::from_str(&config).unwrap();
                let outbound = &config["outbounds"][0];
                assert_eq!(outbound["type"], kind);
                assert_eq!(outbound["server"], server);
                assert_eq!(outbound["server_port"], 3128);
                if scheme == "socks5" {
                    assert_eq!(outbound["version"], "5");
                }
                if auth.is_empty() {
                    assert!(
                        outbound.get("username").is_none() && outbound.get("password").is_none()
                    );
                } else {
                    assert_eq!(outbound["username"], "test@user");
                    assert_eq!(outbound["password"], "p:a/#?%+@");
                }
            }
        }
    }
}

#[test]
fn ports_labels_and_percent_escapes_are_unambiguous() {
    for (link, port) in [
        ("HTTP://u:private@Proxy.Example/", 80),
        ("SOCKS5://u:private@[::1]", 1080),
        ("socks5://u:private@[::1]:80", 80),
        ("http://[::1]:65535", 65535),
        ("socks5://proxy.example:1", 1),
    ] {
        let profile = parse_profile_string(link).unwrap();
        assert_eq!(profile.port, port);
        assert!(!profile.name.contains("private") && !profile.name.contains('@'));
    }
    let profile = parse_profile_string("socks5://user:%2540@proxy.example#A+B").unwrap();
    assert_eq!(profile.name, "A+B");
    assert_eq!(
        serde_json::to_value(profile.config).unwrap()["password"],
        "%40"
    );
}

#[test]
fn rejects_malformed_proxies_and_subscription_urls_in_profile_mode() {
    for bad in [
        "http://",
        "socks5://:1080",
        "http://u:p@",
        "http://host:",
        "socks5://host:0",
        "http://host:65536",
        "http://host:+12",
        "http://host:port",
        "http://[broken]:80",
        "socks5://2001:db8::1:1080",
        "http://999.1.2.3",
        "http://:password@host",
        "http://us@er:pw@host",
        "socks5://user:%ZZ@host",
        "http://u:%FF@host",
        "http://u:%+A@host",
        "http://host#%2",
        "http://host/#a\nsocks5://another",
        "http://bad host",
        "http:///host:80",
        "http://host/feed/..",
        "http://host/?token=key",
        "http://host\\feed",
        "https://provider.example/sub",
        "ftp://provider.example/file",
    ] {
        assert!(
            parse_profile_string(bad).is_err(),
            "unexpectedly accepted {bad}"
        );
    }
}

#[test]
fn existing_protocols_keep_their_fields_and_aliases() {
    let vless = parse_profile_string(
        "vless://test-uuid@v.example:443?sni=t.example&flow=vision&pbk=p&sid=s#My%20VLESS",
    )
    .unwrap();
    assert_eq!(vless.name, "My VLESS");
    assert_eq!(
        serde_json::to_value(vless.config).unwrap(),
        json!({
            "protocol": "vless", "uuid": "test-uuid", "flow": "vision", "sni": "t.example",
            "reality_public_key": "p", "reality_short_id": "s"
        })
    );
    for scheme in ["hy2", "hysteria2"] {
        let p = parse_profile_string(&format!(
            "{scheme}://p%40ss@hy.example:8443?sni=t.example&insecure=1"
        ))
        .unwrap();
        assert_eq!(
            serde_json::to_value(p.config).unwrap(),
            json!({
                "protocol": "hysteria2", "password": "p@ss", "sni": "t.example", "insecure": true
            })
        );
    }
    let wg = parse_profile_string(AWG).unwrap();
    assert_eq!(wg.server, "wg.example");
    assert_eq!(wg.port, 51820);
    let config = serde_json::to_value(wg.config).unwrap();
    assert_eq!(config["protocol"], "amneziawg");
    assert_eq!(config["private_key"], "test-private");
}

#[test]
fn plain_and_base64_feeds_keep_valid_entries_in_order() {
    let feed = "# comment\r\nunknown line\r\nhttp://p.example:80\r\nsocks5://[::1]:1080\r\n\
                vless://id@v.example:443\r\nhy2://pw@hy.example:8443\r\nhttp://bad:port";
    let encoded = STANDARD.encode(feed);
    let wrapped = format!("{}\r\n{}", &encoded[..20], &encoded[20..]);
    for body in [feed.to_string(), wrapped, URL_SAFE_NO_PAD.encode(feed)] {
        let protocols: Vec<_> = parse_subscription_body(&body)
            .unwrap()
            .into_iter()
            .map(|p| serde_json::to_value(p.config).unwrap()["protocol"].clone())
            .collect();
        assert_eq!(protocols, ["http", "socks5", "vless", "hysteria2"]);
    }
    for body in [format!("# example\n{AWG}"), STANDARD.encode(AWG)] {
        let profiles = parse_subscription_body(&body).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].server, "wg.example");
    }
    let broken_ini = "[Interface]\nPrivateKey = example\nhttp://p.example:80";
    assert_eq!(
        parse_subscription_body(broken_ini).unwrap()[0].server,
        "p.example"
    );
}

#[test]
fn refresh_preserves_accounts_protocols_and_active_id() {
    let mut config = AppConfig::default();
    let legacy = parse_profile_string("vless://id@proxy.example:443").unwrap();
    config.profiles.push(legacy.clone());
    let entries = "http://a:old@proxy.example:443\nsocks5://a:s@proxy.example:443\nhttp://b:p@proxy.example:443";
    let first = config.merge_subscription(parse_subscription_body(entries).unwrap());
    assert_eq!(first.len(), 3);
    let active = first[0].id.clone();
    config.active_profile_id = Some(active.clone());
    let updated = config.merge_subscription(
        parse_subscription_body(
            "http://a:new@proxy.example:443\nhttp://a:new@proxy.example:443#renamed",
        )
        .unwrap(),
    );
    assert_eq!(updated.len(), 1);
    assert_eq!(updated[0].name, "renamed");
    assert_eq!(updated[0].id, active);
    assert_eq!(config.profiles.len(), 4);
    assert_eq!(config.profiles[0].id, legacy.id);
    let selected = config
        .profiles
        .iter()
        .find(|p| Some(&p.id) == config.active_profile_id.as_ref())
        .unwrap();
    assert_eq!(
        serde_json::to_value(&selected.config).unwrap()["password"],
        "new"
    );
}

// A local HTTP server exercises reqwest, including failures that normally contain a URL.
async fn serve_once(response: String) -> (String, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let request = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(&mut socket);
        let mut headers = String::new();
        while !headers.ends_with("\r\n\r\n") && reader.read_line(&mut headers).await.unwrap() != 0 {
        }
        socket.write_all(response.as_bytes()).await.unwrap();
        headers
    });
    (
        format!("http://test:fixture-secret@{addr}/feed?token=fixture-token"),
        request,
    )
}

#[tokio::test]
async fn explicit_subscription_fetch_reads_a_feed_with_basic_auth() {
    let body = "socks5://[::1]:1080\nhttp://proxy.example:80";
    let (url, request) = serve_once(format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    ))
    .await;
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    assert_eq!(fetch_subscription(&client, &url).await.unwrap().len(), 2);
    let headers = request.await.unwrap();
    assert!(headers.starts_with("GET /feed?token=fixture-token HTTP/1.1"));
    let basic = STANDARD.encode("test:fixture-secret");
    let (_, auth) = headers
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("authorization"))
        .unwrap();
    assert_eq!(auth.trim(), format!("Basic {basic}"));
}

#[tokio::test]
async fn subscription_errors_omit_credentials_tokens_and_response_text() {
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    for response in [
        "", // server closes before sending headers
        "HTTP/1.1 403 fixture-secret\r\nContent-Length: 0\r\n\r\n",
        "HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nfixture-secret", // incomplete body
        "HTTP/1.1 200 OK\r\nContent-Length: 14\r\n\r\nfixture-secret",
    ] {
        let (url, request) = serve_once(response.to_string()).await;
        let error = fetch_subscription(&client, &url).await.unwrap_err();
        assert!(
            !error.contains("fixture-") && !error.contains("127.0.0.1") && !error.contains("/feed")
        );
        request.await.unwrap();
    }
    for url in [
        "socks5://user:fixture-secret@host:1080",
        "file:///fixture-secret",
        "http:///bad",
        "http://[bad",
        "http:bad",
    ] {
        assert_eq!(
            fetch_and_parse_subscription(url).await.unwrap_err(),
            "Введите HTTP(S)-ссылку на подписку."
        );
    }
}

#[test]
fn malformed_entries_do_not_reach_stdout_or_stderr() {
    const CHILD: &str = "VPN_PLUS_TEST_IMPORT_LOG_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let bad = "http://fixture-login:fixture-password@host:bad#fixture-label";
        assert!(!parse_profile_string(bad).unwrap_err().contains("fixture-"));
        assert!(!parse_subscription_body(bad)
            .unwrap_err()
            .contains("fixture-"));
        assert_eq!(
            parse_subscription_body(&format!("{bad}\nsocks5://host:1080"))
                .unwrap()
                .len(),
            1
        );
        return;
    }
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "malformed_entries_do_not_reach_stdout_or_stderr",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("fixture-"));
    assert!(!String::from_utf8_lossy(&output.stderr).contains("fixture-"));
}
