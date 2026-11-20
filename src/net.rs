//! Zero-dependency HTTP/1.1 client (stdlib `TcpStream` for HTTP, system `curl` fallback for LAN/private HTTPS).
//!
//! Mirrors the lightweight architecture of `NALA-CineSync-Studio` (`0` heavy async runtime crates).

use crate::security;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::process::{Command, Stdio};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct ParsedUrl {
    pub https: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

pub fn parse_url(url: &str) -> Result<ParsedUrl, String> {
    let valid = security::validate_outbound_url(url, true)?;
    let (https, rest) = if let Some(r) = valid.strip_prefix("https://") {
        (true, r)
    } else if let Some(r) = valid.strip_prefix("http://") {
        (false, r)
    } else {
        return Err("URL must begin with http:// or https://".into());
    };
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].trim_end_matches('/').to_string()),
        None => (rest, String::new()),
    };
    let (host, port) = match hostport.rsplit_once(':') {
        Some((h, p)) if !h.contains(']') && p.chars().all(|c| c.is_ascii_digit()) => {
            let parsed = p.parse::<u16>().map_err(|_| "Invalid TCP port".to_string())?;
            (h.to_string(), parsed)
        }
        _ => (hostport.to_string(), if https { 443 } else { 80 }),
    };
    Ok(ParsedUrl {
        https,
        host,
        port,
        path,
    })
}

fn dechunk(body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < body.len() {
        let Some(nl) = body[i..].windows(2).position(|w| w == b"\r\n") else {
            break;
        };
        let size_str = String::from_utf8_lossy(&body[i..i + nl]);
        let size = usize::from_str_radix(size_str.split(';').next().unwrap_or("0").trim(), 16).unwrap_or(0);
        i += nl + 2;
        if size == 0 || i + size > body.len() {
            if size > 0 && i < body.len() {
                out.extend_from_slice(&body[i..]);
            }
            break;
        }
        out.extend_from_slice(&body[i..i + size]);
        i += size + 2;
    }
    out
}

fn via_curl(
    u: &ParsedUrl,
    base: &str,
    method: &str,
    path: &str,
    headers: &[(String, String)],
    body: &[u8],
    timeout_s: u64,
) -> Result<(u16, Vec<u8>), String> {
    let full = format!("{}{}", base.trim_end_matches('/'), path);
    let mut cmd = Command::new("curl");
    let flag = if security::is_private_or_loopback_host(&u.host) { "-sk" } else { "-s" };
    cmd.args([flag, "-m", &timeout_s.to_string(), "-X", method, "-w", "\n%{http_code}"]);
    for (k, v) in headers {
        cmd.args(["-H", &format!("{}: {}", k, v)]);
    }
    if !body.is_empty() {
        cmd.args(["--data-binary", "@-"]);
    }
    cmd.arg(&full)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| format!("Failed to spawn curl: {}", e))?;
    if let Some(mut si) = child.stdin.take() {
        let _ = si.write_all(body);
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let mut data = out.stdout;
    let nl = data.iter().rposition(|b| *b == b'\n').ok_or("Empty curl response")?;
    let code: u16 = String::from_utf8_lossy(&data[nl + 1..]).trim().parse().unwrap_or(0);
    data.truncate(nl);
    if code == 0 {
        return Err(format!("Unreachable host {}:{}", u.host, u.port));
    }
    Ok((code, data))
}

pub fn http_raw(
    base: &str,
    method: &str,
    path: &str,
    headers: &[(String, String)],
    body: &[u8],
    timeout_s: u64,
) -> Result<(u16, Vec<u8>), String> {
    let u = parse_url(base)?;
    if u.https {
        return via_curl(&u, base, method, path, headers, body, timeout_s);
    }
    let addr = (u.host.as_str(), u.port)
        .to_socket_addrs()
        .map_err(|e| e.to_string())?
        .next()
        .ok_or_else(|| format!("Cannot resolve {}:{}", u.host, u.port))?;
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(timeout_s.min(5)))
        .map_err(|e| format!("Cannot connect to {}:{} ({})", u.host, u.port, e))?;
    stream.set_read_timeout(Some(Duration::from_secs(timeout_s))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(20))).ok();

    let mut head = format!(
        "{} {}{} HTTP/1.1\r\nHost: {}:{}\r\nConnection: close\r\nAccept: application/json\r\n",
        method, u.path, path, u.host, u.port
    );
    for (k, v) in headers {
        head.push_str(&format!("{}: {}\r\n", k, v));
    }
    if !body.is_empty() || method == "POST" || method == "PUT" {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");

    stream.write_all(head.as_bytes()).map_err(|e| e.to_string())?;
    stream.write_all(body).map_err(|e| e.to_string())?;

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|e| format!("Read error/timeout: {}", e))?;
    let sep = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("Invalid HTTP response")?;
    let header_str = String::from_utf8_lossy(&raw[..sep]);
    let code: u16 = header_str
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    let chunked = header_str.to_ascii_lowercase().contains("transfer-encoding: chunked");
    let body_slice = &raw[sep + 4..];
    Ok((code, if chunked { dechunk(body_slice) } else { body_slice.to_vec() }))
}

pub fn http_json(
    base: &str,
    method: &str,
    path: &str,
    body: Option<&Value>,
    timeout_s: u64,
) -> Result<(u16, Value), String> {
    let mut headers = Vec::new();
    let payload = if let Some(b) = body {
        headers.push(("Content-Type".into(), "application/json".into()));
        b.to_string().into_bytes()
    } else {
        Vec::new()
    };
    let (code, bytes) = http_raw(base, method, path, &headers, &payload, timeout_s)?;
    let parsed = serde_json::from_slice::<Value>(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).to_string()));
    Ok((code, parsed))
}

pub fn pct_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}
