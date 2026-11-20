//! **Pearl P8 — "Nothing is a Black Box": ComfyUI Editor→API Converter, Workflow &
//! `.pilotage.json` Store, and `SeedVR2` HD Restoration Pipeline.**
//!
//! Clean-Room Native Rust port of `server/comfyVersApi.js`, `server/workflowsComfy.js`,
//! and `server/restauration.js`.

use crate::security;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const NODE_MODE_MUTED: i64 = 2;
const NODE_MODE_BYPASSED: i64 = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversionResult {
    pub api_graph: Value,
    pub ignored_classes: Vec<String>,
    pub missing_inputs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkflowSummary {
    pub id: String,
    pub filename: String,
    pub format: String,
    pub node_count: usize,
    pub slots: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RestorePlan {
    pub media: String,
    pub source: String,
    pub clean: bool,
    pub colorize: bool,
    pub hd_upscale: bool,
    pub stabilize: bool,
    pub instruction: String,
    pub stages: Vec<String>,
    pub seedvr_graph: Value,
}

fn is_widget_spec(spec: &Value) -> bool {
    let (ty, opts) = if let Some(arr) = spec.as_array() {
        (arr.first().unwrap_or(&Value::Null), arr.get(1).and_then(|v| v.as_object()))
    } else {
        (spec, None)
    };
    if ty.is_array() {
        return true;
    }
    if let Some(o) = opts {
        if o.get("socketless").and_then(|v| v.as_bool()) == Some(true) {
            return true;
        }
        if o.get("forceInput").and_then(|v| v.as_bool()) == Some(true) {
            return false;
        }
    }
    matches!(
        ty.as_str(),
        Some("INT" | "FLOAT" | "STRING" | "BOOLEAN" | "COMBO" | "COMFY_DYNAMICCOMBO_V3" | "COLOR" | "BOUNDING_BOXES")
    )
}

fn has_seed_control(spec: &Value, name: &str) -> bool {
    let (ty, opts) = if let Some(arr) = spec.as_array() {
        (arr.first().and_then(|v| v.as_str()).unwrap_or(""), arr.get(1).and_then(|v| v.as_object()))
    } else {
        (spec.as_str().unwrap_or(""), None)
    };
    if opts.and_then(|o| o.get("control_after_generate")).and_then(|v| v.as_bool()) == Some(true) {
        return true;
    }
    ty == "INT" && (name == "seed" || name == "noise_seed" || name.ends_with(".seed") || name.ends_with(".noise_seed"))
}

fn map_widgets_positional(
    spec_obj: &Map<String, Value>,
    values: &[Value],
    out_inputs: &mut Map<String, Value>,
    prefix: &str,
    cursor: &mut usize,
) {
    for group in ["required", "optional"] {
        let Some(fields) = spec_obj.get(group).and_then(|v| v.as_object()) else { continue };
        for (raw_name, field_spec) in fields {
            if !is_widget_spec(field_spec) {
                continue;
            }
            if *cursor >= values.len() {
                return;
            }
            let full_name = format!("{}{}", prefix, raw_name);
            let val = values[*cursor].clone();
            *cursor += 1;
            out_inputs.insert(full_name.clone(), val.clone());

            if has_seed_control(field_spec, &full_name) {
                *cursor += 1; // skip ComfyUI control_after_generate widget ("randomize", "fixed", ...)
            }

            if let Some(arr) = field_spec.as_array() {
                if arr.first().and_then(|v| v.as_str()) == Some("COMFY_DYNAMICCOMBO_V3") {
                    if let Some(options) = arr.get(1).and_then(|v| v.get("options")).and_then(|v| v.as_array()) {
                        let key_str = val.as_str().unwrap_or("");
                        if let Some(opt) = options.iter().find(|o| o.get("key").and_then(|k| k.as_str()) == Some(key_str)) {
                            if let Some(sub_inputs) = opt.get("inputs").and_then(|v| v.as_object()) {
                                map_widgets_positional(sub_inputs, values, out_inputs, &format!("{}.", full_name), cursor);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[derive(Clone)]
struct LinkRec {
    origin_id: i64,
    origin_slot: i64,
    link_type: String,
}

fn parse_links(raw: &[Value]) -> HashMap<i64, LinkRec> {
    let mut map = HashMap::new();
    for l in raw {
        if let Some(arr) = l.as_array() {
            if arr.len() >= 6 {
                if let (Some(id), Some(oid), Some(oslot)) = (arr[0].as_i64(), arr[1].as_i64(), arr[2].as_i64()) {
                    map.insert(
                        id,
                        LinkRec {
                            origin_id: oid,
                            origin_slot: oslot,
                            link_type: arr[5].as_str().unwrap_or("*").to_string(),
                        },
                    );
                }
            }
        } else if let Some(obj) = l.as_object() {
            if let (Some(id), Some(oid), Some(oslot)) = (
                obj.get("id").and_then(|v| v.as_i64()),
                obj.get("origin_id").and_then(|v| v.as_i64()),
                obj.get("origin_slot").and_then(|v| v.as_i64()),
            ) {
                map.insert(
                    id,
                    LinkRec {
                        origin_id: oid,
                        origin_slot: oslot,
                        link_type: obj.get("type").and_then(|v| v.as_str()).unwrap_or("*").to_string(),
                    },
                );
            }
        }
    }
    map
}

fn resolve_origin(
    nodes: &HashMap<i64, &Value>,
    links: &HashMap<i64, LinkRec>,
    origin_id: i64,
    origin_slot: i64,
    expected_type: &str,
    depth: u8,
) -> Option<Value> {
    if depth > 24 {
        return None;
    }
    let node = nodes.get(&origin_id)?;
    let mode = node.get("mode").and_then(|v| v.as_i64()).unwrap_or(0);
    if mode == NODE_MODE_MUTED {
        return None;
    }
    let ty = node.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if ty == "Reroute" {
        let lid = node.get("inputs")?.as_array()?.first()?.get("link")?.as_i64()?;
        let rec = links.get(&lid)?;
        return resolve_origin(nodes, links, rec.origin_id, rec.origin_slot, &rec.link_type, depth + 1);
    }
    if matches!(ty, "ImageCompare" | "PreviewAny" | "Preview3D" | "Preview3DAdvanced") {
        let inputs = node.get("inputs")?.as_array()?;
        let lid = inputs.iter().find_map(|i| i.get("link").and_then(|v| v.as_i64()))?;
        let rec = links.get(&lid)?;
        return resolve_origin(nodes, links, rec.origin_id, rec.origin_slot, &rec.link_type, depth + 1);
    }
    if ty == "PrimitiveNode" {
        return node.get("widgets_values")?.as_array()?.first().cloned();
    }
    if mode == NODE_MODE_BYPASSED {
        let inputs = node.get("inputs")?.as_array()?;
        let matched = inputs.iter().find(|i| {
            i.get("link").and_then(|v| v.as_i64()).is_some()
                && (expected_type == "*" || i.get("type").and_then(|v| v.as_str()) == Some(expected_type))
        })?;
        let lid = matched.get("link")?.as_i64()?;
        let rec = links.get(&lid)?;
        return resolve_origin(nodes, links, rec.origin_id, rec.origin_slot, &rec.link_type, depth + 1);
    }
    Some(json!([origin_id.to_string(), origin_slot]))
}

/// Converts a ComfyUI Editor-format workflow (`{ nodes, links }`) into ComfyUI API format (`POST /prompt`)
/// using ComfyUI's `/object_info` metadata, also reporting ignored node classes and missing required inputs.
pub fn editor_workflow_to_api(editor_json: &Value, object_info: &Value) -> ConversionResult {
    let mut api_map = Map::new();
    let mut ignored = HashSet::new();

    let Some(nodes_arr) = editor_json.get("nodes").and_then(|v| v.as_array()) else {
        // Already in API format? Validate and pass through.
        let missing = find_missing_inputs(editor_json, object_info);
        return ConversionResult {
            api_graph: editor_json.clone(),
            ignored_classes: Vec::new(),
            missing_inputs: missing,
        };
    };

    let links_arr = editor_json.get("links").and_then(|v| v.as_array()).map(|v| v.as_slice()).unwrap_or(&[]);
    let links = parse_links(links_arr);
    let mut nodes_by_id: HashMap<i64, &Value> = HashMap::new();
    for n in nodes_arr {
        if let Some(id) = n.get("id").and_then(|v| v.as_i64()) {
            nodes_by_id.insert(id, n);
        }
    }

    for n in nodes_arr {
        let mode = n.get("mode").and_then(|v| v.as_i64()).unwrap_or(0);
        if mode == NODE_MODE_MUTED || mode == NODE_MODE_BYPASSED {
            continue;
        }
        let ty = n.get("type").and_then(|v| v.as_str()).unwrap_or("");
        if matches!(
            ty,
            "Note" | "MarkdownNote" | "Reroute" | "PrimitiveNode" | "ImageCompare" | "PreviewAny" | "Preview3D" | "Preview3DAdvanced"
        ) {
            continue;
        }
        let Some(node_id) = n.get("id").and_then(|v| v.as_i64()) else { continue };
        let Some(class_def) = object_info.get(ty) else {
            ignored.insert(ty.to_string());
            continue;
        };

        let mut inputs = Map::new();
        if let Some(input_spec) = class_def.get("input").and_then(|v| v.as_object()) {
            match n.get("widgets_values") {
                Some(Value::Array(arr)) => {
                    let mut cursor = 0;
                    map_widgets_positional(input_spec, arr, &mut inputs, "", &mut cursor);
                }
                Some(Value::Object(obj)) => {
                    for (k, v) in obj {
                        inputs.insert(k.clone(), v.clone());
                    }
                }
                _ => {}
            }
        }

        if let Some(in_sockets) = n.get("inputs").and_then(|v| v.as_array()) {
            for sock in in_sockets {
                let Some(lid) = sock.get("link").and_then(|v| v.as_i64()) else { continue };
                let Some(name) = sock.get("name").and_then(|v| v.as_str()) else { continue };
                if let Some(rec) = links.get(&lid) {
                    if let Some(resolved) = resolve_origin(&nodes_by_id, &links, rec.origin_id, rec.origin_slot, &rec.link_type, 0) {
                        inputs.insert(name.to_string(), resolved);
                    }
                }
            }
        }

        // Fill default values for required widgets added in newer ComfyUI versions.
        if let Some(req) = class_def.get("input").and_then(|i| i.get("required")).and_then(|r| r.as_object()) {
            for (k, spec) in req {
                if inputs.contains_key(k) || !is_widget_spec(spec) {
                    continue;
                }
                if let Some(arr) = spec.as_array() {
                    if let Some(def) = arr.get(1).and_then(|o| o.get("default")) {
                        inputs.insert(k.clone(), def.clone());
                    } else if let Some(first_opt) = arr.first().and_then(|t| t.as_array()).and_then(|a| a.first()) {
                        inputs.insert(k.clone(), first_opt.clone());
                    }
                }
            }
        }

        let title = n.get("title").and_then(|v| v.as_str()).unwrap_or(ty);
        api_map.insert(
            node_id.to_string(),
            json!({
                "class_type": ty,
                "inputs": inputs,
                "_meta": { "title": title }
            }),
        );
    }

    // Prune links targeting nodes that were not emitted.
    let valid_ids: HashSet<String> = api_map.keys().cloned().collect();
    for node in api_map.values_mut() {
        if let Some(inputs) = node.get_mut("inputs").and_then(|v| v.as_object_mut()) {
            inputs.retain(|_, v| {
                if let Some(arr) = v.as_array() {
                    if arr.len() == 2 {
                        if let Some(target) = arr[0].as_str() {
                            return valid_ids.contains(target);
                        }
                    }
                }
                true
            });
        }
    }

    let api_graph = Value::Object(api_map);
    let missing_inputs = find_missing_inputs(&api_graph, object_info);
    let mut ignored_classes: Vec<String> = ignored.into_iter().collect();
    ignored_classes.sort();
    ConversionResult {
        api_graph,
        ignored_classes,
        missing_inputs,
    }
}

/// Validates a ComfyUI API graph against `/object_info` and returns missing required inputs.
pub fn find_missing_inputs(api_graph: &Value, object_info: &Value) -> Vec<String> {
    let mut missing = Vec::new();
    let Some(map) = api_graph.as_object() else {
        return missing;
    };
    for (id, node) in map {
        let Some(ct) = node.get("class_type").and_then(|v| v.as_str()) else { continue };
        let Some(req) = object_info
            .get(ct)
            .and_then(|c| c.get("input"))
            .and_then(|i| i.get("required"))
            .and_then(|r| r.as_object())
        else {
            continue;
        };
        let inputs = node.get("inputs").and_then(|v| v.as_object());
        for (name, spec) in req {
            let first_ty = spec.as_array().and_then(|a| a.first()).and_then(|v| v.as_str()).unwrap_or("");
            if first_ty == "COMFY_AUTOGROW_V3" {
                continue;
            }
            if !inputs.map(|m| m.contains_key(name)).unwrap_or(false) {
                missing.push(format!("{}#{}.{}", ct, id, name));
            }
        }
    }
    missing.sort();
    missing
}

/// Scans a workflow JSON for `{{slot}}` template placeholders.
pub fn extract_template_slots(graph: &Value) -> Vec<String> {
    let text = graph.to_string();
    let mut slots = Vec::new();
    let mut rest = text.as_str();
    while let Some(start) = rest.find("{{") {
        rest = &rest[start + 2..];
        if let Some(end) = rest.find("}}") {
            let name = rest[..end].trim();
            if !name.is_empty() && name.len() <= 48 && !slots.iter().any(|s| s == name) {
                slots.push(name.to_string());
            }
            rest = &rest[end + 2..];
        } else {
            break;
        }
    }
    slots.sort();
    slots
}

/// Substitutes `{{key}}` template slots recursively across a ComfyUI API workflow JSON.
pub fn fill_workflow_slots(graph: &Value, values: &HashMap<String, Value>) -> Value {
    match graph {
        Value::String(s) => {
            if let Some(inner) = s.strip_prefix("{{").and_then(|r| r.strip_suffix("}}")) {
                if let Some(v) = values.get(inner.trim()) {
                    return v.clone();
                }
            }
            let mut out = s.clone();
            for (k, v) in values {
                let placeholder = format!("{{{{{}}}}}", k);
                if out.contains(&placeholder) {
                    let rep = match v {
                        Value::String(st) => st.clone(),
                        other => other.to_string(),
                    };
                    out = out.replace(&placeholder, &rep);
                }
            }
            Value::String(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(|v| fill_workflow_slots(v, values)).collect()),
        Value::Object(map) => {
            let mut m = Map::new();
            for (k, v) in map {
                m.insert(k.clone(), fill_workflow_slots(v, values));
            }
            Value::Object(m)
        }
        other => other.clone(),
    }
}

/// Lists all bundled ComfyUI workflows in `workflows_dir` (`.json` and `.pilotage.json`).
pub fn list_workflows(workflows_dir: &Path) -> Vec<WorkflowSummary> {
    let mut list = Vec::new();
    let Ok(rd) = fs::read_dir(workflows_dir) else {
        return list;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
        let id = fname.trim_end_matches(".json").to_string();
        let Ok(raw) = fs::read_to_string(&p) else { continue };
        let Ok(val) = serde_json::from_str::<Value>(&raw) else { continue };
        let (format, node_count) = if let Some(nodes) = val.get("nodes").and_then(|n| n.as_array()) {
            ("editor".to_string(), nodes.len())
        } else if let Some(obj) = val.as_object() {
            ("api".to_string(), obj.len())
        } else {
            ("unknown".to_string(), 0)
        };
        let slots = extract_template_slots(&val);
        list.push(WorkflowSummary {
            id,
            filename: fname,
            format,
            node_count,
            slots,
        });
    }
    list.sort_by(|a, b| a.id.cmp(&b.id));
    list
}

/// Loads a specific workflow JSON safely by ID (with `SEC-03` traversal protection).
pub fn load_workflow_json(workflows_dir: &Path, id: &str) -> Result<Value, String> {
    let fname = if id.ends_with(".json") {
        security::sanitize_filename(id)?
    } else {
        security::sanitize_filename(&format!("{}.json", id))?
    };
    let path = security::safe_join(workflows_dir, &fname)?;
    let raw = fs::read_to_string(&path).map_err(|e| format!("Workflow '{}' not found: {}", id, e))?;
    serde_json::from_str(&raw).map_err(|e| format!("Invalid workflow JSON: {}", e))
}

/// Saves the exact executed workflow sidecar ("Nothing is a Black Box") next to rendered outputs.
pub fn save_workflow_sidecar(dir: &Path, job_id: &str, graph: &Value) -> Result<PathBuf, String> {
    let safe_id = security::sanitize_slug(job_id);
    if safe_id.is_empty() {
        return Err("Invalid job ID for workflow sidecar".into());
    }
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let dest = dir.join(format!("{}.workflow.json", safe_id));
    let pretty = serde_json::to_string_pretty(graph).map_err(|e| e.to_string())?;
    fs::write(&dest, format!("{}\n", pretty)).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// **Pearl P8 (`SeedVR2` HD Restoration)**: Composes the clean-room restoration & colorization instruction.
pub fn restore_instruction(clean: bool, colorize: bool) -> String {
    let mut parts = Vec::new();
    if clean {
        parts.push("Restore this old, damaged photograph: remove scratches, dust, spots, stains, tears, creases, film grain and noise, repair faded or missing areas, fix exposure and contrast, and make it crisp and clean.");
    }
    if colorize {
        parts.push("Colorize it with natural, realistic, true-to-life colors that fit the period and the place, with natural skin tones.");
    }
    parts.push("Keep exactly the same people, faces, expressions, poses, clothing, objects, framing and composition; do not add or remove anything.");
    parts.join(" ")
}

/// Builds a complete **SeedVR2 HD Restoration Plan** + executable ComfyUI API graph (photo or video).
pub fn plan_seedvr_restore(
    media: &str,
    source: &str,
    clean: bool,
    colorize: bool,
    hd_upscale: bool,
    stabilize: bool,
    target_resolution: u32,
    seed: u64,
) -> Result<RestorePlan, String> {
    let safe_src = security::sanitize_filename(source)?;
    let is_video = media.eq_ignore_ascii_case("video");
    let instruction = restore_instruction(clean, colorize);
    let mut stages = Vec::new();
    if is_video {
        if stabilize {
            stages.push("2-pass FFmpeg vidstab + border rebuild mask".into());
        }
        if colorize {
            stages.push("Frame-1 Qwen-Image-Edit restore & colorize → Wan 2.2 VACE clip propagation".into());
        }
        stages.push(format!("SeedVR2 Temporal Video HD Upscale ({}p)", target_resolution.max(720)));
    } else {
        if clean || colorize {
            stages.push("Qwen-Image-Edit 4-Step Lightning repair/colorize".into());
        }
        if hd_upscale {
            stages.push(format!("SeedVR2 Photo HD Detail Rebuild ({}px)", target_resolution.max(1080)));
        }
    }

    let res = target_resolution.clamp(720, 2160);
    let seedvr_graph = if is_video {
        json!({
            "src":  { "class_type": "VHS_LoadVideo", "inputs": { "video": safe_src, "force_rate": 0, "custom_width": 0, "custom_height": 0, "frame_load_cap": 0, "skip_first_frames": 0, "select_every_nth": 1 } },
            "mdl":  { "class_type": "SeedVR2LoadDiTModel", "inputs": { "model": "seedvr2_ema_7b_fp8_e4m3fn_mixed_block35_fp16.safetensors", "device": "cuda:0", "offload_device": "cpu" } },
            "vae":  { "class_type": "SeedVR2LoadVAEModel", "inputs": { "model": "ema_vae_fp16.safetensors", "device": "cuda:0", "offload_device": "cpu" } },
            "up":   { "class_type": "SeedVR2VideoUpscaler", "inputs": { "image": ["src", 0], "dit": ["mdl", 0], "vae": ["vae", 0], "seed": seed, "resolution": res, "batch_size": 17, "temporal_overlap": 4 } },
            "vid":  { "class_type": "CreateVideo", "inputs": { "images": ["up", 0], "fps": 24, "bit_depth": 8 } },
            "save": { "class_type": "SaveVideo", "inputs": { "video": ["vid", 0], "filename_prefix": "nala/seedvr2_video", "format": "auto", "codec": "auto" } }
        })
    } else {
        json!({
            "src":  { "class_type": "LoadImage", "inputs": { "image": safe_src } },
            "mdl":  { "class_type": "SeedVR2LoadDiTModel", "inputs": { "model": "seedvr2_ema_7b_fp8_e4m3fn_mixed_block35_fp16.safetensors", "device": "cuda:0", "offload_device": "cpu" } },
            "vae":  { "class_type": "SeedVR2LoadVAEModel", "inputs": { "model": "ema_vae_fp16.safetensors", "device": "cuda:0", "offload_device": "cpu" } },
            "up":   { "class_type": "SeedVR2VideoUpscaler", "inputs": { "image": ["src", 0], "dit": ["mdl", 0], "vae": ["vae", 0], "seed": seed, "resolution": res, "batch_size": 1, "temporal_overlap": 0 } },
            "save": { "class_type": "SaveImage", "inputs": { "images": ["up", 0], "filename_prefix": "nala/seedvr2_photo" } }
        })
    };

    Ok(RestorePlan {
        media: if is_video { "video".into() } else { "photo".into() },
        source: safe_src,
        clean,
        colorize,
        hd_upscale,
        stabilize,
        instruction,
        stages,
        seedvr_graph,
    })
}

/// Runs 2-pass `ffmpeg vidstab` stabilization without zoom (producing stabilized clip + black-border rebuild mask).
pub fn stabilize_with_border_mask(src: &Path, out_clip: &Path, out_mask: &Path) -> Result<(), String> {
    if !src.exists() {
        return Err(format!("Source clip not found: {}", src.display()));
    }
    let trf = out_clip.with_extension("trf");
    let trf_str = trf.display().to_string();

    let run = |args: &[&str]| -> Result<(), String> {
        let st = Command::new("ffmpeg")
            .args(["-nostdin", "-loglevel", "error", "-y"])
            .args(args)
            .status()
            .map_err(|e| e.to_string())?;
        if !st.success() {
            return Err(format!("ffmpeg failed with {:?}", st.code()));
        }
        Ok(())
    };

    let src_s = src.display().to_string();
    let clip_s = out_clip.display().to_string();
    let mask_s = out_mask.display().to_string();
    let detect_vf = format!("vidstabdetect=shakiness=6:accuracy=15:result={}", trf_str);
    let transform_vf = format!("vidstabtransform=input={}:smoothing=20:optzoom=0:crop=black:interpol=bicubic", trf_str);

    run(&["-i", &src_s, "-vf", &detect_vf, "-f", "null", "-"])?;
    run(&["-i", &src_s, "-vf", &transform_vf, "-c:v", "libx264", "-crf", "14", "-pix_fmt", "yuv420p", "-c:a", "copy", &clip_s])?;

    let probe = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-count_frames", "-show_entries", "stream=width,height,r_frame_rate,nb_read_frames", "-of", "csv=p=0", &src_s])
        .output()
        .map_err(|e| e.to_string())?;
    let parts: Vec<String> = String::from_utf8_lossy(&probe.stdout)
        .trim()
        .split(',')
        .map(|s| s.to_string())
        .collect();
    if parts.len() >= 4 {
        let color_src = format!("color=white:s={}x{}:r={}", parts[0], parts[1], parts[2]);
        let _ = run(&["-f", "lavfi", "-i", &color_src, "-frames:v", &parts[3], "-vf", &transform_vf, "-c:v", "libx264", "-crf", "10", "-pix_fmt", "yuv420p", &mask_s]);
    }
    let _ = fs::remove_file(&trf);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_editor_workflow_with_reroute_and_seed_control() {
        let obj_info = json!({
            "KSampler": {
                "input": {
                    "required": {
                        "seed": ["INT", { "default": 0, "control_after_generate": true }],
                        "steps": ["INT", { "default": 20 }],
                        "model": ["MODEL"]
                    }
                }
            },
            "UNETLoader": {
                "input": {
                    "required": {
                        "unet_name": [["flux.safetensors"]]
                    }
                }
            }
        });
        let editor = json!({
            "nodes": [
                { "id": 1, "type": "UNETLoader", "mode": 0, "widgets_values": ["flux.safetensors"] },
                { "id": 2, "type": "Reroute", "mode": 0, "inputs": [{ "name": "", "type": "MODEL", "link": 10 }] },
                { "id": 3, "type": "KSampler", "mode": 0, "widgets_values": [777, "randomize", 4], "inputs": [{ "name": "model", "type": "MODEL", "link": 11 }] }
            ],
            "links": [
                [10, 1, 0, 2, 0, "MODEL"],
                [11, 2, 0, 3, 0, "MODEL"]
            ]
        });
        let res = editor_workflow_to_api(&editor, &obj_info);
        assert!(res.ignored_classes.is_empty());
        assert!(res.missing_inputs.is_empty());
        assert_eq!(res.api_graph["3"]["inputs"]["seed"], 777);
        assert_eq!(res.api_graph["3"]["inputs"]["steps"], 4);
        assert_eq!(res.api_graph["3"]["inputs"]["model"], json!(["1", 0]));
    }

    #[test]
    fn fills_slots_and_plans_seedvr2() {
        let tpl = json!({ "p": { "inputs": { "text": "{{prompt}}", "seed": "{{seed}}" } } });
        assert_eq!(extract_template_slots(&tpl), vec!["prompt", "seed"]);
        let mut vals = HashMap::new();
        vals.insert("prompt".into(), json!("golden hour"));
        vals.insert("seed".into(), json!(42));
        let filled = fill_workflow_slots(&tpl, &vals);
        assert_eq!(filled["p"]["inputs"]["text"], "golden hour");
        assert_eq!(filled["p"]["inputs"]["seed"], 42);

        let plan = plan_seedvr_restore("photo", "old_scan.png", true, true, true, false, 1440, 11).unwrap();
        assert_eq!(plan.stages.len(), 2);
        assert_eq!(plan.seedvr_graph["up"]["inputs"]["resolution"], 1440);
    }
}
