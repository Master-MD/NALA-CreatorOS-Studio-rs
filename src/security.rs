//! `sHeriFF` 6-Layer Defensive Security Shield (`SEC-01`..`SEC-06`).
//!
//! Enforces SSRF protection, HTML/SVG breakout sanitization, canonical path-traversal &
//! shell-injection blocking, 10 MiB request caps, Slowloris header/timeout limits, and
//! strict CSP + security headers — while remaining 100% sovereign (no third-party real-person
//! upload bans or demo censorship locks).

use std::path::{Component, Path, PathBuf};

/// `SEC-04`: Maximum HTTP request body size (10 MiB) to prevent memory DoS.
pub const MAX_BODY_BYTES: usize = 10 * 1024 * 1024;

/// `SEC-06`: Maximum HTTP header lines & total header bytes against Slowloris / header flood DoS.
pub const MAX_HEADER_LINES: usize = 128;
pub const MAX_HEADER_BYTES: usize = 16 * 1024;
pub const HTTP_IO_TIMEOUT_SECS: u64 = 15;

/// `SEC-05` + `SEC-06`: Standard hardened security headers attached to every HTTP response.
pub fn security_headers(version: &str) -> String {
    format!(
        "X-Content-Type-Options: nosniff\r\n\
         X-Frame-Options: SAMEORIGIN\r\n\
         Referrer-Policy: no-referrer\r\n\
         Permissions-Policy: camera=(), microphone=(), geolocation=()\r\n\
         Content-Security-Policy: default-src 'self'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self'\r\n\
         X-NALA-Version: {}\r\n",
        version
    )
}

/// `SEC-01`: Validates an outbound URL against SSRF & cloud metadata endpoints.
pub fn validate_outbound_url(raw: &str, allow_local_lan: bool) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 2048 {
        return Err("URL must be between 1 and 2048 characters".into());
    }
    if trimmed.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err("URL contains illegal control characters".into());
    }
    let rest = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .ok_or_else(|| "URL must start with http:// or https://".to_string())?;
    let authority = rest.split('/').next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err("URL authority is empty or contains credentials".into());
    }
    let host_raw = if authority.starts_with('[') {
        authority
            .split(']')
            .next()
            .unwrap_or("")
            .trim_start_matches('[')
    } else {
        authority.split(':').next().unwrap_or("")
    };
    let host = host_raw.to_ascii_lowercase();
    if host.is_empty() {
        return Err("URL host is empty".into());
    }

    if host == "0.0.0.0"
        || host == "::"
        || host.starts_with("169.254.")
        || host.starts_with("fe80:")
        || host == "metadata.google.internal"
        || host == "metadata.goog"
    {
        return Err(format!("SEC-01 blocked metadata/unspecified host: {}", host));
    }

    if !allow_local_lan && is_private_or_loopback_host(&host) {
        return Err(format!("SEC-01 blocked private/loopback host: {}", host));
    }

    Ok(trimmed.to_string())
}

/// Returns `true` if `host` refers to loopback, RFC1918, CGNAT, or local `.lan`/`.local` domains.
pub fn is_private_or_loopback_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    if h == "localhost" || h == "::1" || h.starts_with("127.") {
        return true;
    }
    let parts: Vec<u32> = h.split('.').filter_map(|p| p.parse().ok()).collect();
    if parts.len() == 4 {
        return parts[0] == 10
            || (parts[0] == 192 && parts[1] == 168)
            || (parts[0] == 172 && (16..=31).contains(&parts[1]))
            || (parts[0] == 100 && (64..=127).contains(&parts[1]))
            || (parts[0] == 169 && parts[1] == 254);
    }
    h.ends_with(".local") || h.ends_with(".lan") || h.ends_with(".box") || h.ends_with(".ts.net") || !h.contains('.')
}

/// `SEC-02`: Strips dangerous HTML/SVG/CSS breakout sequences from untrusted text.
pub fn sanitize_text(input: &str, max_len: usize) -> String {
    let mut cleaned = String::with_capacity(input.len().min(max_len));
    for ch in input.chars() {
        if cleaned.len() >= max_len {
            break;
        }
        if ch == '\0' || (ch.is_control() && ch != '\n' && ch != '\t') {
            continue;
        }
        cleaned.push(ch);
    }
    cleaned
        .replace("</script", "&lt;/script")
        .replace("<script", "&lt;script")
        .replace("</style", "&lt;/style")
        .replace("javascript:", "")
}

/// `SEC-03`: Validates a single safe filename (no slashes, no `..`, no control bytes).
pub fn sanitize_filename(name: &str) -> Result<String, String> {
    let s = name.trim();
    if s.is_empty() || s.len() > 180 {
        return Err("SEC-03 invalid filename length".into());
    }
    if s.starts_with('.') || s.contains("..") || s.contains('/') || s.contains('\\') || s.contains('\0') {
        return Err(format!("SEC-03 path traversal blocked in filename: {}", s));
    }
    if !s
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ' '))
    {
        return Err(format!("SEC-03 unsafe characters in filename: {}", s));
    }
    Ok(s.to_string())
}

/// `SEC-03`: Safely joins a relative path under `root`, rejecting any traversal outside `root`.
pub fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, String> {
    if rel.contains('\0') {
        return Err("SEC-03 null byte in path".into());
    }
    let rel_path = Path::new(rel);
    let mut out = PathBuf::from(root);
    for comp in rel_path.components() {
        match comp {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("SEC-03 path traversal blocked: {}", rel));
            }
        }
    }
    Ok(out)
}

/// `SEC-03`: Verifies via `fs::canonicalize` that an existing `target` stays strictly inside `root`
/// (prevents symlink escape during zero-copy vault handoff).
pub fn canonical_contained_path(root: &Path, target: &Path) -> Result<PathBuf, String> {
    let c_root = std::fs::canonicalize(root).map_err(|e| format!("SEC-03 invalid root: {}", e))?;
    let c_target = std::fs::canonicalize(target).map_err(|e| format!("SEC-03 invalid target: {}", e))?;
    if !c_target.starts_with(&c_root) {
        return Err("SEC-03 canonical containment violation (symlink/directory escape blocked)".into());
    }
    Ok(c_target)
}

/// `SEC-03`: Validates an identifier slug (`a-z0-9_-`, max 48 chars).
pub fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_sep = true;
    for ch in raw.chars() {
        let low = ch.to_ascii_lowercase();
        if low.is_ascii_alphanumeric() {
            out.push(low);
            prev_sep = false;
        } else if !prev_sep && (low == '_' || low == '-' || low.is_whitespace()) {
            out.push('_');
            prev_sep = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    out.trim_matches('_').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_metadata_ssrf_and_emits_csp() {
        assert!(validate_outbound_url("http://169.254.169.254/latest/meta-data", true).is_err());
        assert!(validate_outbound_url("http://0.0.0.0:8188", true).is_err());
        assert!(validate_outbound_url("file:///etc/passwd", true).is_err());
        assert!(validate_outbound_url("http://127.0.0.1:8188", false).is_err());
        assert!(validate_outbound_url("http://127.0.0.1:8188", true).is_ok());
        let hdr = security_headers("1.2.0");
        assert!(hdr.contains("Content-Security-Policy:"));
        assert!(hdr.contains("Permissions-Policy:"));
        assert!(hdr.contains("X-NALA-Version: 1.2.0"));
    }

    #[test]
    fn blocks_path_traversal_and_xss() {
        assert!(sanitize_filename("../secret.json").is_err());
        assert!(sanitize_filename(".hidden").is_err());
        assert!(sanitize_filename("render_01.mp4").is_ok());
        assert!(safe_join(Path::new("/tmp/root"), "../../etc/passwd").is_err());
        assert_eq!(safe_join(Path::new("/tmp/root"), "sub/ok.json").unwrap(), PathBuf::from("/tmp/root/sub/ok.json"));
        let clean = sanitize_text("hi </style><script>alert(1)</script>", 100);
        assert!(!clean.contains("<script"));
        assert!(!clean.contains("</style"));
    }
}
