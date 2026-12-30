//! Multi-threaded Native Rust HTTP/1.1 Studio Server (`std::net::TcpListener`).
//!
//! Serves the embedded 5-Language AAA Studio Cockpit (`ui/index.html`), Live Media Gallery,
//! NALA-OS Auto-Bridge, ComfyUI Job Queue, 2-Click Dream/REA/RSI Studio & 22-Tool MCP API
//! with `sHeriFF` `SEC-04` 10 MiB body cap and `SEC-05` security headers.

use crate::cinema::{self, ShotCard};
use crate::clip_qa;
use crate::comfy;
use crate::director;
use crate::dream_rsi;
use crate::jobs;
use crate::mcp::{self, McpContext};
use crate::nala_bridge;
use crate::persona::{LoraArch, Persona, PersonaVault};
use crate::security;
use crate::turbo;
use crate::vram;
use crate::workflows;
use crate::VERSION;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const STUDIO_HTML: &str = include_str!("../ui/index.html");

struct HttpRequest {
    method: String,
    path: String,
    query: HashMap<String, String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3])
                    .ok()
                    .and_then(|h| u8::from_str_radix(h, 16).ok())
                {
                    out.push(v);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

fn parse_query(q: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for pair in q.split('&').filter(|s| !s.is_empty()) {
        if let Some((k, v)) = pair.split_once('=') {
            map.insert(url_decode(k), url_decode(v));
        } else {
            map.insert(url_decode(pair), String::new());
        }
    }
    map
}

fn send_response(stream: &mut TcpStream, code: u16, mime: &str, body: &[u8]) {
    let reason = match code {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        413 => "Payload Too Large",
        _ => "Internal Server Error",
    };
    let sec = security::security_headers(VERSION);
    let hdr = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\n{}Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        code,
        reason,
        mime,
        body.len(),
        sec
    );
    let _ = stream.write_all(hdr.as_bytes());
    let _ = stream.write_all(body);
}

fn send_json(stream: &mut TcpStream, code: u16, value: &Value) {
    send_response(
        stream,
        code,
        "application/json; charset=utf-8",
        value.to_string().as_bytes(),
    );
}

fn read_request(stream: &mut TcpStream) -> Result<Option<HttpRequest>, u16> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(security::HTTP_IO_TIMEOUT_SECS)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(security::HTTP_IO_TIMEOUT_SECS)));
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).map_err(|_| 400u16)? == 0 {
        return Ok(None);
    }
    if request_line.len() > 4096 {
        return Err(413);
    }
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Err(400);
    }
    let method = parts[0].to_string();
    let full_target = parts[1];
    let (raw_path, raw_query) = match full_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (full_target, ""),
    };
    let path = url_decode(raw_path);
    let query = parse_query(raw_query);

    let mut headers = HashMap::new();
    let mut content_len: usize = 0;
    let mut header_bytes: usize = request_line.len();
    let mut header_lines: usize = 0;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).map_err(|_| 400u16)?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        header_lines += 1;
        header_bytes += n;
        if header_lines > security::MAX_HEADER_LINES || header_bytes > security::MAX_HEADER_BYTES {
            return Err(413);
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" {
                content_len = val.parse().unwrap_or(0);
            }
            headers.insert(key, val);
        }
    }
    if content_len > security::MAX_BODY_BYTES {
        return Err(413);
    }
    let mut body = vec![0u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut body).map_err(|_| 400u16)?;
    }
    Ok(Some(HttpRequest {
        method,
        path,
        query,
        headers,
        body,
    }))
}

fn parse_body_json(req: &HttpRequest) -> Value {
    serde_json::from_slice(&req.body).unwrap_or_else(|_| json!({}))
}

fn serve_safe_file(stream: &mut TcpStream, dir: &Path, filename: &str) {
    let Ok(safe) = security::sanitize_filename(filename) else {
        send_json(stream, 403, &json!({ "error": "SEC-03 invalid filename" }));
        return;
    };
    let target = dir.join(&safe);
    match fs::read(&target) {
        Ok(bytes) => send_response(stream, 200, jobs::mime_for_file(&target), &bytes),
        Err(_) => send_json(stream, 404, &json!({ "error": "File not found" })),
    }
}

fn handle_client(mut stream: TcpStream, ctx: Arc<McpContext>) {
    let req = match read_request(&mut stream) {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(code) => {
            send_json(&mut stream, code, &json!({ "error": format!("HTTP {}", code) }));
            return;
        }
    };

    let segs: Vec<&str> = req.path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();
    match (req.method.as_str(), segs.as_slice()) {
        ("GET", []) | ("GET", ["index.html"]) => {
            send_response(&mut stream, 200, "text/html; charset=utf-8", STUDIO_HTML.as_bytes());
        }
        ("GET", ["api", "health"]) => {
            send_json(
                &mut stream,
                200,
                &json!({
                    "ok": true,
                    "engine": "NALA-CreatorOS-Studio-rs",
                    "version": VERSION,
                    "ssot_ok": crate::version_ssot_ok(),
                    "os": std::env::consts::OS,
                    "arch": std::env::consts::ARCH,
                    "zero_python": true,
                    "zero_node": true,
                    "looks": cinema::studio_looks().len(),
                    "workflows": workflows::list_workflows(&ctx.workflows_dir).len(),
                    "mcp_tools": mcp::tools_list().as_array().map(|a| a.len()).unwrap_or(0),
                }),
            );
        }
        ("GET", ["api", "machine"]) => {
            let st = comfy::probe_machine(&ctx.active_comfy_url());
            send_json(&mut stream, 200, &serde_json::to_value(st).unwrap_or(Value::Null));
        }
        ("GET", ["api", "nala", "status"]) => {
            let st = nala_bridge::probe_nala_ecosystem(ctx.port);
            send_json(&mut stream, 200, &serde_json::to_value(st).unwrap_or(Value::Null));
        }
        ("POST", ["api", "nala", "config"]) => {
            let b = parse_body_json(&req);
            let comfy = b["comfy_url"].as_str().unwrap_or("http://127.0.0.1:8188");
            match nala_bridge::save_config_env(
                comfy,
                b["omni_url"].as_str(),
                b["ollama_url"].as_str(),
                b["cinesync_url"].as_str(),
            ) {
                Ok(p) => {
                    let st = nala_bridge::probe_nala_ecosystem(ctx.port);
                    send_json(&mut stream, 200, &json!({ "ok": true, "saved_to": p.display().to_string(), "status": st }));
                }
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "nala", "send-to-cinesync"]) => {
            let b = parse_body_json(&req);
            let target = if let Some(fname) = b["filename"].as_str() {
                match security::sanitize_filename(fname) {
                    Ok(safe) => {
                        let p1 = ctx.jobs.media_dir().join(&safe);
                        if p1.exists() { p1 } else { ctx.jobs.uploads_dir().join(&safe) }
                    }
                    Err(e) => {
                        send_json(&mut stream, 403, &json!({ "error": e }));
                        return;
                    }
                }
            } else if let Some(raw) = b["path"].as_str() {
                Path::new(raw).to_path_buf()
            } else {
                send_json(&mut stream, 400, &json!({ "error": "Provide 'filename' or 'path'" }));
                return;
            };
            match nala_bridge::send_media_to_cinesync(&target) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "upload"]) => {
            let fname = req
                .query
                .get("filename")
                .cloned()
                .or_else(|| req.headers.get("x-filename").cloned())
                .unwrap_or_else(|| "upload.png".into());
            if req.body.is_empty() {
                send_json(&mut stream, 400, &json!({ "error": "Empty upload body" }));
                return;
            }
            let comfy_url = ctx.active_comfy_url();
            match ctx.jobs.save_and_upload(&fname, &req.body, Some(&comfy_url)) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("GET", ["api", "media"]) => {
            send_json(&mut stream, 200, &json!({ "media": ctx.jobs.list_media() }));
        }
        ("GET", ["api", "media", fname]) => {
            serve_safe_file(&mut stream, &ctx.jobs.media_dir(), fname);
        }
        ("GET", ["api", "uploads", fname]) => {
            serve_safe_file(&mut stream, &ctx.jobs.uploads_dir(), fname);
        }
        ("GET", ["api", "jobs"]) => {
            send_json(&mut stream, 200, &json!({ "jobs": ctx.jobs.list_jobs() }));
        }
        ("POST", ["api", "jobs", "submit"]) => {
            let b = parse_body_json(&req);
            let label = b["label"].as_str().unwrap_or("Custom ComfyUI Graph");
            let graph = match b.get("graph") {
                Some(g) if g.is_object() => g.clone(),
                _ => {
                    send_json(&mut stream, 400, &json!({ "error": "Missing ComfyUI API 'graph' object" }));
                    return;
                }
            };
            let vram_gb = b["vram_profile_gb"].as_u64().unwrap_or(24) as u32;
            let arch = match b["arch"].as_str().unwrap_or("video") {
                "krea" => LoraArch::Krea,
                "klein" => LoraArch::Klein,
                "flux3" => LoraArch::Flux3,
                _ => LoraArch::Video,
            };
            let job = ctx.jobs.submit_graph(label, graph, ctx.active_comfy_url(), vram_gb, arch, 1, None);
            send_json(&mut stream, 200, &json!({ "ok": true, "job": job }));
        }
        ("GET", ["api", "cinema", "catalog"]) => {
            send_json(&mut stream, 200, &cinema::full_catalog_json());
        }
        ("POST", ["api", "cinema", "compose"]) => {
            let b = parse_body_json(&req);
            match serde_json::from_value::<ShotCard>(b.clone()) {
                Ok(card) => {
                    let prompt = cinema::compose_shot_card(&card, b["light_override"].as_str());
                    let sweep = cinema::compose_four_light_sweep(&card);
                    send_json(&mut stream, 200, &json!({ "prompt": prompt, "four_light_sweep": sweep }));
                }
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e.to_string() })),
            }
        }
        ("GET", ["api", "looks"]) => {
            let q = req.query.get("q").map(|s| s.as_str());
            let fam = req.query.get("family").map(|s| s.as_str());
            let list = cinema::filter_looks(q, fam);
            send_json(&mut stream, 200, &json!({ "count": list.len(), "looks": list }));
        }
        ("GET", ["api", "turbo", "catalog"]) => {
            send_json(
                &mut stream,
                200,
                &json!({
                    "recipes": turbo::TURBO_RECIPES,
                    "transitions": turbo::TRANSITION_EFFECTS,
                    "ltx_ic_effects": turbo::LTX_IC_EFFECTS,
                    "training_engines": crate::persona::TRAINING_ENGINES,
                }),
            );
        }
        ("POST", ["api", "turbo", "build"]) => {
            let b = parse_body_json(&req);
            match mcp::dispatch_tool(&ctx, "build_turbo_graph", &b) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("GET", ["api", "vram", "manifest"]) => {
            send_json(&mut stream, 200, &json!({ "profiles": vram::VRAM_PROFILES, "rules": vram::swap_manifest() }));
        }
        ("POST", ["api", "vram", "downgrade"]) => {
            let b = parse_body_json(&req);
            let prof = b["profile_gb"].as_u64().unwrap_or(12) as u32;
            let graph = b.get("graph").cloned().unwrap_or_else(|| json!({}));
            let res = vram::downgrade_graph(&graph, prof, None);
            send_json(&mut stream, 200, &serde_json::to_value(res).unwrap_or(Value::Null));
        }
        ("POST", ["api", "qa", "check"]) => {
            let b = parse_body_json(&req);
            let Some(p) = b["path"].as_str() else {
                send_json(&mut stream, 400, &json!({ "error": "Missing 'path'" }));
                return;
            };
            let take = b["take"].as_u64().unwrap_or(1).clamp(1, 2) as u8;
            let loop_chk = b["check_loop_seam"].as_bool().unwrap_or(false);
            match clip_qa::inspect_clip(Path::new(p), take, loop_chk) {
                Ok(rep) => send_json(&mut stream, 200, &serde_json::to_value(rep).unwrap_or(Value::Null)),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "director", "coverage"]) => {
            let b = parse_body_json(&req);
            match serde_json::from_value::<ShotCard>(b) {
                Ok(card) => {
                    let plan = director::plan_three_shot_coverage(&card);
                    send_json(&mut stream, 200, &serde_json::to_value(plan).unwrap_or(Value::Null));
                }
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e.to_string() })),
            }
        }
        ("POST", ["api", "director", "reshoot"]) => {
            let b = parse_body_json(&req);
            match mcp::dispatch_tool(&ctx, "build_reshoot_graph", &b) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "director", "ripple"]) => {
            let b = parse_body_json(&req);
            match mcp::dispatch_tool(&ctx, "build_ripple_graph", &b) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "director", "long-take"]) => {
            let b = parse_body_json(&req);
            match mcp::dispatch_tool(&ctx, "build_long_take_plan", &b) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "turbo", "fasth3"]) => {
            let b = parse_body_json(&req);
            match mcp::dispatch_tool(&ctx, "build_fasth3_v2_graph", &b) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "turbo", "flux3-ref"]) => {
            let b = parse_body_json(&req);
            match mcp::dispatch_tool(&ctx, "build_flux3_klein_ref", &b) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "nala", "sync-vault"]) => {
            match mcp::dispatch_tool(&ctx, "sync_cinesync_vault", &json!({})) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("GET", ["api", "personas"]) => {
            let vault = PersonaVault::load(&ctx.persona_path());
            send_json(&mut stream, 200, &serde_json::to_value(vault).unwrap_or(Value::Null));
        }
        ("POST", ["api", "personas"]) => {
            let b = parse_body_json(&req);
            let mut vault = PersonaVault::load(&ctx.persona_path());
            match serde_json::from_value::<Persona>(b) {
                Ok(p) => {
                    let saved = vault.upsert(p);
                    if let Err(e) = vault.save_atomic(&ctx.persona_path()) {
                        send_json(&mut stream, 500, &json!({ "error": e }));
                        return;
                    }
                    send_json(&mut stream, 200, &json!({ "saved": saved, "vault": vault }));
                }
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e.to_string() })),
            }
        }
        ("POST", ["api", "training", "plan"]) => {
            let b = parse_body_json(&req);
            match mcp::dispatch_tool(&ctx, "prepare_lora_training", &b) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("GET", ["api", "workflows"]) => {
            let list = workflows::list_workflows(&ctx.workflows_dir);
            send_json(&mut stream, 200, &json!({ "count": list.len(), "workflows": list }));
        }
        ("GET", ["api", "workflows", id]) => match workflows::load_workflow_json(&ctx.workflows_dir, id) {
            Ok(v) => send_json(&mut stream, 200, &v),
            Err(e) => send_json(&mut stream, 404, &json!({ "error": e })),
        },
        ("POST", ["api", "workflows", "convert"]) => {
            let b = parse_body_json(&req);
            match mcp::dispatch_tool(&ctx, "convert_comfy_editor_to_api", &b) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "restore", "plan"]) => {
            let b = parse_body_json(&req);
            match mcp::dispatch_tool(&ctx, "plan_seedvr_restore", &b) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("GET", ["api", "dream", "proposals"]) => {
            send_json(&mut stream, 200, &json!({ "proposals": dream_rsi::list_proposals() }));
        }
        ("POST", ["api", "dream", "council-run"]) => {
            let b = parse_body_json(&req);
            let pid = b["proposal_id"].as_str().unwrap_or("DREAM-COS-01-COMFY-WS-LIVE");
            let rounds = b["rounds"].as_u64().unwrap_or(5) as u8;
            match dream_rsi::run_local_triple_council(pid, rounds) {
                Ok(res) => send_json(&mut stream, 200, &serde_json::to_value(res).unwrap_or(Value::Null)),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "dream", "apply"]) => {
            let b = parse_body_json(&req);
            let pid = b["proposal_id"].as_str().unwrap_or("");
            let stage = b["stage"].as_str().unwrap_or("arm");
            let token = b["confirm_token"].as_str();
            match dream_rsi::handle_two_click_gate(pid, stage, token) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "dream", "compile-prompt"]) => {
            let b = parse_body_json(&req);
            let pid = b["proposal_id"].as_str().unwrap_or("");
            let ide = b["ide"].as_str().unwrap_or("antigravity");
            match dream_rsi::compile_multi_ide_prompt(pid, ide) {
                Ok(v) => send_json(&mut stream, 200, &v),
                Err(e) => send_json(&mut stream, 400, &json!({ "error": e })),
            }
        }
        ("POST", ["api", "mcp"]) => {
            let b = parse_body_json(&req);
            let resp = mcp::handle_jsonrpc(&ctx, &b);
            send_json(&mut stream, 200, &resp);
        }
        _ => send_json(&mut stream, 404, &json!({ "error": "Not found" })),
    }
}

/// Starts the Native Rust HTTP/1.1 Studio Server (blocking loop).
pub fn serve(bind: &str, port: u16, ctx: McpContext) -> Result<(), String> {
    let addr = format!("{}:{}", bind, port);
    let listener = TcpListener::bind(&addr).map_err(|e| format!("Failed to bind {}: {}", addr, e))?;
    let _ = nala_bridge::register_app_manifest(port);
    println!("NALA-CreatorOS-Studio-rs v{} · {}-{}", VERSION, std::env::consts::OS, std::env::consts::ARCH);
    println!("  Studio Cockpit : http://{}:{}", bind, port);
    println!("  MCP Endpoint   : http://{}:{}/api/mcp  (or --stdio-mcp)", bind, port);
    println!("  ComfyUI Target : {}", ctx.comfy_url);
    println!("  Data Dir       : {}", ctx.data_dir.display());

    let shared = Arc::new(ctx);
    for stream in listener.incoming().flatten() {
        let c = Arc::clone(&shared);
        thread::spawn(move || handle_client(stream, c));
    }
    Ok(())
}
