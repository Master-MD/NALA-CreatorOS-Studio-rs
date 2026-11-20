//! **NALA-OS, ComfyUI & CineSync Auto-Discovery Bridge (`0% PII` in Source/Binary).**
//!
//! Dynamically resolves endpoints at runtime from user-local config files (`nala.env`,
//! `mcp_config.json`, environment variables) without embedding any private hostnames,
//! IPs, or keys into the repository or compiled binaries.
//!
//! Also registers `NALA-CreatorOS-Studio` in the local `NALA/AppRegistry` (`ch.nala.app-registry.v1`)
//! so `NALA-MCP-cORe` and `NALA-OS` auto-discover the running standalone app across macOS, Linux, and Windows.

use crate::net;
use crate::security;
use crate::VERSION;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NalaEndpoints {
    pub comfy_url: String,
    pub comfy_fallback_url: String,
    pub omni_url: Option<String>,
    pub ollama_url: String,
    pub cinesync_url: String,
    pub config_source: String,
    pub has_omni_key: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackendProbe {
    pub id: String,
    pub label: String,
    pub url: String,
    pub online: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NalaBridgeStatus {
    pub version: String,
    pub os: String,
    pub arch: String,
    pub config_file: String,
    pub registry_file: String,
    pub registry_written: bool,
    pub endpoints: NalaEndpoints,
    pub probes: Vec<BackendProbe>,
}

/// Cross-platform user home directory helper (zero external crates).
pub fn user_home() -> PathBuf {
    if let Ok(h) = env::var("HOME") {
        if !h.is_empty() {
            return PathBuf::from(h);
        }
    }
    if let Ok(h) = env::var("USERPROFILE") {
        if !h.is_empty() {
            return PathBuf::from(h);
        }
    }
    PathBuf::from(".")
}

/// Cross-platform user config file (`nala.env`, `chmod 0600` on Unix).
pub fn config_env_path() -> PathBuf {
    if cfg!(target_os = "windows") {
        let base = env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| user_home().join("AppData").join("Roaming"));
        base.join("NALA").join("CreatorOS-Studio").join("nala.env")
    } else {
        user_home()
            .join(".config")
            .join("nala-creatoros-studio")
            .join("nala.env")
    }
}

/// Cross-platform `NALA/AppRegistry` manifest path (`ch.nala.app-registry.v1`).
pub fn app_registry_manifest_path() -> PathBuf {
    if cfg!(target_os = "macos") {
        user_home()
            .join("Library")
            .join("Application Support")
            .join("NALA")
            .join("AppRegistry")
            .join("nala-creatoros-studio")
            .join("manifest.json")
    } else if cfg!(target_os = "windows") {
        let base = env::var("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| user_home().join("AppData").join("Roaming"));
        base.join("NALA")
            .join("AppRegistry")
            .join("nala-creatoros-studio")
            .join("manifest.json")
    } else {
        user_home()
            .join(".local")
            .join("share")
            .join("NALA")
            .join("AppRegistry")
            .join("nala-creatoros-studio")
            .join("manifest.json")
    }
}

/// Cross-platform default persistent runtime data directory.
pub fn default_data_dir() -> PathBuf {
    if let Ok(custom) = env::var("CREATOROS_DATA_DIR") {
        if !custom.trim().is_empty() {
            return PathBuf::from(custom);
        }
    }
    if cfg!(target_os = "macos") {
        user_home()
            .join("Library")
            .join("Application Support")
            .join("NALA-CreatorOS-Studio")
    } else if cfg!(target_os = "windows") {
        let base = env::var("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|_| user_home().join("AppData").join("Local"));
        base.join("NALA-CreatorOS-Studio")
    } else {
        user_home()
            .join(".local")
            .join("share")
            .join("nala-creatoros-studio")
    }
}

fn parse_env_file(path: &Path) -> Vec<(String, String)> {
    let Ok(raw) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let cleaned = trimmed.strip_prefix("export ").unwrap_or(trimmed);
        if let Some((k, v)) = cleaned.split_once('=') {
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            if !val.is_empty() {
                out.push((k.trim().to_string(), val));
            }
        }
    }
    out
}

/// Auto-discovers NALA-OS, ComfyUI, SwitchYard/Omni-Router, Ollama & CineSync endpoints from local user configs.
pub fn discover_endpoints() -> NalaEndpoints {
    let mut comfy = String::new();
    let mut omni: Option<String> = None;
    let mut ollama = String::new();
    let mut cinesync = String::new();
    let mut has_key = false;
    let mut source = "defaults".to_string();

    // 1. Check dedicated nala.env, then fallback to existing NALA-CineSync-Studio nala.env
    let env_candidates = [
        config_env_path(),
        user_home().join(".config").join("nala-cinesync-studio").join("nala.env"),
    ];
    for path in &env_candidates {
        let entries = parse_env_file(path);
        if entries.is_empty() {
            continue;
        }
        if source == "defaults" {
            source = path.file_name().and_then(|s| s.to_str()).unwrap_or("nala.env").to_string();
        }
        for (k, v) in entries {
            match k.as_str() {
                "CREATOROS_COMFY_URL" | "NALA_COMFYUI_URL" if comfy.is_empty() => comfy = v,
                "NALA_OMNI_URL" if omni.is_none() => omni = Some(v),
                "NALA_OLLAMA_URL" if ollama.is_empty() => ollama = v,
                "NALA_CINESYNC_URL" if cinesync.is_empty() => cinesync = v,
                "NALA_OMNI_API_KEY" => has_key = true,
                _ => {}
            }
        }
    }

    // 2. Check Antigravity MCP config (`nala_omni_creative_mcp` env block) if any slot is still empty.
    let mcp_cfg = user_home().join(".gemini").join("antigravity").join("mcp_config.json");
    if let Ok(raw) = fs::read_to_string(&mcp_cfg) {
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            let env_obj = &v["mcpServers"]["nala_omni_creative_mcp"]["env"];
            if comfy.is_empty() {
                if let Some(u) = env_obj["NALA_COMFYUI_URL"].as_str().filter(|s| !s.is_empty()) {
                    comfy = u.to_string();
                    source = "mcp_config.json".into();
                }
            }
            if omni.is_none() {
                if let Some(u) = env_obj["NALA_OMNI_URL"].as_str().filter(|s| !s.is_empty()) {
                    omni = Some(u.to_string());
                }
            }
            if !has_key && env_obj["NALA_OMNI_API_KEY"].as_str().map(|s| !s.is_empty()).unwrap_or(false) {
                has_key = true;
            }
        }
    }

    // 3. Explicit environment variables override file discovery.
    if let Ok(u) = env::var("CREATOROS_COMFY_URL").or_else(|_| env::var("NALA_COMFYUI_URL")) {
        if !u.trim().is_empty() {
            comfy = u.trim().to_string();
            source = "env".into();
        }
    }
    if let Ok(u) = env::var("NALA_OMNI_URL") {
        if !u.trim().is_empty() {
            omni = Some(u.trim().to_string());
        }
    }
    if let Ok(u) = env::var("NALA_OLLAMA_URL") {
        if !u.trim().is_empty() {
            ollama = u.trim().to_string();
        }
    }
    if let Ok(u) = env::var("NALA_CINESYNC_URL") {
        if !u.trim().is_empty() {
            cinesync = u.trim().to_string();
        }
    }
    if env::var("NALA_OMNI_API_KEY").map(|s| !s.trim().is_empty()).unwrap_or(false) {
        has_key = true;
    }

    if comfy.is_empty() {
        comfy = "http://127.0.0.1:8188".into();
    }
    if ollama.is_empty() {
        ollama = "http://127.0.0.1:11434".into();
    }
    if cinesync.is_empty() {
        cinesync = "http://127.0.0.1:18790".into();
    }

    NalaEndpoints {
        comfy_url: comfy,
        comfy_fallback_url: "http://127.0.0.1:8188".into(),
        omni_url: omni,
        ollama_url: ollama,
        cinesync_url: cinesync,
        config_source: source,
        has_omni_key: has_key,
    }
}

/// Resolves the best currently reachable ComfyUI endpoint (primary configured URL -> local `:8188` fallback).
pub fn resolve_active_comfy_url(ep: &NalaEndpoints) -> String {
    if net::http_json(&ep.comfy_url, "GET", "/system_stats", None, 2).map(|(c, _)| c == 200).unwrap_or(false) {
        return ep.comfy_url.clone();
    }
    if ep.comfy_url != ep.comfy_fallback_url
        && net::http_json(&ep.comfy_fallback_url, "GET", "/system_stats", None, 2)
            .map(|(c, _)| c == 200)
            .unwrap_or(false)
    {
        return ep.comfy_fallback_url.clone();
    }
    ep.comfy_url.clone()
}

/// Saves user-configured NALA endpoints to `~/.config/nala-creatoros-studio/nala.env` (`0600` on Unix).
pub fn save_config_env(
    comfy_url: &str,
    omni_url: Option<&str>,
    ollama_url: Option<&str>,
    cinesync_url: Option<&str>,
) -> Result<PathBuf, String> {
    let valid_comfy = security::validate_outbound_url(comfy_url, true)?;
    let mut lines = vec![
        "# NALA-CreatorOS-Studio local endpoint configuration (auto-managed, 0600)".to_string(),
        format!("CREATOROS_COMFY_URL=\"{}\"", valid_comfy),
    ];
    if let Some(u) = omni_url.filter(|s| !s.trim().is_empty()) {
        lines.push(format!("NALA_OMNI_URL=\"{}\"", security::validate_outbound_url(u, true)?));
    }
    if let Some(u) = ollama_url.filter(|s| !s.trim().is_empty()) {
        lines.push(format!("NALA_OLLAMA_URL=\"{}\"", security::validate_outbound_url(u, true)?));
    }
    if let Some(u) = cinesync_url.filter(|s| !s.trim().is_empty()) {
        lines.push(format!("NALA_CINESYNC_URL=\"{}\"", security::validate_outbound_url(u, true)?));
    }

    let path = config_env_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("env.tmp");
    fs::write(&tmp, format!("{}\n", lines.join("\n"))).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Writes the `ch.nala.app-registry.v1` manifest so `NALA-MCP-cORe` and `NALA-OS` auto-discover this app.
pub fn register_app_manifest(port: u16) -> Result<PathBuf, String> {
    let path = app_registry_manifest_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let manifest = json!({
        "schema": "ch.nala.app-registry.v1",
        "appId": "ch.nala.creatoros-studio-rs",
        "bundleId": "ch.nala.creatoros-studio-rs",
        "name": "NALA-CreatorOS-Studio",
        "version": VERSION,
        "platform": env::consts::OS,
        "arch": env::consts::ARCH,
        "endpoint": {
            "host": "127.0.0.1",
            "port": port,
            "basePath": "/",
            "transport": "localhost-http"
        },
        "capabilities": [
            "cinema.shot_card",
            "cinema.looks_56",
            "video.clip_qa",
            "comfy.turbo_4step",
            "comfy.vram_swap",
            "director.coverage_reshoot_ripple",
            "persona.lora_stacker",
            "restore.seedvr2",
            "dream.rsi_2click"
        ],
        "provides": [
            "media.generate",
            "comfy.workflows",
            "mcp.jsonrpc"
        ],
        "consumes": [
            "comfy.queue",
            "llm.chat",
            "cinesync.import"
        ],
        "resources": ["/api/health", "/api/mcp", "/api/media", "/api/dream/proposals"],
        "safetyMode": "SOVEREIGN_LOCAL"
    });
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, format!("{}\n", serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?))
        .map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Probes all discovered NALA backends (ComfyUI, SwitchYard/Omni-Router, Ollama, CineSync-Studio).
pub fn probe_nala_ecosystem(port: u16) -> NalaBridgeStatus {
    let ep = discover_endpoints();
    let reg_res = register_app_manifest(port);
    let mut probes = Vec::new();

    // Primary ComfyUI
    let comfy_ok = net::http_json(&ep.comfy_url, "GET", "/system_stats", None, 2);
    probes.push(match comfy_ok {
        Ok((200, v)) => {
            let dev = v["devices"][0]["name"].as_str().unwrap_or("GPU");
            let ver = v["system"]["comfyui_version"].as_str().unwrap_or("ok");
            BackendProbe {
                id: "comfy-primary".into(),
                label: "ComfyUI Primary".into(),
                url: ep.comfy_url.clone(),
                online: true,
                detail: format!("{} ({})", dev, ver),
            }
        }
        _ => BackendProbe {
            id: "comfy-primary".into(),
            label: "ComfyUI Primary".into(),
            url: ep.comfy_url.clone(),
            online: false,
            detail: "Standby / offline".into(),
        },
    });

    // Local ComfyUI fallback if primary differs
    if ep.comfy_url != ep.comfy_fallback_url {
        let loc = net::http_json(&ep.comfy_fallback_url, "GET", "/system_stats", None, 2)
            .map(|(c, _)| c == 200)
            .unwrap_or(false);
        probes.push(BackendProbe {
            id: "comfy-local".into(),
            label: "ComfyUI Local Fallback".into(),
            url: ep.comfy_fallback_url.clone(),
            online: loc,
            detail: if loc { "Online (localhost)".into() } else { "Standby".into() },
        });
    }

    // Ollama / Local LLM for Dream Triple-Council
    let oll = net::http_json(&ep.ollama_url, "GET", "/api/tags", None, 2);
    probes.push(match oll {
        Ok((200, v)) => {
            let n = v["models"].as_array().map(|a| a.len()).unwrap_or(0);
            BackendProbe {
                id: "ollama".into(),
                label: "Local Ollama GPU (Dream Council)".into(),
                url: ep.ollama_url.clone(),
                online: true,
                detail: format!("{} model(s) ready", n),
            }
        }
        _ => BackendProbe {
            id: "ollama".into(),
            label: "Local Ollama GPU (Dream Council)".into(),
            url: ep.ollama_url.clone(),
            online: false,
            detail: "Standby".into(),
        },
    });

    // NALA-CineSync-Studio NLE Bridge
    let cs = net::http_json(&ep.cinesync_url, "GET", "/api/health", None, 2)
        .or_else(|_| net::http_json(&ep.cinesync_url, "GET", "/health", None, 2));
    probes.push(match cs {
        Ok((200, _)) => BackendProbe {
            id: "cinesync".into(),
            label: "NALA-CineSync-Studio NLE Bridge".into(),
            url: ep.cinesync_url.clone(),
            online: true,
            detail: "Connected — 1-Click Timeline Send active".into(),
        },
        _ => BackendProbe {
            id: "cinesync".into(),
            label: "NALA-CineSync-Studio NLE Bridge".into(),
            url: ep.cinesync_url.clone(),
            online: false,
            detail: "Start NALA-CineSync-Studio on :18790 for 1-Click Send".into(),
        },
    });

    NalaBridgeStatus {
        version: VERSION.to_string(),
        os: env::consts::OS.to_string(),
        arch: env::consts::ARCH.to_string(),
        config_file: config_env_path().display().to_string(),
        registry_file: app_registry_manifest_path().display().to_string(),
        registry_written: reg_res.is_ok(),
        endpoints: ep,
        probes,
    }
}

/// Sends a rendered local image or video directly into a running `NALA-CineSync-Studio` instance.
pub fn send_media_to_cinesync(media_path: &Path) -> Result<Value, String> {
    if !media_path.exists() {
        return Err(format!("Media file not found: {}", media_path.display()));
    }
    let ep = discover_endpoints();
    let payload = json!({
        "paths": [media_path.display().to_string()],
        "source": "nala-creatoros-studio-rs"
    });
    let (code, body) = net::http_json(&ep.cinesync_url, "POST", "/api/import", Some(&payload), 10)?;
    if code >= 400 {
        return Err(format!("CineSync rejected import (HTTP {}): {}", code, body));
    }
    Ok(json!({
        "ok": true,
        "cinesync_url": ep.cinesync_url,
        "sent": media_path.display().to_string(),
        "response": body
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_safe_default_endpoints() {
        let ep = discover_endpoints();
        assert!(ep.comfy_url.starts_with("http://") || ep.comfy_url.starts_with("https://"));
        assert!(ep.cinesync_url.contains("18790") || ep.cinesync_url.starts_with("http"));
    }
}
