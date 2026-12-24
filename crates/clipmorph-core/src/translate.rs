//! Optional translation. Nothing is sent unless the user approves a specific request: `prepare`
//! describes exactly what would leave and where to, and only the ticket it returns can be sent, once.

use crate::{Error, Result};
use serde::Serialize;
use std::time::{Duration, Instant};
use url::{Host, Url};

pub const MAX_CHARS: usize = 20_000;
const TICKET_LIFETIME: Duration = Duration::from_secs(300);
pub const API_KEY_ENTRY: &str = "translation-api-key";

pub struct Ticket {
    pub id: String,
    endpoint: Url,
    provider: Provider,
    text: String,
    source: String,
    target: String,
    created: Instant,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    LibreTranslate,
    DeepL,
}

/// What the consent dialog shows.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub ticket: String,
    pub provider: &'static str,
    pub host: String,
    pub on_this_computer: bool,
    pub characters: usize,
    pub text: String,
    pub source: String,
    pub target: String,
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(Host::Domain(d)) => d == "localhost" || d.ends_with(".localhost"),
        Some(Host::Ipv4(ip)) => ip.is_loopback(),
        Some(Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

pub fn check_endpoint(raw: &str, local_only: bool) -> Result<Url> {
    let bad = |m: &str| Err(Error::Invalid(m.into()));
    let Ok(url) = Url::parse(raw.trim()) else {
        return bad(
            "Enter the full address of the translation server, for example http://localhost:5000.",
        );
    };
    if !url.username().is_empty() || url.password().is_some() {
        return bad("Put the API key in its own field, not in the address.");
    }
    match url.scheme() {
        "https" => {}
        "http" if is_loopback(&url) => {}
        "http" => return bad("Use https:// for servers that aren't on this computer."),
        _ => return bad("The address must start with http:// or https://."),
    }
    if local_only && !is_loopback(&url) {
        return bad(
            "“Never send text online” is on, so only a server on this computer can be used.",
        );
    }
    Ok(url)
}

fn check_language(code: &str, auto_ok: bool) -> Result<()> {
    let ok = (auto_ok && code == "auto")
        || (code != "auto"
            && (2..=8).contains(&code.len())
            && code.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-'));
    if ok {
        Ok(())
    } else {
        Err(Error::Invalid("Choose a language from the list.".into()))
    }
}

pub fn prepare(
    settings: &crate::Settings,
    api_key: Option<&str>,
    text: String,
    source: &str,
    target: &str,
) -> Result<(Ticket, Request)> {
    check_language(source, true)?;
    check_language(target, false)?;
    let characters = text.chars().count();
    if text.trim().is_empty() {
        return Err(Error::Invalid("There is no text to translate.".into()));
    }
    if characters > MAX_CHARS {
        return Err(Error::Invalid(format!(
            "Select up to {MAX_CHARS} characters at a time."
        )));
    }
    let (provider, endpoint, name) =
        match settings.translation_provider.as_str() {
            "libretranslate" => (
                Provider::LibreTranslate,
                check_endpoint(&settings.translation_url, settings.local_only)?
                    .join("translate")
                    .map_err(|_| Error::Invalid("The server address isn't valid.".into()))?,
                "LibreTranslate",
            ),
            "deepl" if settings.local_only => {
                return Err(Error::Translation(
                    "“Never send text online” is on, so DeepL can't be used.".into(),
                ))
            }
            "deepl" => {
                let Some(key) = api_key else {
                    return Err(Error::Translation(
                        "Add your DeepL API key in Settings first.".into(),
                    ));
                };
                let host = if key.trim_end().ends_with(":fx") {
                    "api-free.deepl.com"
                } else {
                    "api.deepl.com"
                };
                (
                    Provider::DeepL,
                    Url::parse(&format!("https://{host}/v2/translate")).expect("constant"),
                    "DeepL",
                )
            }
            _ => return Err(Error::Translation(
                "Choose a translation provider in Settings first. Translation is off until you do."
                    .into(),
            )),
        };
    let ticket = Ticket {
        id: uuid::Uuid::new_v4().to_string(),
        provider,
        text: text.clone(),
        source: source.into(),
        target: target.into(),
        created: Instant::now(),
        endpoint: endpoint.clone(),
    };
    let request = Request {
        ticket: ticket.id.clone(),
        provider: name,
        host: match endpoint.port() {
            Some(p) => format!("{}:{p}", endpoint.host_str().unwrap_or_default()),
            None => endpoint.host_str().unwrap_or_default().into(),
        },
        on_this_computer: is_loopback(&endpoint),
        characters,
        text,
        source: source.into(),
        target: target.into(),
    };
    Ok((ticket, request))
}

/// The only place an HTTP client is made. Certificates are checked by the operating system, so it
/// also works behind antivirus or campus proxies the computer already trusts.
pub(crate) fn agent(timeout: Duration, direct: bool) -> ureq::Agent {
    // Deprecated upstream only because ring has no post-quantum key exchange; TLS 1.3 with X25519 is
    // unaffected. In exchange, building on Windows needs no CMake or NASM.
    #[allow(deprecated)]
    let crypto = rustls::crypto::ring::default_provider();
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(crypto))
        .build();
    let mut config = ureq::Agent::config_builder();
    if direct {
        config = config.proxy(None);
    }
    config
        .tls_config(tls)
        .timeout_global(Some(timeout))
        .timeout_connect(Some(Duration::from_secs(20)))
        // A redirect could carry text to a host the user never approved.
        .max_redirects(0)
        .http_status_as_error(false)
        .user_agent("ClipMorph")
        .build()
        .into()
}

pub fn send(ticket: Ticket, api_key: Option<&str>) -> Result<String> {
    if ticket.created.elapsed() > TICKET_LIFETIME {
        return Err(Error::Translation(
            "That request expired. Start the translation again.".into(),
        ));
    }
    // Text meant for this computer must not take a detour through a configured proxy.
    let on_this_computer = check_endpoint(ticket.endpoint.as_str(), true).is_ok();
    let agent = agent(Duration::from_secs(45), on_this_computer);
    let mut post = agent.post(ticket.endpoint.as_str());
    let body = match ticket.provider {
        Provider::LibreTranslate => {
            let mut b = serde_json::json!({
                "q": ticket.text, "source": ticket.source, "target": ticket.target, "format": "text",
            });
            if let Some(k) = api_key {
                b["api_key"] = k.into();
            }
            b
        }
        Provider::DeepL => {
            post = post.header(
                "Authorization",
                format!("DeepL-Auth-Key {}", api_key.unwrap_or_default().trim()),
            );
            let mut b = serde_json::json!({
                "text": [ticket.text], "target_lang": ticket.target.to_uppercase(),
            });
            if ticket.source != "auto" {
                b["source_lang"] = ticket.source.to_uppercase().into();
            }
            b
        }
    };
    let mut response = post.send_json(&body).map_err(|e| {
        Error::Translation(match e {
            ureq::Error::Timeout(_) => "The translation server took too long to answer.".into(),
            ureq::Error::ConnectionFailed | ureq::Error::HostNotFound | ureq::Error::Io(_) => {
                "Couldn't reach the translation server. Check that it's running and that the address is right.".to_string()
            }
            _ => "The connection to the translation server failed.".into(),
        })
    })?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(Error::Translation(match status {
            300..=399 => {
                "The server tried to redirect the request somewhere else, so nothing more was sent."
                    .into()
            }
            401 | 403 => "The server rejected the API key.".into(),
            429 | 456 => "The translation limit has been reached. Try again later.".into(),
            400 => "The server doesn't support that language pair.".into(),
            s => format!("The translation server returned an error ({s})."),
        }));
    }
    let json: serde_json::Value = response
        .body_mut()
        .with_config()
        .limit(8 << 20)
        .read_json()
        .map_err(|_| Error::Translation("The server's answer couldn't be understood.".into()))?;
    let text = match ticket.provider {
        Provider::LibreTranslate => json["translatedText"].as_str(),
        Provider::DeepL => json["translations"][0]["text"].as_str(),
    };
    text.map(String::from)
        .ok_or_else(|| Error::Translation("The server's answer couldn't be understood.".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Settings;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        sync::mpsc,
    };

    fn settings(url: &str) -> Settings {
        Settings {
            translation_provider: "libretranslate".into(),
            translation_url: url.into(),
            ..Default::default()
        }
    }

    /// One-shot HTTP server returning the raw request it received.
    fn server(status: &'static str, body: &'static str) -> (String, mpsc::Receiver<String>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut got = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = s.read(&mut buf).unwrap();
                got.extend(&buf[..n]);
                let t = String::from_utf8_lossy(&got).to_string();
                if let Some((head, rest)) = t.split_once("\r\n\r\n") {
                    let len = head.lines().find_map(|l| {
                        l.to_lowercase()
                            .strip_prefix("content-length: ")
                            .map(|v| v.parse::<usize>().unwrap())
                    });
                    if n == 0 || len.map_or(rest.ends_with("0\r\n\r\n"), |l| rest.len() >= l) {
                        break;
                    }
                }
            }
            write!(s, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
            let _ = tx.send(String::from_utf8_lossy(&got).into());
        });
        (url, rx)
    }

    #[test]
    fn translates_through_a_local_server_and_sends_only_the_selection() {
        let (url, rx) = server("200 OK", r#"{"translatedText":"hola"}"#);
        let (ticket, req) = prepare(&settings(&url), None, "hello".into(), "en", "es").unwrap();
        assert!(req.on_this_computer);
        assert_eq!((req.characters, req.text.as_str()), (5, "hello"));
        assert!(
            rx.try_recv().is_err(),
            "nothing may be sent before approval"
        );
        assert_eq!(send(ticket, None).unwrap(), "hola");
        let sent = rx.recv().unwrap().replace("\": \"", "\":\"");
        assert!(
            sent.starts_with("POST /translate") && sent.contains("\"q\":\"hello\""),
            "{sent}"
        );
    }

    #[test]
    fn provider_failures_are_explained_and_redirects_refused() {
        for (status, word) in [
            ("403 Forbidden", "key"),
            ("429 Too Many", "limit"),
            ("307 Temporary Redirect", "redirect"),
            ("500 Oops", "500"),
            ("200 OK", "understood"),
        ] {
            let (url, _rx) = server(status, "{}");
            let (t, _) = prepare(&settings(&url), None, "x".into(), "auto", "fr").unwrap();
            let e = send(t, None).unwrap_err().to_string();
            assert!(e.contains(word), "{status}: {e}");
        }
        let (t, _) = prepare(
            &settings("http://127.0.0.1:9"),
            None,
            "x".into(),
            "auto",
            "fr",
        )
        .unwrap();
        assert!(send(t, None).unwrap_err().to_string().contains("reach"));
    }

    #[test]
    fn https_never_falls_back_to_plain_http() {
        // Answers in plain HTTP straight away and keeps what the client sent.
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://{}", l.local_addr().unwrap());
        let seen = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap();
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}");
            buf[..n].to_vec()
        });
        let (t, _) = prepare(&settings(&url), None, "do not leak".into(), "en", "es").unwrap();
        assert!(send(t, None).is_err());
        let seen = seen.join().unwrap();
        assert_eq!(
            seen[0], 0x16,
            "the first byte must be a TLS handshake record"
        );
        assert!(!String::from_utf8_lossy(&seen).contains("do not leak"));
    }

    #[test]
    fn endpoints_and_modes_are_enforced() {
        assert!(check_endpoint("https://translate.example.com", false).is_ok());
        assert!(check_endpoint("https://translate.example.com", true).is_err());
        assert!(check_endpoint("http://translate.example.com", false).is_err());
        assert!(check_endpoint("http://localhost.evil.com", true).is_err());
        assert!(check_endpoint("http://user:pw@localhost", true).is_err());
        assert!(check_endpoint("file:///etc/passwd", false).is_err());
        assert!(check_endpoint("http://[::1]:5000", true).is_ok());
        let off = Settings::default();
        assert!(prepare(&off, None, "x".into(), "en", "es").is_err());
        let s = settings("http://localhost:5000");
        assert!(prepare(&s, None, " ".into(), "en", "es").is_err());
        assert!(prepare(&s, None, "x".into(), "en", "auto").is_err());
        assert!(prepare(&s, None, "x".repeat(MAX_CHARS + 1), "en", "es").is_err());
    }
}
