//! **Native Rust Live Render Queue, Multipart ComfyUI Upload, Media Gallery Harvesting
//! & Automatic `P2` Clip-QA + 1× Auto-Retake Engine.**
//!
//! Zero Python, zero Node.js, zero external HTTP crates — uses pure stdlib `TcpStream`
//! multipart/form-data upload and background `std::thread` polling against ComfyUI.

use crate::clip_qa::{self, ClipQaReport};
use crate::comfy;
use crate::nala_bridge::SwitchYardVramLease;
use crate::net;
use crate::persona::{LoraArch, PersonaVault};
use crate::security;
use crate::workflows;
use crate::ws::{self, ComfyWsEvent};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaItem {
    pub filename: String,
    pub kind: String,
    pub size_bytes: u64,
    pub url: String,
    pub local_path: String,
    pub has_workflow_sidecar: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderJob {
    pub id: String,
    pub label: String,
    pub status: String,
    pub comfy_url: String,
    pub prompt_id: Option<String>,
    pub vram_profile_gb: u32,
    pub vram_swaps_count: usize,
    pub persona_loras_injected: usize,
    pub take: u8,
    pub retake_of: Option<String>,
    pub progress_step: u64,
    pub progress_max: u64,
    pub current_node: Option<String>,
    pub ws_live: bool,
    pub switchyard_lease_active: bool,
    pub outputs: Vec<String>,
    pub qa_report: Option<ClipQaReport>,
    pub error: Option<String>,
    pub created_ms: u64,
}

#[derive(Clone)]
pub struct JobManager {
    jobs: Arc<Mutex<Vec<RenderJob>>>,
    data_dir: PathBuf,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl JobManager {
    pub fn new(data_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(data_dir.join("media"));
        let _ = fs::create_dir_all(data_dir.join("uploads"));
        let _ = fs::create_dir_all(data_dir.join("sidecars"));
        Self {
            jobs: Arc::new(Mutex::new(Vec::new())),
            data_dir,
        }
    }

    pub fn media_dir(&self) -> PathBuf {
        self.data_dir.join("media")
    }

    pub fn uploads_dir(&self) -> PathBuf {
        self.data_dir.join("uploads")
    }

    pub fn sidecars_dir(&self) -> PathBuf {
        self.data_dir.join("sidecars")
    }

    pub fn list_jobs(&self) -> Vec<RenderJob> {
        self.jobs.lock().map(|g| g.clone()).unwrap_or_default()
    }

    /// Lists all rendered and uploaded media assets safely inside `data_dir/media` and `uploads`.
    pub fn list_media(&self) -> Vec<MediaItem> {
        let mut items = Vec::new();
        for (dir, prefix) in [(self.media_dir(), "/api/media/"), (self.uploads_dir(), "/api/uploads/")] {
            let Ok(rd) = fs::read_dir(&dir) else { continue };
            for entry in rd.flatten() {
                let p = entry.path();
                if !p.is_file() {
                    continue;
                }
                let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                if fname.starts_with('.') {
                    continue;
                }
                let low = fname.to_ascii_lowercase();
                let kind = if low.ends_with(".mp4") || low.ends_with(".webm") || low.ends_with(".mov") {
                    "video"
                } else if low.ends_with(".wav") || low.ends_with(".mp3") || low.ends_with(".flac") {
                    "audio"
                } else if low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".webp") {
                    "image"
                } else {
                    continue;
                };
                let size_bytes = fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                let sidecar = self.sidecars_dir().join(format!("{}.workflow.json", fname));
                items.push(MediaItem {
                    url: format!("{}{}", prefix, net::pct_encode(&fname)),
                    filename: fname,
                    kind: kind.into(),
                    size_bytes,
                    local_path: p.display().to_string(),
                    has_workflow_sidecar: sidecar.exists(),
                });
            }
        }
        items.sort_by(|a, b| b.filename.cmp(&a.filename));
        items
    }

    /// Saves an uploaded file locally (`uploads/`) and optionally pushes it to ComfyUI `POST /upload/image`.
    pub fn save_and_upload(
        &self,
        raw_filename: &str,
        bytes: &[u8],
        comfy_url: Option<&str>,
    ) -> Result<Value, String> {
        let safe_name = security::sanitize_filename(raw_filename)?;
        let stamped = format!("nala_{}_{}", now_ms(), safe_name);
        let dest = self.uploads_dir().join(&stamped);
        fs::write(&dest, bytes).map_err(|e| e.to_string())?;

        let mut comfy_uploaded = false;
        let mut comfy_name = stamped.clone();
        if let Some(url) = comfy_url {
            if let Ok(resp) = upload_image_to_comfy(url, &stamped, bytes) {
                comfy_uploaded = true;
                if let Some(n) = resp["name"].as_str() {
                    comfy_name = n.to_string();
                }
            }
        }

        Ok(json!({
            "ok": true,
            "filename": stamped,
            "comfy_name": comfy_name,
            "comfy_uploaded": comfy_uploaded,
            "size_bytes": bytes.len(),
            "url": format!("/api/uploads/{}", net::pct_encode(&stamped)),
            "local_path": dest.display().to_string()
        }))
    }

    /// Prepares a ComfyUI graph (P4 VRAM swap + P7 Persona LoRA + P8 sidecar) and submits asynchronously.
    pub fn submit_graph(
        &self,
        label: &str,
        raw_graph: Value,
        comfy_url: String,
        vram_profile_gb: u32,
        arch: LoraArch,
        take: u8,
        retake_of: Option<String>,
    ) -> RenderJob {
        let vault = PersonaVault::load(&self.data_dir.join("personas.json"));
        let installed = comfy::fetch_installed_loaders(&comfy_url);
        let has_any = installed.values().any(|s| !s.is_empty());
        let prepared = comfy::prepare_graph(
            &raw_graph,
            vram_profile_gb,
            if has_any { Some(&installed) } else { None },
            vault.active_persona(),
            arch,
        );

        let id = format!("job_{}_{}", now_ms(), take);
        let _ = workflows::save_workflow_sidecar(&self.sidecars_dir(), &id, &prepared.graph);

        let job = RenderJob {
            id: id.clone(),
            label: security::sanitize_text(label, 120),
            status: "queued".into(),
            comfy_url: comfy_url.clone(),
            prompt_id: None,
            vram_profile_gb: prepared.vram_profile_gb,
            vram_swaps_count: prepared.vram_swaps.len(),
            persona_loras_injected: prepared.persona_loras_injected,
            take,
            retake_of,
            progress_step: 0,
            progress_max: 0,
            current_node: None,
            ws_live: false,
            switchyard_lease_active: false,
            outputs: Vec::new(),
            qa_report: None,
            error: None,
            created_ms: now_ms(),
        };

        if let Ok(mut list) = self.jobs.lock() {
            list.insert(0, job.clone());
            if list.len() > 100 {
                list.truncate(100);
            }
        }

        let mgr = self.clone();
        let graph_for_worker = prepared.graph;
        let orig_graph = raw_graph;
        let label_owned = job.label.clone();
        thread::spawn(move || {
            mgr.run_job_worker(
                id,
                label_owned,
                comfy_url,
                graph_for_worker,
                orig_graph,
                vram_profile_gb,
                arch,
                take,
            );
        });

        job
    }

    fn update_job<F: FnOnce(&mut RenderJob)>(&self, id: &str, f: F) {
        if let Ok(mut list) = self.jobs.lock() {
            if let Some(j) = list.iter_mut().find(|x| x.id == id) {
                f(j);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_job_worker(
        &self,
        id: String,
        label: String,
        comfy_url: String,
        graph: Value,
        orig_graph: Value,
        vram_profile_gb: u32,
        arch: LoraArch,
        take: u8,
    ) {
        let _vram_lease = SwitchYardVramLease::try_acquire();
        let lease_active = _vram_lease.is_active();
        self.update_job(&id, |j| {
            j.status = "submitting".into();
            j.switchyard_lease_active = lease_active;
        });
        let client_id = "nala-creatoros-studio-rs";
        let prompt_id = match comfy::submit_prompt(&comfy_url, client_id, &graph, None, None) {
            Ok(resp) => match resp["prompt_id"].as_str() {
                Some(pid) => pid.to_string(),
                None => {
                    self.update_job(&id, |j| {
                        j.status = "failed".into();
                        j.error = Some(format!("No prompt_id returned: {}", resp));
                    });
                    return;
                }
            },
            Err(e) => {
                self.update_job(&id, |j| {
                    j.status = "failed".into();
                    j.error = Some(e);
                });
                return;
            }
        };

        self.update_job(&id, |j| {
            j.status = "running".into();
            j.prompt_id = Some(prompt_id.clone());
        });

        // DREAM-COS-01: Stream live RFC-6455 WebSocket progress from ComfyUI (falls back cleanly to HTTP polling).
        let ws_mgr = self.clone();
        let ws_job_id = id.clone();
        let ws_res = ws::watch_comfy_prompt_ws(&comfy_url, client_id, &prompt_id, 900, |ev| match ev {
            ComfyWsEvent::Progress { value, max, node, .. } => {
                ws_mgr.update_job(&ws_job_id, |j| {
                    j.ws_live = true;
                    j.progress_step = value;
                    j.progress_max = max;
                    if node.is_some() {
                        j.current_node = node;
                    }
                });
            }
            ComfyWsEvent::Executing { node, .. } => {
                ws_mgr.update_job(&ws_job_id, |j| {
                    j.ws_live = true;
                    j.current_node = node;
                });
            }
            ComfyWsEvent::ExecutionError { message, .. } => {
                ws_mgr.update_job(&ws_job_id, |j| {
                    j.ws_live = true;
                    j.error = Some(message);
                });
            }
            _ => {}
        });

        // Harvest from /history/{prompt_id} (immediate if WS saw completion, else graceful 2s HTTP fallback)
        let max_polls = if matches!(ws_res, Ok(true)) { 10 } else { 450 };
        let mut harvested = Vec::new();
        for poll_idx in 0..max_polls {
            if poll_idx > 0 || !matches!(ws_res, Ok(true)) {
                thread::sleep(Duration::from_secs(if matches!(ws_res, Ok(true)) { 1 } else { 2 }));
            }
            let Ok(hist) = comfy::fetch_history(&comfy_url, &prompt_id) else { continue };
            let Some(entry) = hist.get(&prompt_id) else { continue };
            let Some(outputs) = entry.get("outputs").and_then(|v| v.as_object()) else { continue };

            for node_out in outputs.values() {
                for key in ["images", "videos", "gifs", "audio"] {
                    let Some(arr) = node_out.get(key).and_then(|v| v.as_array()) else { continue };
                    for item in arr {
                        let Some(fname) = item["filename"].as_str() else { continue };
                        let sub = item["subfolder"].as_str().unwrap_or("");
                        let ty = item["type"].as_str().unwrap_or("output");
                        let view_path = format!(
                            "/view?filename={}&subfolder={}&type={}",
                            net::pct_encode(fname),
                            net::pct_encode(sub),
                            net::pct_encode(ty)
                        );
                        if let Ok((200, bytes)) = net::http_raw(&comfy_url, "GET", &view_path, &[], &[], 30) {
                            if let Ok(safe) = security::sanitize_filename(fname) {
                                let local_name = format!("{}_{}", id, safe);
                                let dest = self.media_dir().join(&local_name);
                                if fs::write(&dest, &bytes).is_ok() {
                                    let _ = workflows::save_workflow_sidecar(&self.sidecars_dir(), &local_name, &graph);
                                    harvested.push(local_name);
                                }
                            }
                        }
                    }
                }
            }
            break;
        }

        if harvested.is_empty() {
            self.update_job(&id, |j| {
                j.status = "timeout".into();
                j.error = Some("No outputs harvested from ComfyUI within timeout".into());
            });
            return;
        }

        // P2 Zero-Python Auto-Clip-QA on first rendered video + optional 1x Auto-Retake
        let mut qa_rep: Option<ClipQaReport> = None;
        if let Some(vid_name) = harvested
            .iter()
            .find(|f| f.ends_with(".mp4") || f.ends_with(".webm"))
        {
            if let Ok(rep) = clip_qa::inspect_clip(&self.media_dir().join(vid_name), take, false) {
                let trigger_retake = rep.should_retake;
                qa_rep = Some(rep);
                if trigger_retake && take == 1 {
                    let mut bumped = orig_graph;
                    bump_seeds(&mut bumped, now_ms() % 999_999_937);
                    let _ = self.submit_graph(
                        &format!("{} (Auto-Retake #2)", label),
                        bumped,
                        comfy_url,
                        vram_profile_gb,
                        arch,
                        2,
                        Some(id.clone()),
                    );
                }
            }
        }

        self.update_job(&id, |j| {
            j.status = "done".into();
            j.outputs = harvested;
            j.qa_report = qa_rep;
        });
    }
}

fn bump_seeds(val: &mut Value, new_seed: u64) {
    match val {
        Value::Object(map) => {
            for (k, v) in map.iter_mut() {
                if (k == "seed" || k == "noise_seed") && v.is_number() {
                    *v = json!(new_seed);
                } else {
                    bump_seeds(v, new_seed);
                }
            }
        }
        Value::Array(arr) => {
            for v in arr.iter_mut() {
                bump_seeds(v, new_seed);
            }
        }
        _ => {}
    }
}

/// Pure-Rust `multipart/form-data` image/video upload directly to ComfyUI `POST /upload/image`.
pub fn upload_image_to_comfy(comfy_url: &str, filename: &str, bytes: &[u8]) -> Result<Value, String> {
    let safe = security::sanitize_filename(filename)?;
    let boundary = "----NALACreatorOSRustBoundary9941";
    let mut body = Vec::with_capacity(bytes.len() + 512);
    body.extend_from_slice(
        format!(
            "--{b}\r\nContent-Disposition: form-data; name=\"image\"; filename=\"{f}\"\r\nContent-Type: application/octet-stream\r\n\r\n",
            b = boundary,
            f = safe
        )
        .as_bytes(),
    );
    body.extend_from_slice(bytes);
    body.extend_from_slice(
        format!(
            "\r\n--{b}\r\nContent-Disposition: form-data; name=\"overwrite\"\r\n\r\ntrue\r\n--{b}--\r\n",
            b = boundary
        )
        .as_bytes(),
    );
    let headers = vec![(
        "Content-Type".to_string(),
        format!("multipart/form-data; boundary={}", boundary),
    )];
    let (code, resp_bytes) = net::http_raw(comfy_url, "POST", "/upload/image", &headers, &body, 30)?;
    if code >= 400 {
        return Err(format!("ComfyUI upload failed (HTTP {})", code));
    }
    serde_json::from_slice(&resp_bytes).map_err(|e| e.to_string())
}

/// MIME type resolver for safe local media serving.
pub fn mime_for_file(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "wav" => "audio/wav",
        "mp3" => "audio/mpeg",
        "json" => "application/json; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bumps_seeds_recursively_for_auto_retake() {
        let mut g = json!({
            "ks": { "inputs": { "seed": 42, "steps": 4 } },
            "rn": { "inputs": { "noise_seed": 42 } }
        });
        bump_seeds(&mut g, 7777);
        assert_eq!(g["ks"]["inputs"]["seed"], 7777);
        assert_eq!(g["rn"]["inputs"]["noise_seed"], 7777);
    }
}
