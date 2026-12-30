//! **Pearls P5 & P6 — Camera Coverage 3-Pack, Re-Shoot Angle, Next-Shot Chainer,
//! Clean-Plate & Ripple ("Paint-a-Plate") Video Element Swap.**
//!
//! Clean-Room Native Rust implementation of CreatorOS-Studio's camera direction &
//! temporal video editing pipelines, 100% sovereign and ready for `NALA-CineSync-Studio v4.2.0`.

use crate::cinema::{compose_shot_card, ShotCard};
use crate::security;
use crate::turbo::{ltx_frame_count, round_dim};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::process::Command;

pub const RESHOOT_IC_LORA: &str = "LTX2/LTX2.3-22B_IC-LoRA-CrossView-Warp_v2_6000.safetensors";
pub const CLEANPLATE_IC_LORA: &str = "ltx/ltx-2.5-22b-ic-lora-clean-plate-1.0.safetensors";
pub const RIPPLE_IC_LORA: &str = "ltx/LTX25_Ripple_v11.safetensors";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraKeyframe {
    /// Normalized time `[0.0, 1.0]` or resolved 1-based frame index.
    pub t: f32,
    pub frame: u32,
    pub azimuth: f32,
    pub elevation: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ReshootCamera {
    Static { azimuth: f32, elevation: f32 },
    Trajectory { keyframes: Vec<CameraKeyframe> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoverageShot {
    pub role: String,
    pub framing_id: String,
    pub focal_length: String,
    pub prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoveragePlan {
    pub scene: String,
    pub shots: Vec<CoverageShot>,
}

/// **Pearl P5 (Coverage)**: Builds a coordinated 3-shot coverage pack (`Wide + ¾ Medium + Close-Up`)
/// keeping lighting, camera body, lens optic, film stock, mood, and color grade locked.
pub fn plan_three_shot_coverage(base: &ShotCard) -> CoveragePlan {
    let specs = [
        ("wide_establishing", "large", "24mm"),
        ("medium_three_quarter", "americain", "50mm"),
        ("close_up_hero", "gros-plan", "85mm"),
    ];
    let mut shots = Vec::with_capacity(3);
    for (role, framing, focal) in specs {
        let mut c = base.clone();
        c.framing = framing.to_string();
        c.focal_length = focal.to_string();
        let prompt = compose_shot_card(&c, None);
        shots.push(CoverageShot {
            role: role.to_string(),
            framing_id: framing.to_string(),
            focal_length: focal.to_string(),
            prompt,
        });
    }
    CoveragePlan {
        scene: base.scene.clone(),
        shots,
    }
}

/// Clamps camera angles to safe LTX CrossView-Warp ranges (`az ∈ [-90, 90]`, `el ∈ [-35, 45]`).
pub fn clamp_angles(az: f32, el: f32) -> (f32, f32) {
    (az.clamp(-90.0, 90.0), el.clamp(-35.0, 45.0))
}

/// Resolves a named Re-Shoot preset (`low-angle`, `high-angle`, `sweep`, `crane-down`, `orbit`)
/// or custom angles / keyframes into a [`ReshootCamera`].
pub fn resolve_reshoot_camera(
    preset: Option<&str>,
    azimuth: Option<f32>,
    elevation: Option<f32>,
    keyframes: Option<&[(f32, f32, f32)]>,
    frame_count: u32,
) -> Result<ReshootCamera, String> {
    if let Some(p) = preset {
        match p {
            "contre-plongee" | "low-angle" => {
                return Ok(ReshootCamera::Static { azimuth: 15.0, elevation: -15.0 });
            }
            "plongee" | "high-angle" => {
                return Ok(ReshootCamera::Static { azimuth: -15.0, elevation: 25.0 });
            }
            "profile-left" => {
                return Ok(ReshootCamera::Static { azimuth: -45.0, elevation: 0.0 });
            }
            "profile-right" => {
                return Ok(ReshootCamera::Static { azimuth: 45.0, elevation: 0.0 });
            }
            "balayage" | "sweep" => {
                return Ok(ReshootCamera::Trajectory {
                    keyframes: vec![
                        CameraKeyframe { t: 0.0, frame: 1, azimuth: -35.0, elevation: 5.0 },
                        CameraKeyframe { t: 1.0, frame: frame_count, azimuth: 35.0, elevation: 5.0 },
                    ],
                });
            }
            "descente" | "crane-down" => {
                return Ok(ReshootCamera::Trajectory {
                    keyframes: vec![
                        CameraKeyframe { t: 0.0, frame: 1, azimuth: 20.0, elevation: 35.0 },
                        CameraKeyframe { t: 1.0, frame: frame_count, azimuth: 20.0, elevation: 0.0 },
                    ],
                });
            }
            "orbite" | "orbit" => {
                return Ok(ReshootCamera::Trajectory {
                    keyframes: vec![
                        CameraKeyframe { t: 0.0, frame: 1, azimuth: -50.0, elevation: 10.0 },
                        CameraKeyframe { t: 1.0, frame: frame_count, azimuth: 50.0, elevation: 10.0 },
                    ],
                });
            }
            _ => {}
        }
    }

    if let Some(kfs) = keyframes.filter(|k| k.len() >= 2) {
        let mut out: Vec<CameraKeyframe> = kfs
            .iter()
            .take(4)
            .map(|&(t, az, el)| {
                let tc = t.clamp(0.0, 1.0);
                let (caz, cel) = clamp_angles(az, el);
                let frame = (1.0 + tc * (frame_count.saturating_sub(1) as f32)).round() as u32;
                CameraKeyframe {
                    t: tc,
                    frame: frame.max(1),
                    azimuth: caz,
                    elevation: cel,
                }
            })
            .collect();
        out.sort_by(|a, b| a.t.partial_cmp(&b.t).unwrap_or(std::cmp::Ordering::Equal));
        return Ok(ReshootCamera::Trajectory { keyframes: out });
    }

    if let (Some(az), Some(el)) = (azimuth, elevation) {
        let (caz, cel) = clamp_angles(az, el);
        return Ok(ReshootCamera::Static { azimuth: caz, elevation: cel });
    }

    Err("Specify a reshoot preset, azimuth+elevation, or at least 2 keyframes".into())
}

/// **Pearl P5 (Re-Shoot Angle)**: Builds an LTX-2.3 CrossView-Warp v2 ComfyUI API graph
/// that re-shoots an existing video clip from a brand new 3D camera angle or trajectory.
pub fn build_reshoot_graph(
    source_video: &str,
    camera: &ReshootCamera,
    prompt: &str,
    width: u32,
    height: u32,
    duration_s: f32,
    seed: u64,
    filename_prefix: &str,
) -> Result<Value, String> {
    let safe_src = security::sanitize_filename(source_video)?;
    let w = round_dim(width, 32, 512);
    let h = round_dim(height, 32, 512);
    let frames = ltx_frame_count(duration_s.min(5.0), 24);
    let (az, el, traj_json) = match camera {
        ReshootCamera::Static { azimuth, elevation } => (*azimuth, *elevation, Value::Null),
        ReshootCamera::Trajectory { keyframes } => {
            let first = keyframes.first().cloned().unwrap_or(CameraKeyframe {
                t: 0.0,
                frame: 1,
                azimuth: 0.0,
                elevation: 0.0,
            });
            (first.azimuth, first.elevation, serde_json::to_value(keyframes).unwrap_or(Value::Null))
        }
    };
    let clean_prompt = if prompt.trim().is_empty() {
        "The exact same scene and subject re-shot from the new camera angle, coherent lighting and motion, photorealistic cinema footage."
            .to_string()
    } else {
        security::sanitize_text(prompt, 500)
    };

    Ok(json!({
        "src":   { "class_type": "VHS_LoadVideo", "inputs": { "video": safe_src, "force_rate": 24, "custom_width": w, "custom_height": h, "frame_load_cap": frames, "skip_first_frames": 0, "select_every_nth": 1 } },
        "warp":  { "class_type": "CrossViewWarpCamera", "inputs": { "images": ["src", 0], "azimuth": az, "elevation": el, "keyframes": traj_json } },
        "unet":  { "class_type": "UNETLoader", "inputs": { "unet_name": "ltx-2.5-22b-dev-fp8.safetensors", "weight_dtype": "default" } },
        "lora":  { "class_type": "LoraLoaderModelOnly", "inputs": { "model": ["unet", 0], "lora_name": RESHOOT_IC_LORA, "strength_model": 1.3 } },
        "clip":  { "class_type": "CLIPLoader", "inputs": { "clip_name": "gemma_3_12B_it_fp8_scaled.safetensors", "type": "ltxv", "device": "default" } },
        "vae":   { "class_type": "VAELoader", "inputs": { "vae_name": "ltx-2.5-video-vae.safetensors" } },
        "pos":   { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": clean_prompt } },
        "neg":   { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": "blurry, warped geometry, flicker, jump cut, artifacts" } },
        "cond":  { "class_type": "LTXVConditioning", "inputs": { "positive": ["pos", 0], "negative": ["neg", 0], "frame_rate": 24 } },
        "lat":   { "class_type": "EmptyLTXVLatentVideo", "inputs": { "width": w, "height": h, "length": frames, "batch_size": 1 } },
        "guide": { "class_type": "LTXAddVideoICLoRAGuide", "inputs": { "positive": ["cond", 0], "negative": ["cond", 1], "vae": ["vae", 0], "latent": ["lat", 0], "image": ["warp", 0], "frame_idx": 0, "strength": 1.0, "latent_downscale_factor": 1 } },
        "noise": { "class_type": "RandomNoise", "inputs": { "noise_seed": seed } },
        "gd":    { "class_type": "CFGGuider", "inputs": { "model": ["lora", 0], "positive": ["guide", 0], "negative": ["guide", 1], "cfg": 1.0 } },
        "smp":   { "class_type": "KSamplerSelect", "inputs": { "sampler_name": "euler" } },
        "sch":   { "class_type": "BasicScheduler", "inputs": { "model": ["lora", 0], "scheduler": "simple", "steps": 8, "denoise": 1.0 } },
        "ks":    { "class_type": "SamplerCustomAdvanced", "inputs": { "noise": ["noise", 0], "guider": ["gd", 0], "sampler": ["smp", 0], "sigmas": ["sch", 0], "latent_image": ["guide", 2] } },
        "crop":  { "class_type": "LTXVCropGuides", "inputs": { "positive": ["guide", 0], "negative": ["guide", 1], "latent": ["ks", 0] } },
        "dec":   { "class_type": "VAEDecodeTiled", "inputs": { "samples": ["crop", 2], "vae": ["vae", 0], "tile_size": 512, "overlap": 64, "temporal_size": 128, "temporal_overlap": 32 } },
        "vid":   { "class_type": "CreateVideo", "inputs": { "images": ["dec", 0], "fps": 24, "bit_depth": 8 } },
        "save":  { "class_type": "SaveVideo", "inputs": { "video": ["vid", 0], "filename_prefix": filename_prefix, "format": "auto", "codec": "auto" } }
    }))
}

/// **Pearl P5 (Next Shot)**: Extracts the final frame of a video clip via native `ffmpeg`
/// so the next generated shot starts seamlessly from the exact last frame.
pub fn extract_last_frame(video_path: &Path, output_png: &Path) -> Result<(), String> {
    if !video_path.exists() {
        return Err(format!("Source video not found: {}", video_path.display()));
    }
    let status = Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-sseof", "-0.1", "-i"])
        .arg(video_path)
        .args(["-frames:v", "1", "-update", "1"])
        .arg(output_png)
        .status()
        .map_err(|e| format!("Failed to invoke ffmpeg: {}", e))?;
    if !status.success() {
        return Err(format!("ffmpeg last-frame extraction exited with {:?}", status.code()));
    }
    Ok(())
}

/// **Pearl P6 (Ripple / Paint-a-Plate)**: Builds the 3-stage ComfyUI API graph that swaps a target
/// element/object/garment in an existing video clip without flicker:
/// 1. SAM3 tracks `target` and edits Frame 1 cleanly (`target` → `replacement`)
/// 2. `LTX25_Ripple_v11.safetensors` propagates the Frame-1 edit temporally across all frames
/// 3. SAM3 union-matte pastes the modified region back over the original plate (keeping audio intact).
pub fn build_ripple_video_edit_graph(
    source_video: &str,
    target: &str,
    replacement: &str,
    width: u32,
    height: u32,
    duration_s: f32,
    has_audio: bool,
    seed: u64,
    filename_prefix: &str,
) -> Result<Value, String> {
    let safe_src = security::sanitize_filename(source_video)?;
    let tgt = security::sanitize_text(target, 120);
    let rep = security::sanitize_text(replacement, 300);
    if tgt.trim().is_empty() || rep.trim().is_empty() {
        return Err("Both target element and replacement prompt are required".into());
    }

    let fps = 24u32;
    let w = round_dim(width, 32, 512);
    let h = round_dim(height, 32, 512);
    let frames = ltx_frame_count(duration_s.min(5.0), fps);
    let mut g = json!({
        "src":    { "class_type": "VHS_LoadVideo", "inputs": { "video": safe_src, "force_rate": fps, "custom_width": w, "custom_height": h, "frame_load_cap": frames, "skip_first_frames": 0, "select_every_nth": 1 } },
        "plate":  { "class_type": "ImageScale", "inputs": { "image": ["src", 0], "upscale_method": "lanczos", "width": w, "height": h, "crop": "disabled" } },
        "f0":     { "class_type": "ImageFromBatch", "inputs": { "image": ["plate", 0], "batch_index": 0, "length": 1 } },
        "sam":    { "class_type": "LoadSAM3Model", "inputs": { "model_name": "sam3.pt" } },
        "st1":    { "class_type": "CLIPTextEncode", "inputs": { "clip": ["sam", 1], "text": tgt } },
        "trk1":   { "class_type": "SAM3_VideoTrack", "inputs": { "images": ["plate", 0], "model": ["sam", 0], "detection_threshold": 0.35, "max_objects": 1, "detect_interval": 1, "conditioning": ["st1", 0] } },
        "m":      { "class_type": "SAM3_TrackToMask", "inputs": { "track_data": ["trk1", 0], "object_indices": "0" } },
        "m0":     { "class_type": "MaskFromBatch", "inputs": { "mask": ["m", 0], "batch_index": 0, "length": 1 } },
        // Stage 1: Frame-1 targeted inpaint edit
        "ku":     { "class_type": "UNETLoader", "inputs": { "unet_name": "flux-2-klein-9b-fp8.safetensors", "weight_dtype": "default" } },
        "kc":     { "class_type": "CLIPLoader", "inputs": { "clip_name": "qwen_3_8b_fp8mixed.safetensors", "type": "flux2", "device": "default" } },
        "kv":     { "class_type": "VAELoader", "inputs": { "vae_name": "flux2-vae.safetensors" } },
        "kpos":   { "class_type": "CLIPTextEncode", "inputs": { "clip": ["kc", 0], "text": format!("The {} becomes {}.", tgt, rep) } },
        "kneg":   { "class_type": "ConditioningZeroOut", "inputs": { "conditioning": ["kpos", 0] } },
        "qgrow":  { "class_type": "GrowMask", "inputs": { "mask": ["m0", 0], "expand": 16, "tapered_corners": true } },
        "qenc":   { "class_type": "VAEEncode", "inputs": { "pixels": ["f0", 0], "vae": ["kv", 0] } },
        "qnm":    { "class_type": "SetLatentNoiseMask", "inputs": { "samples": ["qenc", 0], "mask": ["qgrow", 0] } },
        "qk":     { "class_type": "KSampler", "inputs": { "model": ["ku", 0], "seed": seed, "steps": 16, "cfg": 1.0, "sampler_name": "euler", "scheduler": "simple", "positive": ["kpos", 0], "negative": ["kneg", 0], "latent_image": ["qnm", 0], "denoise": 1.0 } },
        "qdec":   { "class_type": "VAEDecode", "inputs": { "samples": ["qk", 0], "vae": ["kv", 0] } },
        "fres":   { "class_type": "ImageCompositeMasked", "inputs": { "destination": ["f0", 0], "source": ["qdec", 0], "x": 0, "y": 0, "resize_source": false, "mask": ["qgrow", 0] } },
        "rest":   { "class_type": "ImageFromBatch", "inputs": { "image": ["plate", 0], "batch_index": 1, "length": 4096 } },
        "batch":  { "class_type": "BatchImagesNode", "inputs": { "images.image0": ["fres", 0], "images.image1": ["rest", 0] } },
        // Stage 2: Temporal propagation via LTX-2.5 + Ripple v1.1
        "unet":   { "class_type": "UNETLoader", "inputs": { "unet_name": "ltx-2.5-22b-dev-fp8.safetensors", "weight_dtype": "default" } },
        "lora":   { "class_type": "LoraLoaderModelOnly", "inputs": { "model": ["unet", 0], "lora_name": RIPPLE_IC_LORA, "strength_model": 1.35 } },
        "clip":   { "class_type": "CLIPLoader", "inputs": { "clip_name": "gemma_3_12B_it_fp8_scaled.safetensors", "type": "ltxv", "device": "default" } },
        "vae":    { "class_type": "VAELoader", "inputs": { "vae_name": "ltx-2.5-video-vae.safetensors" } },
        "avae":   { "class_type": "VAELoader", "inputs": { "vae_name": "ltx-2.5-audio-vae.safetensors" } },
        "pos":    { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": format!("Use the reference video for motion, timing, camera movement, framing and lighting changes; follow the edited first frame for every change of content, light and style. Changed in the first frame: the {} becomes {}; it keeps moving naturally and stays in place for the whole shot.", tgt, rep) } },
        "neg":    { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": "blurry, low resolution, compression artifacts, glitch, flicker, still image" } },
        "cond":   { "class_type": "LTXVConditioning", "inputs": { "positive": ["pos", 0], "negative": ["neg", 0], "frame_rate": fps } },
        "lat":    { "class_type": "EmptyLTXVLatentVideo", "inputs": { "width": w, "height": h, "length": frames, "batch_size": 1 } },
        "guide":  { "class_type": "LTXAddVideoICLoRAGuide", "inputs": { "positive": ["cond", 0], "negative": ["cond", 1], "vae": ["vae", 0], "latent": ["lat", 0], "image": ["batch", 0], "frame_idx": 0, "strength": 1.0, "latent_downscale_factor": 1 } },
        "alat":   { "class_type": "LTXVEmptyLatentAudio", "inputs": { "audio_vae": ["avae", 0], "frames_number": frames, "frame_rate": fps, "batch_size": 1 } },
        "n":      { "class_type": "RandomNoise", "inputs": { "noise_seed": seed } },
        "gd":     { "class_type": "CFGGuider", "inputs": { "model": ["lora", 0], "positive": ["guide", 0], "negative": ["guide", 1], "cfg": 1.0 } },
        "smp":    { "class_type": "KSamplerSelect", "inputs": { "sampler_name": "euler" } },
        "sch":    { "class_type": "BasicScheduler", "inputs": { "model": ["lora", 0], "scheduler": "simple", "steps": 8, "denoise": 1.0 } },
        "av":     { "class_type": "LTXVConcatAVLatent", "inputs": { "video_latent": ["guide", 2], "audio_latent": ["alat", 0] } },
        "k":      { "class_type": "SamplerCustomAdvanced", "inputs": { "noise": ["n", 0], "guider": ["gd", 0], "sampler": ["smp", 0], "sigmas": ["sch", 0], "latent_image": ["av", 0] } },
        "sep":    { "class_type": "LTXVSeparateAVLatent", "inputs": { "av_latent": ["k", 0] } },
        "crop":   { "class_type": "LTXVCropGuides", "inputs": { "positive": ["guide", 0], "negative": ["guide", 1], "latent": ["sep", 0] } },
        "dec":    { "class_type": "VAEDecodeTiled", "inputs": { "samples": ["crop", 2], "vae": ["vae", 0], "tile_size": 512, "overlap": 64, "temporal_size": 128, "temporal_overlap": 32 } },
        // Stage 3: Union-matte paste-back over untouched original plate
        "st2":    { "class_type": "CLIPTextEncode", "inputs": { "clip": ["sam", 1], "text": tgt } },
        "trk2":   { "class_type": "SAM3_VideoTrack", "inputs": { "images": ["dec", 0], "model": ["sam", 0], "detection_threshold": 0.35, "max_objects": 1, "detect_interval": 1, "conditioning": ["st2", 0] } },
        "m2":     { "class_type": "SAM3_TrackToMask", "inputs": { "track_data": ["trk2", 0], "object_indices": "0" } },
        "mu":     { "class_type": "MaskComposite", "inputs": { "destination": ["m", 0], "source": ["m2", 0], "x": 0, "y": 0, "operation": "add" } },
        "cm":     { "class_type": "GrowMaskWithBlur", "inputs": { "mask": ["mu", 0], "expand": 12, "tapered_corners": true, "blur_radius": 19 } },
        "out":    { "class_type": "ImageCompositeMasked", "inputs": { "destination": ["plate", 0], "source": ["dec", 0], "x": 0, "y": 0, "resize_source": false, "mask": ["cm", 0] } },
        "vid":    { "class_type": "CreateVideo", "inputs": { "images": ["out", 0], "fps": fps, "bit_depth": 8 } },
        "save":   { "class_type": "SaveVideo", "inputs": { "video": ["vid", 0], "filename_prefix": filename_prefix, "format": "auto", "codec": "auto" } }
    });

    if has_audio {
        let dur_s = ((frames as f64 / fps as f64) * 1000.0).round() / 1000.0;
        g["audio_trim"] = json!({
            "class_type": "TrimAudioDuration",
            "inputs": { "audio": ["src", 2], "start_index": 0, "duration": dur_s }
        });
        g["vid"]["inputs"]["audio"] = json!(["audio_trim", 0]);
    }
    Ok(g)
}

/// Upstream `daa3e21` (`server/planlong.js`): Directed Long Take constants (MiniMax H3 multi-window).
pub const LONG_TAKE_WINDOW_FRAMES: u32 = 226;
pub const LONG_TAKE_OVERLAP_FRAMES: u32 = 39;
pub const LONG_TAKE_MIN_WINDOWS: u32 = 2;
pub const LONG_TAKE_MAX_WINDOWS: u32 = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LongTakePlan {
    pub take_id: String,
    pub source_image: String,
    pub aspect: String,
    pub windows: u32,
    pub total_frames: u32,
    pub duration_s: f32,
    pub action: String,
    pub window_prompts: Vec<String>,
    pub graph: Value,
}

/// Computes total frames for a directed Long Take of `windows` windows (`226 + (n - 1) * (226 - 39)`).
pub fn long_take_frames(windows: u32) -> u32 {
    let n = windows.clamp(LONG_TAKE_MIN_WINDOWS, LONG_TAKE_MAX_WINDOWS);
    LONG_TAKE_WINDOW_FRAMES + (n - 1) * (LONG_TAKE_WINDOW_FRAMES - LONG_TAKE_OVERLAP_FRAMES)
}

/// Builds an upstream **`Long Take` Multi-Window Director** (`17.2s`–`64.0s` @ 24fps) plan + ComfyUI graph
/// supporting `reroll`, `approve`, `rewind`, and `blend` director actions.
pub fn build_long_take_plan(
    take_id: &str,
    source_image: &str,
    aspect: &str,
    windows: u32,
    action: &str,
    prompts: &[String],
    seed: u64,
) -> Result<LongTakePlan, String> {
    let safe_id = security::sanitize_slug(take_id);
    if safe_id.is_empty() {
        return Err("Invalid take_id for Long Take".into());
    }
    let safe_img = security::sanitize_filename(source_image)?;
    let n = windows.clamp(LONG_TAKE_MIN_WINDOWS, LONG_TAKE_MAX_WINDOWS);
    let act = match action {
        "reroll" | "approve" | "rewind" | "blend" => action.to_string(),
        _ => "approve".to_string(),
    };
    let fmt_label = match aspect {
        "16:9" => "16:9 (Widescreen)",
        "1:1" => "1:1 (Square)",
        _ => "9:16 (Portrait Widescreen)",
    };
    let total_frames = long_take_frames(n);
    let duration_s = ((total_frames as f32 / 24.0) * 10.0).round() / 10.0;
    let mut win_prompts: Vec<String> = prompts
        .iter()
        .take(n as usize)
        .map(|s| security::sanitize_text(s, 360))
        .collect();
    while win_prompts.len() < n as usize {
        win_prompts.push(
            win_prompts
                .last()
                .cloned()
                .unwrap_or_else(|| "continuous cinematic camera move, coherent lighting and identity".into()),
        );
    }

    let graph = json!({
        "unet":     { "class_type": "UNETLoader", "inputs": { "unet_name": "fastvideo_fasth3_8step_v2_pruned_int8_convrot.safetensors", "weight_dtype": "default" } },
        "img":      { "class_type": "LoadImage", "inputs": { "image": safe_img } },
        "hybrid":   { "class_type": "H3ClownHybridWindows", "inputs": { "model": ["unet", 0], "window_length": LONG_TAKE_WINDOW_FRAMES, "overlap": LONG_TAKE_OVERLAP_FRAMES, "switch_step": 6, "capstone_step": 6 } },
        "director": { "class_type": "GeiruWindowDirector", "inputs": { "model": ["hybrid", 0], "start_image": ["img", 0], "take_id": safe_id, "windows": n, "aspect": fmt_label, "action": act, "seed": seed, "prompts": win_prompts } },
        "save":     { "class_type": "SaveVideo", "inputs": { "video": ["director", 0], "filename_prefix": format!("nala/longtake_{}", safe_id), "format": "auto", "codec": "auto" } }
    });

    Ok(LongTakePlan {
        take_id: safe_id,
        source_image: safe_img,
        aspect: aspect.to_string(),
        windows: n,
        total_frames,
        duration_s,
        action: act,
        window_prompts: win_prompts,
        graph,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_coverage_reshoot_ripple_and_long_take() {
        let mut base = ShotCard::default();
        base.scene = "musician standing on stage under laser grid".into();
        let cov = plan_three_shot_coverage(&base);
        assert_eq!(cov.shots.len(), 3);
        assert!(cov.shots[0].prompt.contains("24mm"));
        assert!(cov.shots[2].prompt.contains("85mm"));

        let cam = resolve_reshoot_camera(Some("orbit"), None, None, None, 121).unwrap();
        let rg = build_reshoot_graph("clip01.mp4", &cam, "", 1280, 720, 5.0, 99, "out/rs").unwrap();
        assert_eq!(rg["lora"]["inputs"]["lora_name"], RESHOOT_IC_LORA);

        let ripple = build_ripple_video_edit_graph(
            "clip01.mp4",
            "black jacket",
            "neon tactical hoodie",
            1280,
            720,
            4.0,
            true,
            123,
            "out/ripple",
        )
        .unwrap();
        assert_eq!(ripple["lora"]["inputs"]["lora_name"], RIPPLE_IC_LORA);
        assert!(ripple.get("audio_trim").is_some());

        // Long Take: 2 windows = 413 frames (~17.2s), 8 windows = 1535 frames (~64.0s)
        assert_eq!(long_take_frames(2), 413);
        assert_eq!(long_take_frames(8), 1535);
        let lt = build_long_take_plan("club_oner", "hero.png", "16:9", 4, "approve", &["slow push-in".into()], 7).unwrap();
        assert_eq!(lt.windows, 4);
        assert_eq!(lt.window_prompts.len(), 4);
        assert_eq!(lt.graph["director"]["inputs"]["action"], "approve");
    }
}
