//! Native Rust ComfyUI Execution Client.
//!
//! Connects to any local or LAN/Cluster ComfyUI endpoint (`CREATOROS_COMFY_URL` or
//! `http://127.0.0.1:8188`), queries `/system_stats` & `/object_info`, applies automatic
//! **Pearl P4** VRAM tier downgrades + **Pearl P7** Persona LoRA stacking, saves the
//! **Pearl P8** workflow sidecar, and submits jobs to `POST /prompt`.

use crate::net;
use crate::persona::{inject_lora_stack, LoraArch, Persona};
use crate::vram::{downgrade_graph_for_backend, profile_from_bytes_for_backend, resolve_profile, GpuBackend, SwapRecord};
use crate::workflows::save_workflow_sidecar;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComfyMachineStatus {
    pub url: String,
    pub reachable: bool,
    pub comfy_version: Option<String>,
    pub device_name: Option<String>,
    pub gpu_backend: GpuBackend,
    pub vram_total_bytes: u64,
    pub vram_free_bytes: u64,
    pub vram_profile_gb: u32,
    pub profile_source: String,
    pub queue_running: usize,
    pub queue_pending: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PreparedSubmission {
    pub graph: Value,
    pub vram_profile_gb: u32,
    pub vram_swaps: Vec<SwapRecord>,
    pub persona_loras_injected: usize,
}

pub fn default_comfy_url() -> String {
    std::env::var("CREATOROS_COMFY_URL")
        .or_else(|_| std::env::var("NALA_COMFYUI_URL"))
        .unwrap_or_else(|_| "http://127.0.0.1:8188".into())
}

/// Probes live ComfyUI `/system_stats` and `/queue` with a fast 3-second timeout.
pub fn probe_machine(comfy_url: &str) -> ComfyMachineStatus {
    let mut status = ComfyMachineStatus {
        url: comfy_url.to_string(),
        reachable: false,
        comfy_version: None,
        device_name: None,
        gpu_backend: GpuBackend::detect(None),
        vram_total_bytes: 0,
        vram_free_bytes: 0,
        vram_profile_gb: 24,
        profile_source: "default".into(),
        queue_running: 0,
        queue_pending: 0,
    };

    if let Ok((200, stats)) = net::http_json(comfy_url, "GET", "/system_stats", None, 3) {
        status.reachable = true;
        status.comfy_version = stats["system"]["comfyui_version"].as_str().map(|s| s.to_string());
        if let Some(dev) = stats["devices"].as_array().and_then(|a| a.first()) {
            status.device_name = dev["name"].as_str().map(|s| s.to_string());
            status.gpu_backend = GpuBackend::detect(status.device_name.as_deref());
            status.vram_total_bytes = dev["vram_total"].as_u64().unwrap_or(0);
            status.vram_free_bytes = dev["vram_free"].as_u64().unwrap_or(0);
        }
    }

    let (prof, src) = if std::env::var("CREATOROS_VRAM").is_ok() {
        resolve_profile(None, status.vram_total_bytes)
    } else {
        (profile_from_bytes_for_backend(status.vram_total_bytes, status.gpu_backend), "gpu")
    };
    status.vram_profile_gb = prof;
    status.profile_source = src.to_string();

    if status.reachable {
        if let Ok((200, q)) = net::http_json(comfy_url, "GET", "/queue", None, 3) {
            status.queue_running = q["queue_running"].as_array().map(|a| a.len()).unwrap_or(0);
            status.queue_pending = q["queue_pending"].as_array().map(|a| a.len()).unwrap_or(0);
        }
    }
    status
}

/// Queries installed loader files from ComfyUI `/object_info/{loader}` for accurate VRAM swaps.
pub fn fetch_installed_loaders(comfy_url: &str) -> HashMap<String, HashSet<String>> {
    let mut map = HashMap::new();
    let pairs = [
        ("UNETLoader", "unet_name"),
        ("UnetLoaderGGUF", "unet_name"),
        ("CLIPLoader", "clip_name"),
        ("CLIPLoaderGGUF", "clip_name"),
    ];
    for (cls, field) in pairs {
        let mut set = HashSet::new();
        if let Ok((200, info)) = net::http_json(comfy_url, "GET", &format!("/object_info/{}", cls), None, 4) {
            let req = &info[cls]["input"]["required"][field];
            if let Some(arr) = req.get(0).and_then(|v| v.as_array()) {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        set.insert(s.to_string());
                    }
                }
            } else if let Some(opts) = req.get(1).and_then(|o| o.get("options")).and_then(|v| v.as_array()) {
                for item in opts {
                    if let Some(s) = item.as_str() {
                        set.insert(s.to_string());
                    }
                }
            }
        }
        map.insert(cls.to_string(), set);
    }
    map
}

/// Prepares any ComfyUI API graph by running:
/// 1. **Pearl P4** VRAM tier downgrade (`24 / 16 / 12 / 8 GB`) + Metal/ROCm `int8_convrot` auto-swap
/// 2. **Pearl P7** Automatic Persona LoRA Stacking
pub fn prepare_graph(
    graph: &Value,
    vram_profile_gb: u32,
    installed_loaders: Option<&HashMap<String, HashSet<String>>>,
    persona: Option<&Persona>,
    arch: LoraArch,
) -> PreparedSubmission {
    prepare_graph_for_backend(graph, vram_profile_gb, GpuBackend::Cuda, installed_loaders, persona, arch)
}

pub fn prepare_graph_for_backend(
    graph: &Value,
    vram_profile_gb: u32,
    backend: GpuBackend,
    installed_loaders: Option<&HashMap<String, HashSet<String>>>,
    persona: Option<&Persona>,
    arch: LoraArch,
) -> PreparedSubmission {
    let dg = downgrade_graph_for_backend(graph, vram_profile_gb, backend, installed_loaders);
    let (final_graph, loras_count) = if let Some(p) = persona {
        inject_lora_stack(&dg.graph, p.loras_for_arch(arch))
    } else {
        (dg.graph, 0)
    };
    PreparedSubmission {
        graph: final_graph,
        vram_profile_gb: dg.profile_gb,
        vram_swaps: dg.swaps,
        persona_loras_injected: loras_count,
    }
}

/// Submits a prepared ComfyUI API graph to `POST /prompt` and optionally saves a sidecar JSON.
pub fn submit_prompt(
    comfy_url: &str,
    client_id: &str,
    graph: &Value,
    sidecar_dir: Option<&Path>,
    job_id: Option<&str>,
) -> Result<Value, String> {
    if let (Some(dir), Some(jid)) = (sidecar_dir, job_id) {
        let _ = save_workflow_sidecar(dir, jid, graph);
    }
    let payload = json!({
        "prompt": graph,
        "client_id": client_id
    });
    let (code, body) = net::http_json(comfy_url, "POST", "/prompt", Some(&payload), 30)?;
    if code >= 400 {
        return Err(format!("ComfyUI rejected prompt (HTTP {}): {}", code, body));
    }
    Ok(body)
}

/// Fetches execution history for `prompt_id` from `GET /history/{prompt_id}`.
pub fn fetch_history(comfy_url: &str, prompt_id: &str) -> Result<Value, String> {
    let path = format!("/history/{}", net::pct_encode(prompt_id));
    let (code, body) = net::http_json(comfy_url, "GET", &path, None, 10)?;
    if code != 200 {
        return Err(format!("ComfyUI history error (HTTP {})", code));
    }
    Ok(body)
}
