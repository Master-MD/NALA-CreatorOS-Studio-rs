//! Multi-threaded Native Rust HTTP/1.1 Studio Server (`std::net::TcpListener`).
//!
//! Serves both the embedded zero-build Studio Cockpit (`ui/index.html`) and the full
//! REST + JSON-RPC 2.0 MCP API (`/api/*`) with `sHeriFF` `SEC-04` 10 MiB cap and `SEC-05` headers.

use crate::cinema::{self, ShotCard};
use crate::clip_qa;
use crate::comfy;
use crate::director;
use crate::mcp::{self, McpContext};
use crate::persona::{self, Persona, PersonaVault};
use crate::security;
use crate::turbo;
use crate::vram;
use crate::workflows;
use crate::VERSION;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::thread;

const STUDIO_HTML: &str = include_str!("../ui/index.html");

struct HttpRequest {
    method: String,
    path: String,
    query: HashMap<String, String>,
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
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).map_err(|_| 400u16)? == 0 {
        return Ok(None);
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

    let mut content_len: usize = 0;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).map_err(|_| 400u16)?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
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
        body,
    }))
}

fn parse_body_json(req: &HttpRequest) -> Value {
    serde_json::from_slice(&req.body).unwrap_or_else(|_| json!({}))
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
                    "zero_python": true,
                    "zero_node": true,
                    "looks": cinema::studio_looks().len(),
                    "workflows": workflows::list_workflows(&ctx.workflows_dir).len(),
                }),
            );
        }
        ("GET", ["api", "machine"]) => {
            let st = comfy::probe_machine(&ctx.comfy_url);
            send_json(&mut stream, 200, &serde_json::to_value(st).unwrap_or(Value::Null));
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
                    "training_engines": persona::TRAINING_ENGINES,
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
            let manifest = vram::swap_manifest();
            send_json(&mut stream, 200, &json!({ "profiles": vram::VRAM_PROFILES, "rules": manifest }));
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
    println!("NALA-CreatorOS-Studio-rs v{} · {}-{}", VERSION, std::env::consts::OS, std::env::consts::ARCH);
    println!("  Studio Cockpit : http://{}:{}", bind, port);
    println!("  MCP Endpoint   : http://{}:{}/api/mcp  (or --stdio-mcp)", bind, port);
    println!("  ComfyUI Target : {}", ctx.comfy_url);
    println!("  Workflows Dir  : {}", ctx.workflows_dir.display());

    let shared = Arc::new(ctx);
    for stream in listener.incoming().flatten() {
        let c = Arc::clone(&shared);
        thread::spawn(move || handle_client(stream, c));
    }
    Ok(())
}
