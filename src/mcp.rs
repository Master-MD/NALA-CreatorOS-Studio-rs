//! Native Rust JSON-RPC 2.0 MCP Server (both `--stdio-mcp` and `POST /api/mcp`).
//!
//! Exposes **22 structured studio tools** covering all 8 CreatorOS-Studio Pearls (`P1`–`P8`),
//! NALA-OS/CineSync Bridge, Live Job Queue & Media Gallery, and the 2-Click Dream/REA/RSI Studio.

use crate::cinema::{self, ShotCard};
use crate::clip_qa;
use crate::comfy;
use crate::director;
use crate::dream_rsi;
use crate::jobs::JobManager;
use crate::nala_bridge;
use crate::persona::{self, LoraArch, Persona, PersonaVault};
use crate::turbo;
use crate::vram;
use crate::workflows;
use crate::VERSION;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

const PROTOCOL_VERSION: &str = "2025-06-18";

pub struct McpContext {
    pub comfy_url: String,
    pub workflows_dir: PathBuf,
    pub data_dir: PathBuf,
    pub port: u16,
    pub jobs: JobManager,
}

impl McpContext {
    pub fn from_env() -> Self {
        let ep = nala_bridge::discover_endpoints();
        let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let wf = std::env::var("CREATOROS_WORKFLOWS_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let candidate = root.join("workflows");
                if candidate.exists() {
                    return candidate;
                }
                if let Some(mac_res) = std::env::current_exe()
                    .ok()
                    .and_then(|e| e.parent().map(|p| p.join("../Resources/workflows")))
                    .filter(|p| p.exists())
                {
                    return mac_res;
                }
                let linux_share = PathBuf::from("/usr/share/nala-creatoros-studio/workflows");
                if linux_share.exists() {
                    return linux_share;
                }
                let user_share = nala_bridge::user_home()
                    .join(".local")
                    .join("share")
                    .join("nala-creatoros-studio")
                    .join("workflows");
                if user_share.exists() {
                    return user_share;
                }
                candidate
            });
        let data = nala_bridge::default_data_dir();
        let port: u16 = std::env::var("NALA_CREATOROS_PORT")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(8787);
        let jobs = JobManager::new(data.clone());
        Self {
            comfy_url: ep.comfy_url,
            workflows_dir: wf,
            data_dir: data,
            port,
            jobs,
        }
    }

    pub fn active_comfy_url(&self) -> String {
        let ep = nala_bridge::discover_endpoints();
        nala_bridge::resolve_active_comfy_url(&ep)
    }

    pub fn persona_path(&self) -> PathBuf {
        self.data_dir.join("personas.json")
    }
}

pub fn tools_list() -> Value {
    json!([
        {
            "name": "machine_status",
            "description": "Probe ComfyUI connectivity, GPU VRAM, active 24/16/12/8 GB VRAM tier profile, queue length, and engine version.",
            "inputSchema": { "type": "object", "properties": { "comfy_url": { "type": "string" } } }
        },
        {
            "name": "nala_bridge_status",
            "description": "Probe NALA-OS auto-discovered backends (Cluster/Local ComfyUI, Local Ollama GPU, NALA-CineSync-Studio Bridge) and AppRegistry v1 status.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "send_to_cinesync",
            "description": "Send a local rendered media file directly into a running NALA-CineSync-Studio NLE instance.",
            "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] }
        },
        {
            "name": "list_jobs",
            "description": "List recent ComfyUI render jobs with VRAM swaps, Persona LoRA count, outputs, and P2 Auto-Clip-QA results.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "list_media",
            "description": "List rendered and uploaded local media files in the studio gallery.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "compose_shot_card",
            "description": "P1 Direct-Don't-Prompt: Compose a natural English cinema prompt (and optional 4-light sweep) from camera body, lens, focal length, aperture, framing, lighting, film stock, mood, grade, and hex palette.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scene": { "type": "string" },
                    "camera_body": { "type": "string", "default": "cine-num" },
                    "lens_optic": { "type": "string", "default": "anamorphique" },
                    "focal_length": { "type": "string", "default": "50mm" },
                    "aperture": { "type": "string", "default": "f1.4" },
                    "framing": { "type": "string", "default": "poitrine" },
                    "lighting": { "type": "string", "default": "heure-doree" },
                    "film_stock": { "type": "string", "default": "portra" },
                    "mood": { "type": "string", "default": "clip" },
                    "color_grade": { "type": "string", "default": "teal-orange" },
                    "palette": { "type": "array", "items": { "type": "string" } },
                    "four_light_sweep": { "type": "boolean", "default": false }
                },
                "required": ["scene"]
            }
        },
        {
            "name": "list_looks",
            "description": "P1: List or search all 56 curated CreatorOS studio looks (editorial, cinema, comic, 3D, retouch).",
            "inputSchema": { "type": "object", "properties": { "query": { "type": "string" }, "family": { "type": "string" } } }
        },
        {
            "name": "list_camera_presets",
            "description": "P1: List one-click camera motion & FX presets (LTX-2.5 camera LoRAs, Wan 2.2 Fun Camera, Wan 2.1 Remade FX) and 10 Relight setups.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "check_clip_qa",
            "description": "P2 Zero-Python Auto-Clip-QA: Inspect a local video clip with native Rust + FFmpeg for black frames, frozen segments, mid-shot jump cuts, heavy blur, and loop-seam SSIM.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "take": { "type": "integer", "default": 1 },
                    "check_loop_seam": { "type": "boolean", "default": false }
                },
                "required": ["path"]
            }
        },
        {
            "name": "detect_video_cuts",
            "description": "P2 Shot-Cut Detector: Detect hard editorial cuts in a video file for shot-by-shot rendering.",
            "inputSchema": { "type": "object", "properties": { "path": { "type": "string" } }, "required": ["path"] }
        },
        {
            "name": "build_turbo_graph",
            "description": "P3 Turbo Recipes: Build (and optionally submit) a 4-step Qwen-Image-Edit Lightning, 4-step Wan 2.2 Fun VACE lightx2v, or LTX-2.5 Transition Morph ComfyUI API graph.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "recipe": { "type": "string", "enum": ["qwen_edit_4step", "wan22_vace_4step", "ltx_transition"] },
                    "source_image": { "type": "string" },
                    "end_image": { "type": "string" },
                    "prompt": { "type": "string" },
                    "effect": { "type": "string", "default": "morph" },
                    "width": { "type": "integer", "default": 1280 },
                    "height": { "type": "integer", "default": 720 },
                    "seconds": { "type": "integer", "default": 5 },
                    "aspect": { "type": "string", "default": "16:9" },
                    "seed": { "type": "integer", "default": 42 },
                    "vram_profile_gb": { "type": "integer", "default": 24 },
                    "submit": { "type": "boolean", "default": false }
                },
                "required": ["recipe", "source_image"]
            }
        },
        {
            "name": "downgrade_workflow_vram",
            "description": "P4 Adaptive VRAM Swapper: Rewrite heavy FP16/FP8 loaders in a ComfyUI API graph to fit 24, 16, 12, or 8 GB VRAM.",
            "inputSchema": {
                "type": "object",
                "properties": { "graph": { "type": "object" }, "profile_gb": { "type": "integer", "enum": [24, 16, 12, 8] } },
                "required": ["graph", "profile_gb"]
            }
        },
        {
            "name": "build_coverage_shots",
            "description": "P5 Coverage 3-Pack: Generate coordinated Wide (24mm) + Medium 3/4 (50mm) + Close-Up (85mm) shot prompts from one Shot-Card.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "scene": { "type": "string" },
                    "lighting": { "type": "string", "default": "neon" },
                    "mood": { "type": "string", "default": "clip" },
                    "color_grade": { "type": "string", "default": "teal-orange" }
                },
                "required": ["scene"]
            }
        },
        {
            "name": "build_reshoot_graph",
            "description": "P5 Re-Shoot Angle: Build an LTX-2.3 CrossView-Warp v2 ComfyUI API graph to re-shoot a video clip from a new angle or 3D camera trajectory.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source_video": { "type": "string" },
                    "preset": { "type": "string", "enum": ["low-angle", "high-angle", "profile-left", "profile-right", "sweep", "crane-down", "orbit"] },
                    "azimuth": { "type": "number" },
                    "elevation": { "type": "number" },
                    "prompt": { "type": "string", "default": "" },
                    "width": { "type": "integer", "default": 1280 },
                    "height": { "type": "integer", "default": 720 },
                    "duration_s": { "type": "number", "default": 5.0 },
                    "seed": { "type": "integer", "default": 42 }
                },
                "required": ["source_video"]
            }
        },
        {
            "name": "build_ripple_graph",
            "description": "P6 Ripple Paint-a-Plate: Build a 3-stage SAM3 + Frame-1 edit + LTX25_Ripple_v11 temporal propagation graph.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source_video": { "type": "string" },
                    "target": { "type": "string" },
                    "replacement": { "type": "string" },
                    "width": { "type": "integer", "default": 1280 },
                    "height": { "type": "integer", "default": 720 },
                    "duration_s": { "type": "number", "default": 4.0 },
                    "has_audio": { "type": "boolean", "default": true },
                    "seed": { "type": "integer", "default": 42 }
                },
                "required": ["source_video", "target", "replacement"]
            }
        },
        {
            "name": "manage_personas",
            "description": "P7 Persona Vault: List characters, upsert a character with multi-architecture LoRAs (krea/klein/flux3/video), or switch active character.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "upsert", "set_active"], "default": "list" },
                    "persona": { "type": "object" },
                    "active_id": { "type": "string" }
                }
            }
        },
        {
            "name": "prepare_lora_training",
            "description": "P7 In-UI Identity LoRA Trainer: Generate an ai-toolkit YAML training plan and time estimate.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job_id": { "type": "string" },
                    "engine": { "type": "string", "enum": ["klein", "krea", "flux3"], "default": "klein" },
                    "trigger_word": { "type": "string" },
                    "steps": { "type": "integer", "default": 1000 }
                },
                "required": ["job_id", "trigger_word"]
            }
        },
        {
            "name": "list_workflows",
            "description": "P8 Nothing-is-a-Black-Box: List all bundled ComfyUI workflows with format, node count, and template slots.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "convert_comfy_editor_to_api",
            "description": "P8: Convert a ComfyUI Editor-format workflow JSON into executable API format using object_info metadata.",
            "inputSchema": {
                "type": "object",
                "properties": { "editor_json": { "type": "object" }, "object_info": { "type": "object" } },
                "required": ["editor_json", "object_info"]
            }
        },
        {
            "name": "plan_seedvr_restore",
            "description": "P8 SeedVR2 HD Restoration: Plan photo or video restoration, colorization, 2-pass stabilization, and SeedVR2 HD upscaling.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "media": { "type": "string", "enum": ["photo", "video"], "default": "photo" },
                    "source": { "type": "string" },
                    "clean": { "type": "boolean", "default": true },
                    "colorize": { "type": "boolean", "default": false },
                    "hd_upscale": { "type": "boolean", "default": true },
                    "stabilize": { "type": "boolean", "default": false },
                    "target_resolution": { "type": "integer", "default": 1440 },
                    "seed": { "type": "integer", "default": 42 }
                },
                "required": ["source"]
            }
        },
        {
            "name": "list_dream_proposals",
            "description": "Dream/REA/RSI Engine: List self-evolution proposals with Solution Matrix & Delta Overview Matrix (Performance / Features / Security).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "compile_ide_prompt",
            "description": "Dream/REA/RSI Studio: Compile a ready-to-paste prompt for Codex, Antigravity, ZCode, or OpenCode ending verbatim with the mandatory NALA evolution directive.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "proposal_id": { "type": "string" },
                    "ide": { "type": "string", "enum": ["codex", "antigravity", "zcode", "opencode"], "default": "antigravity" }
                },
                "required": ["proposal_id"]
            }
        },
        {
            "name": "build_long_take_plan",
            "description": "Upstream Long Take Director (daa3e21): Build a 2-8 window MiniMax H3 long-take graph (17.2s-64.0s @ 24fps) with reroll/approve/rewind/blend director actions.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "take_id": { "type": "string" },
                    "source_image": { "type": "string" },
                    "aspect": { "type": "string", "enum": ["16:9", "9:16", "1:1"], "default": "16:9" },
                    "windows": { "type": "integer", "minimum": 2, "maximum": 8, "default": 4 },
                    "action": { "type": "string", "enum": ["reroll", "approve", "rewind", "blend"], "default": "approve" },
                    "prompts": { "type": "array", "items": { "type": "string" } },
                    "seed": { "type": "integer", "default": 42 }
                },
                "required": ["take_id", "source_image"]
            }
        },
        {
            "name": "build_fasth3_v2_graph",
            "description": "Upstream FastH3 V2 8-Step (daa3e21): Build a FastH3 V2 video or Talking Avatar graph with automatic Metal/ROCm BF16 weight swap when non-CUDA.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "source_image": { "type": "string" },
                    "prompt": { "type": "string" },
                    "audio_file": { "type": "string" },
                    "aspect": { "type": "string", "default": "16:9" },
                    "frames": { "type": "integer", "default": 121 },
                    "seed": { "type": "integer", "default": 42 },
                    "backend": { "type": "string", "enum": ["cuda", "apple_metal", "amd_rocm"], "default": "cuda" }
                },
                "required": ["source_image", "prompt"]
            }
        },
        {
            "name": "build_flux3_klein_ref",
            "description": "Upstream FLUX 3 Image Klein Multi-Reference (b94a6b3): Synthesize identity-locked photography from 1-4 reference photos via ReferenceMultiLatent.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "reference_images": { "type": "array", "items": { "type": "string" } },
                    "prompt": { "type": "string" },
                    "width": { "type": "integer", "default": 1024 },
                    "height": { "type": "integer", "default": 1344 },
                    "seed": { "type": "integer", "default": 42 },
                    "backend": { "type": "string", "enum": ["cuda", "apple_metal", "amd_rocm"], "default": "cuda" }
                },
                "required": ["reference_images", "prompt"]
            }
        },
        {
            "name": "sync_cinesync_vault",
            "description": "DREAM-COS-03: Atomically mirror the Persona Vault into the shared NALA-CineSync-Studio handoff directory for zero-copy media & character sync.",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}

pub fn dispatch_tool(ctx: &McpContext, name: &str, args: &Value) -> Result<Value, String> {
    match name {
        "machine_status" => {
            let url = args["comfy_url"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .unwrap_or_else(|| ctx.active_comfy_url());
            let st = comfy::probe_machine(&url);
            Ok(json!({
                "engine": "NALA-CreatorOS-Studio-rs",
                "version": VERSION,
                "zero_python": true,
                "zero_node": true,
                "sovereign_no_person_lock": true,
                "comfy": st,
                "looks_count": cinema::studio_looks().len(),
                "workflows_count": workflows::list_workflows(&ctx.workflows_dir).len(),
            }))
        }
        "nala_bridge_status" => {
            let st = nala_bridge::probe_nala_ecosystem(ctx.port);
            Ok(serde_json::to_value(st).map_err(|e| e.to_string())?)
        }
        "send_to_cinesync" => {
            let p = args["path"].as_str().ok_or("Missing 'path'")?;
            nala_bridge::send_media_to_cinesync(Path::new(p))
        }
        "list_jobs" => Ok(json!({ "jobs": ctx.jobs.list_jobs() })),
        "list_media" => Ok(json!({ "media": ctx.jobs.list_media() })),
        "compose_shot_card" => {
            let card: ShotCard = serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
            let prompt = cinema::compose_shot_card(&card, None);
            let sweep = if args["four_light_sweep"].as_bool().unwrap_or(false) {
                Some(cinema::compose_four_light_sweep(&card))
            } else {
                None
            };
            Ok(json!({ "prompt": prompt, "four_light_sweep": sweep }))
        }
        "list_looks" => {
            let items = cinema::filter_looks(args["query"].as_str(), args["family"].as_str());
            Ok(json!({ "count": items.len(), "looks": items }))
        }
        "list_camera_presets" => Ok(json!({
            "camera_motion_presets": cinema::CAMERA_MOTION_PRESETS,
            "relight_presets": cinema::RELIGHT_PRESETS,
            "transition_effects": turbo::TRANSITION_EFFECTS,
            "ltx_ic_effects": turbo::LTX_IC_EFFECTS,
        })),
        "check_clip_qa" => {
            let p = args["path"].as_str().ok_or("Missing 'path'")?;
            let take = args["take"].as_u64().unwrap_or(1).clamp(1, 2) as u8;
            let loop_chk = args["check_loop_seam"].as_bool().unwrap_or(false);
            let rep = clip_qa::inspect_clip(Path::new(p), take, loop_chk)?;
            Ok(serde_json::to_value(rep).map_err(|e| e.to_string())?)
        }
        "detect_video_cuts" => {
            let p = args["path"].as_str().ok_or("Missing 'path'")?;
            let res = clip_qa::detect_video_cuts(Path::new(p))?;
            Ok(serde_json::to_value(res).map_err(|e| e.to_string())?)
        }
        "build_turbo_graph" => {
            let recipe = args["recipe"].as_str().ok_or("Missing 'recipe'")?;
            let src = args["source_image"].as_str().ok_or("Missing 'source_image'")?;
            let prompt = args["prompt"].as_str().unwrap_or("cinematic lighting, high detail");
            let seed = args["seed"].as_u64().unwrap_or(42);
            let w = args["width"].as_u64().unwrap_or(1280) as u32;
            let h = args["height"].as_u64().unwrap_or(720) as u32;
            let secs = args["seconds"].as_u64().unwrap_or(5) as u32;
            let vram_gb = args["vram_profile_gb"].as_u64().unwrap_or(24) as u32;
            let (raw_graph, arch) = match recipe {
                "qwen_edit_4step" => (
                    turbo::build_qwen_edit_4step_graph(src, prompt, seed, "nala/qwen_4step"),
                    LoraArch::Klein,
                ),
                "wan22_vace_4step" => (
                    turbo::build_wan22_vace_4step_graph(src, prompt, w, h, secs * 16 + 1, seed, "nala/wan22_4step"),
                    LoraArch::Video,
                ),
                "ltx_transition" => {
                    let end = args["end_image"].as_str().ok_or("Missing 'end_image' for ltx_transition")?;
                    let eff = args["effect"].as_str().unwrap_or("morph");
                    let asp = args["aspect"].as_str().unwrap_or("16:9");
                    (
                        turbo::build_ltx_transition_graph(src, end, eff, secs, asp, seed, "nala/ltx_transition")?,
                        LoraArch::Video,
                    )
                }
                other => return Err(format!("Unknown recipe: {}", other)),
            };
            let vault = PersonaVault::load(&ctx.persona_path());
            let prepared = comfy::prepare_graph(&raw_graph, vram_gb, None, vault.active_persona(), arch);
            let job = if args["submit"].as_bool().unwrap_or(false) {
                Some(ctx.jobs.submit_graph(
                    recipe,
                    raw_graph,
                    ctx.active_comfy_url(),
                    vram_gb,
                    arch,
                    1,
                    None,
                ))
            } else {
                None
            };
            Ok(json!({ "prepared": prepared, "job": job }))
        }
        "downgrade_workflow_vram" => {
            let graph = args.get("graph").ok_or("Missing 'graph'")?;
            let prof = args["profile_gb"].as_u64().unwrap_or(12) as u32;
            let res = vram::downgrade_graph(graph, prof, None);
            Ok(serde_json::to_value(res).map_err(|e| e.to_string())?)
        }
        "build_coverage_shots" => {
            let card: ShotCard = serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
            let plan = director::plan_three_shot_coverage(&card);
            Ok(serde_json::to_value(plan).map_err(|e| e.to_string())?)
        }
        "build_reshoot_graph" => {
            let src = args["source_video"].as_str().ok_or("Missing 'source_video'")?;
            let dur = args["duration_s"].as_f64().unwrap_or(5.0) as f32;
            let frames = turbo::ltx_frame_count(dur, 24);
            let cam = director::resolve_reshoot_camera(
                args["preset"].as_str(),
                args["azimuth"].as_f64().map(|v| v as f32),
                args["elevation"].as_f64().map(|v| v as f32),
                None,
                frames,
            )?;
            let g = director::build_reshoot_graph(
                src,
                &cam,
                args["prompt"].as_str().unwrap_or(""),
                args["width"].as_u64().unwrap_or(1280) as u32,
                args["height"].as_u64().unwrap_or(720) as u32,
                dur,
                args["seed"].as_u64().unwrap_or(42),
                "nala/reshoot",
            )?;
            Ok(json!({ "camera": cam, "graph": g }))
        }
        "build_ripple_graph" => {
            let src = args["source_video"].as_str().ok_or("Missing 'source_video'")?;
            let target = args["target"].as_str().ok_or("Missing 'target'")?;
            let rep = args["replacement"].as_str().ok_or("Missing 'replacement'")?;
            let g = director::build_ripple_video_edit_graph(
                src,
                target,
                rep,
                args["width"].as_u64().unwrap_or(1280) as u32,
                args["height"].as_u64().unwrap_or(720) as u32,
                args["duration_s"].as_f64().unwrap_or(4.0) as f32,
                args["has_audio"].as_bool().unwrap_or(true),
                args["seed"].as_u64().unwrap_or(42),
                "nala/ripple",
            )?;
            Ok(json!({ "graph": g }))
        }
        "manage_personas" => {
            let path = ctx.persona_path();
            let mut vault = PersonaVault::load(&path);
            let action = args["action"].as_str().unwrap_or("list");
            match action {
                "upsert" => {
                    let p: Persona = serde_json::from_value(args["persona"].clone()).map_err(|e| e.to_string())?;
                    let saved = vault.upsert(p);
                    vault.save_atomic(&path)?;
                    Ok(json!({ "saved": saved, "vault": vault }))
                }
                "set_active" => {
                    let aid = args["active_id"].as_str().ok_or("Missing 'active_id'")?;
                    if !vault.personas.iter().any(|p| p.id == aid) {
                        return Err(format!("Persona '{}' not found", aid));
                    }
                    vault.active = Some(aid.to_string());
                    vault.save_atomic(&path)?;
                    Ok(json!({ "active": aid, "vault": vault }))
                }
                _ => Ok(serde_json::to_value(vault).map_err(|e| e.to_string())?),
            }
        }
        "prepare_lora_training" => {
            let jid = args["job_id"].as_str().ok_or("Missing 'job_id'")?;
            let trig = args["trigger_word"].as_str().ok_or("Missing 'trigger_word'")?;
            let eng = args["engine"].as_str().unwrap_or("klein");
            let steps = args["steps"].as_u64().unwrap_or(1000) as u32;
            let plan = persona::build_training_plan(jid, eng, trig, steps, &ctx.data_dir.join("trainings"), None)?;
            Ok(serde_json::to_value(plan).map_err(|e| e.to_string())?)
        }
        "list_workflows" => {
            let wfs = workflows::list_workflows(&ctx.workflows_dir);
            Ok(json!({ "count": wfs.len(), "workflows": wfs }))
        }
        "convert_comfy_editor_to_api" => {
            let ed = args.get("editor_json").ok_or("Missing 'editor_json'")?;
            let oi = args.get("object_info").ok_or("Missing 'object_info'")?;
            let res = workflows::editor_workflow_to_api(ed, oi);
            Ok(serde_json::to_value(res).map_err(|e| e.to_string())?)
        }
        "plan_seedvr_restore" => {
            let src = args["source"].as_str().ok_or("Missing 'source'")?;
            let plan = workflows::plan_seedvr_restore(
                args["media"].as_str().unwrap_or("photo"),
                src,
                args["clean"].as_bool().unwrap_or(true),
                args["colorize"].as_bool().unwrap_or(false),
                args["hd_upscale"].as_bool().unwrap_or(true),
                args["stabilize"].as_bool().unwrap_or(false),
                args["target_resolution"].as_u64().unwrap_or(1440) as u32,
                args["seed"].as_u64().unwrap_or(42),
            )?;
            Ok(serde_json::to_value(plan).map_err(|e| e.to_string())?)
        }
        "list_dream_proposals" => Ok(json!({ "proposals": dream_rsi::list_proposals() })),
        "compile_ide_prompt" => {
            let pid = args["proposal_id"].as_str().ok_or("Missing 'proposal_id'")?;
            let ide = args["ide"].as_str().unwrap_or("antigravity");
            dream_rsi::compile_multi_ide_prompt(pid, ide)
        }
        "build_long_take_plan" => {
            let tid = args["take_id"].as_str().ok_or("Missing 'take_id'")?;
            let src = args["source_image"].as_str().ok_or("Missing 'source_image'")?;
            let asp = args["aspect"].as_str().unwrap_or("16:9");
            let wins = args["windows"].as_u64().unwrap_or(4) as u32;
            let act = args["action"].as_str().unwrap_or("approve");
            let seed = args["seed"].as_u64().unwrap_or(42);
            let prompts: Vec<String> = args["prompts"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let plan = director::build_long_take_plan(tid, src, asp, wins, act, &prompts, seed)?;
            Ok(serde_json::to_value(plan).map_err(|e| e.to_string())?)
        }
        "build_fasth3_v2_graph" => {
            let src = args["source_image"].as_str().ok_or("Missing 'source_image'")?;
            let prompt = args["prompt"].as_str().ok_or("Missing 'prompt'")?;
            let aud = args["audio_file"].as_str();
            let asp = args["aspect"].as_str().unwrap_or("16:9");
            let frames = args["frames"].as_u64().unwrap_or(121) as u32;
            let seed = args["seed"].as_u64().unwrap_or(42);
            let be = match args["backend"].as_str().unwrap_or("cuda") {
                "apple_metal" => vram::GpuBackend::AppleMetal,
                "amd_rocm" => vram::GpuBackend::AmdRocm,
                _ => vram::GpuBackend::Cuda,
            };
            let raw = turbo::build_fasth3_v2_graph(src, prompt, aud, asp, frames, seed, "nala/fasth3_v2");
            let adapted = vram::downgrade_graph_for_backend(&raw, 24, be, None);
            Ok(serde_json::to_value(adapted).map_err(|e| e.to_string())?)
        }
        "build_flux3_klein_ref" => {
            let imgs: Vec<String> = args["reference_images"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let prompt = args["prompt"].as_str().ok_or("Missing 'prompt'")?;
            let w = args["width"].as_u64().unwrap_or(1024) as u32;
            let h = args["height"].as_u64().unwrap_or(1344) as u32;
            let seed = args["seed"].as_u64().unwrap_or(42);
            let be = match args["backend"].as_str().unwrap_or("cuda") {
                "apple_metal" => vram::GpuBackend::AppleMetal,
                "amd_rocm" => vram::GpuBackend::AmdRocm,
                _ => vram::GpuBackend::Cuda,
            };
            let raw = turbo::build_flux3_klein_ref_graph(&imgs, prompt, w, h, seed, "nala/flux3_ref")?;
            let adapted = vram::downgrade_graph_for_backend(&raw, 24, be, None);
            Ok(serde_json::to_value(adapted).map_err(|e| e.to_string())?)
        }
        "sync_cinesync_vault" => {
            let shared = ctx.data_dir.join("cinesync_handoff");
            nala_bridge::sync_persona_vault_to_shared(&ctx.persona_path(), &shared)
        }
        _ => Err(format!("Unknown MCP tool: {}", name)),
    }
}

pub fn handle_jsonrpc(ctx: &McpContext, req: &Value) -> Value {
    let Some(id) = req.get("id").cloned() else {
        return Value::Null;
    };
    let method = req["method"].as_str().unwrap_or("");
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    match method {
        "initialize" => json!({
            "jsonrpc": "2.0",
            "id": id,
            "result": {
                "protocolVersion": params["protocolVersion"].as_str().unwrap_or(PROTOCOL_VERSION),
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "nala-creatoros-studio-rs", "version": VERSION },
                "instructions": "100% Native Safe Rust Standalone Tri-OS AI Cinema, ComfyUI Turbo-Recipe, Adaptive 8-24GB VRAM Swapper, Zero-Python Auto-Clip-QA, NALA-OS Bridge & 2-Click Dream/REA/RSI Engine."
            }
        }),
        "ping" => json!({ "jsonrpc": "2.0", "id": id, "result": {} }),
        "tools/list" => json!({ "jsonrpc": "2.0", "id": id, "result": { "tools": tools_list() } }),
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match dispatch_tool(ctx, name, &args) {
                Ok(result) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": serde_json::to_string_pretty(&result).unwrap_or_else(|_| result.to_string()) }],
                        "structuredContent": result
                    }
                }),
                Err(err) => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": { "content": [{ "type": "text", "text": err }], "isError": true }
                }),
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": format!("Method not found: {}", method) }
        }),
    }
}

pub fn run_stdio_mcp(ctx: &McpContext) {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines().map_while(Result::ok) {
        if line.trim().is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<Value>(&line) {
            Ok(req) => handle_jsonrpc(ctx, &req),
            Err(_) => json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Parse error" } }),
        };
        if !resp.is_null() {
            let _ = writeln!(stdout, "{}", resp);
            let _ = stdout.flush();
        }
    }
}

pub fn fill_named_workflow(workflows_dir: &Path, id: &str, slots: &HashMap<String, Value>) -> Result<Value, String> {
    let raw = workflows::load_workflow_json(workflows_dir, id)?;
    Ok(workflows::fill_workflow_slots(&raw, slots))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_all_26_mcp_tools_and_dispatches_dream_prompt() {
        let ctx = McpContext::from_env();
        let list = handle_jsonrpc(&ctx, &json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" }));
        assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 26);

        let call = handle_jsonrpc(
            &ctx,
            &json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/call",
                "params": {
                    "name": "compile_ide_prompt",
                    "arguments": { "proposal_id": "DREAM-COS-05-MULTI-NODE-CLUSTER-DISPATCH", "ide": "codex" }
                }
            }),
        );
        assert!(call["result"]["isError"].is_null());
        assert_eq!(call["result"]["structuredContent"]["ends_with_mandatory_directive"], true);
    }
}
