//! **Pearl P3 — 4-Step / 8-Step Contest-Winner Turbo ComfyUI Recipes, LTX-2.5 Single-Tile,
//! 9 Shot-to-Shot Morph Transitions & 7 Lightricks IC-LoRA Video Effects.**
//!
//! Encodes the measured high-speed pipelines (`44s → 7s` Qwen-Image-Edit 4-Step Lightning,
//! `440s → 59s` Wan 2.2 Fun VACE 4-Step `lightx2v`, LTX-2.5 Single-Tile up to 10s).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurboRecipeSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub steps: u32,
    pub speedup_label: &'static str,
    pub lora: Option<&'static str>,
    pub description: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitionSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub motion_path: &'static str,
    pub camera: &'static str,
    pub sound: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LtxIcEffectSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub lora: &'static str,
    pub single_pass: bool,
    pub strength: f32,
    pub negative: &'static str,
    pub prompt_template: &'static str,
}

pub const TURBO_RECIPES: &[TurboRecipeSpec] = &[
    TurboRecipeSpec {
        id: "qwen_image_edit_4step",
        name: "Qwen-Image-Edit 4-Step Lightning",
        category: "photo_edit",
        steps: 4,
        speedup_label: "44s → 7s (6.3×)",
        lora: Some("Qwen-Image-Edit-2511-Lightning-4steps-V1.0-bf16.safetensors"),
        description: "Instruction-guided photo editing, relighting & restoration with 4-step Lightning distillation.",
    },
    TurboRecipeSpec {
        id: "wan22_vace_4step",
        name: "Wan 2.2 Fun VACE 4-Step lightx2v",
        category: "video_vace",
        steps: 4,
        speedup_label: "440s → 59s (7.4×)",
        lora: Some("wan2.2_i2v_lightx2v_4steps_lora_v1_high_noise.safetensors"),
        description: "High-speed Wan 2.2 Fun VACE reframe, colorize & border-inpaint pipeline using 4-step lightx2v distillation.",
    },
    TurboRecipeSpec {
        id: "ltx25_single_tile",
        name: "LTX-2.5 Single-Tile 10s Audio+Video",
        category: "video_i2v",
        steps: 8,
        speedup_label: "Single-Tile up to 10s (0 seams)",
        lora: None,
        description: "Seamless LTX-2.5 I2V with native synchronized audio and single-tile decode up to 241 frames.",
    },
    TurboRecipeSpec {
        id: "fasth3_v2_8step",
        name: "FastH3 V2 8-Step Cinema & Talking Avatar",
        category: "video_h3",
        steps: 8,
        speedup_label: "8-Step Cinema + Lip-Sync (24 fps)",
        lora: None,
        description: "Upstream daa3e21 FastH3 V2 8-step video & talking-avatar graph (auto-swaps int8_convrot to BF16 on Metal/ROCm).",
    },
    TurboRecipeSpec {
        id: "flux3_klein_multiref",
        name: "FLUX 3 Image Klein Multi-Reference Photo",
        category: "photo_gen",
        steps: 16,
        speedup_label: "Up to 4 Reference Photos (Identity Lock)",
        lora: None,
        description: "Upstream b94a6b3 ReferenceMultiLatent photo synthesis on FLUX 3 Image Klein with multi-photo identity conditioning.",
    },
];

pub const TRANSITION_EFFECTS: &[TransitionSpec] = &[
    TransitionSpec {
        id: "morph",
        name: "Morph",
        motion_path: "The first scene flows and morphs continuously into the second scene in one fluid movement, shapes and colours blending smoothly",
        camera: "slow continuous push-in",
        sound: "a soft airy whoosh",
    },
    TransitionSpec {
        id: "smoke",
        name: "Smoke",
        motion_path: "Thick billowing smoke rolls in from the edges and swallows the first scene; the smoke swirls and thins, revealing the second scene as it clears",
        camera: "slow push-in through the smoke",
        sound: "a deep whoosh of rolling smoke",
    },
    TransitionSpec {
        id: "ink",
        name: "Ink",
        motion_path: "The first scene dissolves into dense black ink that blooms and spirals through the air like ink in water, then gathers and reforms into the second scene",
        camera: "static camera",
        sound: "a muffled underwater swirl",
    },
    TransitionSpec {
        id: "light",
        name: "Light Burst",
        motion_path: "A blinding flash of white light bursts from the center of the first scene, rays and lens flares filling the frame, then fading to reveal the second scene",
        camera: "static camera",
        sound: "a bright rising whoosh and a shimmering chime",
    },
    TransitionSpec {
        id: "zoom",
        name: "Zoom Through",
        motion_path: "The camera rushes forward into the first scene, diving through the frame with streaking motion blur, and emerges inside the second scene",
        camera: "fast dolly-in that slows down at the end",
        sound: "a rushing wind whoosh",
    },
    TransitionSpec {
        id: "whip",
        name: "Whip Pan",
        motion_path: "The camera whips sideways away from the first scene in a fast blurred pan and lands precisely on the second scene, which comes into sharp focus",
        camera: "fast horizontal whip pan with motion blur, settling at the end",
        sound: "a sharp swish",
    },
    TransitionSpec {
        id: "wind",
        name: "Wind Vortex",
        motion_path: "Wind enters from outside the frame, wrapping around the scene in a spiral of airborne dust and leaves until opaque debris covers the frame, then clears to reveal the second scene",
        camera: "locked camera, fixed framing",
        sound: "a rising howling wind that drops to a calm breeze",
    },
    TransitionSpec {
        id: "water",
        name: "Water Wave",
        motion_path: "The first scene liquefies into clear rushing water that rises as a tall wave, curls through the frame and reshapes itself into the second scene as the water settles",
        camera: "static camera",
        sound: "rushing water and a soft splash",
    },
    TransitionSpec {
        id: "melt",
        name: "Gloss Melt",
        motion_path: "The first scene softens and melts downward in thick glossy drips, liquefying into a swirling pool of color that rises and solidifies into the second scene",
        camera: "static camera",
        sound: "viscous dripping and a low warm hum",
    },
];

pub const LTX_IC_EFFECTS: &[LtxIcEffectSpec] = &[
    LtxIcEffectSpec {
        id: "refine-details",
        name: "Refine Details",
        lora: "ltx/ltx-2.5-22b-ic-lora-refine-details-1.0.safetensors",
        single_pass: false,
        strength: 1.0,
        negative: "",
        prompt_template: "Sharp photographic detail, crisp textures, natural grain, high resolution footage. The exact same scene, motion and framing.",
    },
    LtxIcEffectSpec {
        id: "day-to-night",
        name: "Day to Night",
        lora: "ltx/ltx-2.5-22b-ic-lora-day-to-night-0.9.safetensors",
        single_pass: false,
        strength: 1.0,
        negative: "",
        prompt_template: "The exact same scene at night {detail}, with the same camera movement and the same people and objects. Night lighting, realistic.",
    },
    LtxIcEffectSpec {
        id: "deblur",
        name: "Unblur",
        lora: "ltx/ltx-2.5-22b-ic-lora-deblur-0.9.safetensors",
        single_pass: false,
        strength: 1.0,
        negative: "",
        prompt_template: "The exact same footage, sharp and in focus, with no motion blur and no defocus. Same scene, same motion.",
    },
    LtxIcEffectSpec {
        id: "decompression",
        name: "Remove Compression",
        lora: "ltx/ltx-2.5-22b-ic-lora-decompression-0.9.safetensors",
        single_pass: false,
        strength: 1.0,
        negative: "",
        prompt_template: "The exact same footage, clean, with no compression artifacts, no blocking and no banding. Same scene, same motion.",
    },
    LtxIcEffectSpec {
        id: "restore",
        name: "Restore Footage",
        lora: "ltx/ltx-2.5-22b-ic-lora-restore-1.0.safetensors",
        single_pass: true,
        strength: 1.0,
        negative: "logos, signage, lettering, blurry, soft, plastic, smeared detail, oversharpened halos, warped faces",
        prompt_template: "{detail} Natural colour, sharp photographic detail, crisp faces and clothing texture, natural grain, high resolution footage.",
    },
    LtxIcEffectSpec {
        id: "colorize",
        name: "Colorize B&W",
        lora: "ltx/ltx-2.5-22b-ic-lora-colorization-0.9.safetensors",
        single_pass: true,
        strength: 1.0,
        negative: "blur, distorted face, text, subtitles, logo, watermark, monochrome, sepia, desaturated",
        prompt_template: "COLORIZE the same scene in vivid natural colors {detail}, realistic skin tones, true-to-life clothing and surroundings. Subject identity, framing and geometry identical.",
    },
    LtxIcEffectSpec {
        id: "water",
        name: "Add Water",
        lora: "ltx/ltx-2.5-22b-ic-lora-water-simulation-0.9.safetensors",
        single_pass: true,
        strength: 1.25,
        negative: "",
        prompt_template: "ADD WATER {detail}. Subject identity, clothing, framing, and background geometry are identical to the reference; only water-related elements differ.",
    },
];

/// Rounds dimensions to a clean multiple of `step` (16 for Wan, 32 for LTX).
pub fn round_dim(px: u32, step: u32, min_px: u32) -> u32 {
    let clamped = px.max(min_px);
    ((clamped + step / 2) / step).max(1) * step
}

/// Computes `8n+1` frame count for LTX-2.5 (max 241 frames = 10s @ 24fps).
pub fn ltx_frame_count(seconds: f32, fps: u32) -> u32 {
    let clamped_s = seconds.clamp(2.0, 10.0);
    let raw = (clamped_s * fps as f32).round() as u32;
    let n = raw / 8;
    (n * 8 + 1).clamp(25, 241)
}

/// Builds a ready-to-execute **Qwen-Image-Edit 4-Step Lightning** ComfyUI API graph (`44s → 7s`).
pub fn build_qwen_edit_4step_graph(
    source_image: &str,
    instruction: &str,
    seed: u64,
    filename_prefix: &str,
) -> Value {
    json!({
        "unet": { "class_type": "UNETLoader", "inputs": { "unet_name": "qwen_image_edit_2511_fp8mixed.safetensors", "weight_dtype": "default" } },
        "lora": { "class_type": "LoraLoaderModelOnly", "inputs": { "model": ["unet", 0], "lora_name": "Qwen-Image-Edit-2511-Lightning-4steps-V1.0-bf16.safetensors", "strength_model": 1.0 } },
        "clip": { "class_type": "CLIPLoader", "inputs": { "clip_name": "qwen_2.5_vl_7b_fp8_scaled.safetensors", "type": "qwen_image", "device": "default" } },
        "vae":  { "class_type": "VAELoader", "inputs": { "vae_name": "qwen_image_vae.safetensors" } },
        "img":  { "class_type": "LoadImage", "inputs": { "image": source_image } },
        "pos":  { "class_type": "TextEncodeQwenImageEditPlus", "inputs": { "clip": ["clip", 0], "vae": ["vae", 0], "image1": ["img", 0], "prompt": instruction } },
        "neg":  { "class_type": "ConditioningZeroOut", "inputs": { "conditioning": ["pos", 0] } },
        "lat":  { "class_type": "VAEEncode", "inputs": { "pixels": ["img", 0], "vae": ["vae", 0] } },
        "ks":   { "class_type": "KSampler", "inputs": { "model": ["lora", 0], "seed": seed, "steps": 4, "cfg": 1.0, "sampler_name": "euler", "scheduler": "simple", "positive": ["pos", 0], "negative": ["neg", 0], "latent_image": ["lat", 0], "denoise": 1.0 } },
        "dec":  { "class_type": "VAEDecode", "inputs": { "samples": ["ks", 0], "vae": ["vae", 0] } },
        "save": { "class_type": "SaveImage", "inputs": { "images": ["dec", 0], "filename_prefix": filename_prefix } }
    })
}

/// Builds a **Wan 2.2 Fun VACE 4-Step `lightx2v`** ComfyUI API graph (`440s → 59s`).
pub fn build_wan22_vace_4step_graph(
    source_image: &str,
    prompt: &str,
    width: u32,
    height: u32,
    frames: u32,
    seed: u64,
    filename_prefix: &str,
) -> Value {
    let w = round_dim(width, 16, 480);
    let h = round_dim(height, 16, 480);
    let len = ((frames.saturating_sub(1) / 4) * 4 + 1).clamp(17, 121);
    json!({
        "unet_hi": { "class_type": "UNETLoader", "inputs": { "unet_name": "wan2.2_i2v_high_noise_14B_fp8_scaled.safetensors", "weight_dtype": "default" } },
        "unet_lo": { "class_type": "UNETLoader", "inputs": { "unet_name": "wan2.2_i2v_low_noise_14B_fp8_scaled.safetensors", "weight_dtype": "default" } },
        "lora_hi": { "class_type": "LoraLoaderModelOnly", "inputs": { "model": ["unet_hi", 0], "lora_name": "wan2.2_i2v_lightx2v_4steps_lora_v1_high_noise.safetensors", "strength_model": 1.0 } },
        "lora_lo": { "class_type": "LoraLoaderModelOnly", "inputs": { "model": ["unet_lo", 0], "lora_name": "wan2.2_i2v_lightx2v_4steps_lora_v1_low_noise.safetensors", "strength_model": 1.0 } },
        "clip":    { "class_type": "CLIPLoader", "inputs": { "clip_name": "umt5_xxl_fp8_e4m3fn_scaled.safetensors", "type": "wan", "device": "default" } },
        "vae":     { "class_type": "VAELoader", "inputs": { "vae_name": "wan_2.1_vae.safetensors" } },
        "img":     { "class_type": "LoadImage", "inputs": { "image": source_image } },
        "pos":     { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": prompt } },
        "neg":     { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": "blurry, static, distorted face, flicker, low quality, artifacts" } },
        "vace":    { "class_type": "WanImageToVideo", "inputs": { "positive": ["pos", 0], "negative": ["neg", 0], "vae": ["vae", 0], "start_image": ["img", 0], "width": w, "height": h, "length": len, "batch_size": 1 } },
        "ks_hi":   { "class_type": "KSamplerAdvanced", "inputs": { "model": ["lora_hi", 0], "add_noise": "enable", "noise_seed": seed, "steps": 4, "cfg": 1.0, "sampler_name": "euler", "scheduler": "simple", "positive": ["vace", 0], "negative": ["vace", 1], "latent_image": ["vace", 2], "start_at_step": 0, "end_at_step": 2, "return_with_leftover_noise": "enable" } },
        "ks_lo":   { "class_type": "KSamplerAdvanced", "inputs": { "model": ["lora_lo", 0], "add_noise": "disable", "noise_seed": seed, "steps": 4, "cfg": 1.0, "sampler_name": "euler", "scheduler": "simple", "positive": ["vace", 0], "negative": ["vace", 1], "latent_image": ["ks_hi", 0], "start_at_step": 2, "end_at_step": 4, "return_with_leftover_noise": "disable" } },
        "dec":     { "class_type": "VAEDecode", "inputs": { "samples": ["ks_lo", 0], "vae": ["vae", 0] } },
        "vid":     { "class_type": "CreateVideo", "inputs": { "images": ["dec", 0], "fps": 16, "bit_depth": 8 } },
        "save":    { "class_type": "SaveVideo", "inputs": { "video": ["vid", 0], "filename_prefix": filename_prefix, "format": "auto", "codec": "auto" } }
    })
}

/// Composes the LTX-2.5 shot-to-shot transition prompt for two boundary frames.
pub fn compose_transition_prompt(effect_id: &str, seconds: u32) -> Result<String, String> {
    let spec = TRANSITION_EFFECTS
        .iter()
        .find(|t| t.id == effect_id)
        .ok_or_else(|| format!("Unknown transition effect: {}", effect_id))?;
    let window = if seconds > 5 {
        let lead = (seconds as f32 - 3.0) / 2.0;
        format!(
            " For the first {:.1} seconds the opening scene plays on with gentle natural motion. The transition happens between {:.1} and {:.1} seconds. For the last {:.1} seconds the end scene plays on with gentle natural motion and settles on the final frame.",
            lead, lead, lead + 3.0, lead
        )
    } else {
        String::new()
    };
    Ok(format!(
        "Use the provided start image as the first frame and the provided end image as the final frame anchor.{} {}. Camera: {}. The sound is {}. The video ends exactly on the end image.",
        window, spec.motion_path, spec.camera, spec.sound
    ))
}

/// Builds an **LTX-2.5 Shot-to-Shot Transition Morph** ComfyUI API graph with dual boundary anchors.
pub fn build_ltx_transition_graph(
    start_image: &str,
    end_image: &str,
    effect_id: &str,
    seconds: u32,
    aspect: &str,
    seed: u64,
    filename_prefix: &str,
) -> Result<Value, String> {
    let prompt = compose_transition_prompt(effect_id, seconds)?;
    let (w, h) = match aspect {
        "16:9" => (1280u32, 704u32),
        "1:1" => (960, 960),
        "4:5" => (832, 1024),
        _ => (704, 1280),
    };
    let frames = ltx_frame_count(seconds as f32, 24);
    Ok(json!({
        "unet":  { "class_type": "UNETLoader", "inputs": { "unet_name": "ltx-2.5-22b-dev-fp8.safetensors", "weight_dtype": "default" } },
        "clip":  { "class_type": "CLIPLoader", "inputs": { "clip_name": "gemma_3_12B_it_fp8_scaled.safetensors", "type": "ltxv", "device": "default" } },
        "vae":   { "class_type": "VAELoader", "inputs": { "vae_name": "ltx-2.5-video-vae.safetensors" } },
        "avae":  { "class_type": "VAELoader", "inputs": { "vae_name": "ltx-2.5-audio-vae.safetensors" } },
        "start": { "class_type": "LoadImage", "inputs": { "image": start_image } },
        "end":   { "class_type": "LoadImage", "inputs": { "image": end_image } },
        "pos":   { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": prompt } },
        "neg":   { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": "blurry, flicker, jump cut, distortion, low quality" } },
        "cond":  { "class_type": "LTXVConditioning", "inputs": { "positive": ["pos", 0], "negative": ["neg", 0], "frame_rate": 24 } },
        "lat":   { "class_type": "EmptyLTXVLatentVideo", "inputs": { "width": w, "height": h, "length": frames, "batch_size": 1 } },
        "g0":    { "class_type": "LTXVAddGuide", "inputs": { "positive": ["cond", 0], "negative": ["cond", 1], "vae": ["vae", 0], "latent": ["lat", 0], "image": ["start", 0], "frame_idx": 0, "strength": 0.7 } },
        "g1":    { "class_type": "LTXVAddGuide", "inputs": { "positive": ["g0", 0], "negative": ["g0", 1], "vae": ["vae", 0], "latent": ["g0", 2], "image": ["end", 0], "frame_idx": -1, "strength": 0.7 } },
        "alat":  { "class_type": "LTXVEmptyLatentAudio", "inputs": { "audio_vae": ["avae", 0], "frames_number": frames, "frame_rate": 24, "batch_size": 1 } },
        "noise": { "class_type": "RandomNoise", "inputs": { "noise_seed": seed } },
        "guide": { "class_type": "CFGGuider", "inputs": { "model": ["unet", 0], "positive": ["g1", 0], "negative": ["g1", 1], "cfg": 3.0 } },
        "smp":   { "class_type": "KSamplerSelect", "inputs": { "sampler_name": "euler" } },
        "sch":   { "class_type": "BasicScheduler", "inputs": { "model": ["unet", 0], "scheduler": "simple", "steps": 8, "denoise": 1.0 } },
        "av":    { "class_type": "LTXVConcatAVLatent", "inputs": { "video_latent": ["g1", 2], "audio_latent": ["alat", 0] } },
        "ks":    { "class_type": "SamplerCustomAdvanced", "inputs": { "noise": ["noise", 0], "guider": ["guide", 0], "sampler": ["smp", 0], "sigmas": ["sch", 0], "latent_image": ["av", 0] } },
        "sep":   { "class_type": "LTXVSeparateAVLatent", "inputs": { "av_latent": ["ks", 0] } },
        "crop":  { "class_type": "LTXVCropGuides", "inputs": { "positive": ["g1", 0], "negative": ["g1", 1], "latent": ["sep", 0] } },
        "dec":   { "class_type": "VAEDecode", "inputs": { "samples": ["crop", 2], "vae": ["vae", 0] } },
        "adec":  { "class_type": "LTXVAudioVAEDecode", "inputs": { "samples": ["sep", 1], "audio_vae": ["avae", 0] } },
        "vid":   { "class_type": "CreateVideo", "inputs": { "images": ["dec", 0], "audio": ["adec", 0], "fps": 24, "bit_depth": 8 } },
        "save":  { "class_type": "SaveVideo", "inputs": { "video": ["vid", 0], "filename_prefix": filename_prefix, "format": "auto", "codec": "auto" } }
    }))
}

/// Builds an upstream **`FastH3 V2 8-Step`** (`daa3e21`) ComfyUI API graph (with optional audio for Talking Avatar).
pub fn build_fasth3_v2_graph(
    source_image: &str,
    prompt: &str,
    audio_file: Option<&str>,
    aspect: &str,
    frames: u32,
    seed: u64,
    filename_prefix: &str,
) -> Value {
    let (w, h) = match aspect {
        "16:9" => (1280u32, 720u32),
        "1:1" => (960, 960),
        _ => (720, 1280),
    };
    let len = frames.clamp(49, 226);
    let mut g = json!({
        "unet": { "class_type": "UNETLoader", "inputs": { "unet_name": "fastvideo_fasth3_8step_v2_pruned_int8_convrot.safetensors", "weight_dtype": "default" } },
        "clip": { "class_type": "CLIPLoader", "inputs": { "clip_name": "umt5_xxl_fp8_e4m3fn_scaled.safetensors", "type": "wan", "device": "default" } },
        "vae":  { "class_type": "VAELoader", "inputs": { "vae_name": "minimax_h3_vae_bf16.safetensors" } },
        "img":  { "class_type": "LoadImage", "inputs": { "image": source_image } },
        "pos":  { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": prompt } },
        "neg":  { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": "blurry, flicker, deformed face, static, artifacts" } },
        "lat":  { "class_type": "EmptyH3LatentVideo", "inputs": { "width": w, "height": h, "length": len, "batch_size": 1 } },
        "ks":   { "class_type": "KSampler", "inputs": { "model": ["unet", 0], "seed": seed, "steps": 8, "cfg": 1.0, "sampler_name": "euler", "scheduler": "simple", "positive": ["pos", 0], "negative": ["neg", 0], "latent_image": ["lat", 0], "denoise": 1.0 } },
        "dec":  { "class_type": "VAEDecode", "inputs": { "samples": ["ks", 0], "vae": ["vae", 0] } },
        "vid":  { "class_type": "CreateVideo", "inputs": { "images": ["dec", 0], "fps": 24, "bit_depth": 8 } },
        "save": { "class_type": "SaveVideo", "inputs": { "video": ["vid", 0], "filename_prefix": filename_prefix, "format": "auto", "codec": "auto" } }
    });
    if let Some(aud) = audio_file.filter(|s| !s.trim().is_empty()) {
        g["aud"] = json!({ "class_type": "LoadAudio", "inputs": { "audio": aud } });
        g["vid"]["inputs"]["audio"] = json!(["aud", 0]);
        g["avatar_sync"] = json!({ "class_type": "H3AudioLipSyncConditioning", "inputs": { "positive": ["pos", 0], "audio": ["aud", 0], "reference_image": ["img", 0] } });
        g["ks"]["inputs"]["positive"] = json!(["avatar_sync", 0]);
    }
    g
}

/// Builds an upstream **`FLUX 3 Image Klein Multi-Reference Photo`** (`b94a6b3`) ComfyUI API graph
/// wiring 1–4 reference photos into `ReferenceMultiLatent` for razor-sharp character/outfit identity.
pub fn build_flux3_klein_ref_graph(
    reference_images: &[String],
    prompt: &str,
    width: u32,
    height: u32,
    seed: u64,
    filename_prefix: &str,
) -> Result<Value, String> {
    if reference_images.is_empty() {
        return Err("Provide at least 1 reference image for FLUX 3 Klein Multi-Reference".into());
    }
    let w = round_dim(width, 16, 512);
    let h = round_dim(height, 16, 512);
    let mut g = json!({
        "unet": { "class_type": "UNETLoader", "inputs": { "unet_name": "flux-3-image-klein-distilled.safetensors", "weight_dtype": "default" } },
        "clip": { "class_type": "CLIPLoader", "inputs": { "clip_name": "qwen3vl_4b_int8_convrot.safetensors", "type": "flux3", "device": "default" } },
        "vae":  { "class_type": "VAELoader", "inputs": { "vae_name": "flux2-vae.safetensors" } },
        "pos":  { "class_type": "CLIPTextEncode", "inputs": { "clip": ["clip", 0], "text": prompt } },
        "neg":  { "class_type": "ConditioningZeroOut", "inputs": { "conditioning": ["pos", 0] } },
        "ref":  { "class_type": "ReferenceMultiLatent", "inputs": { "positive": ["pos", 0], "negative": ["neg", 0], "vae": ["vae", 0], "resolution": "keep resolution" } },
        "lat":  { "class_type": "EmptySD3LatentImage", "inputs": { "width": w, "height": h, "batch_size": 1 } },
        "ks":   { "class_type": "KSampler", "inputs": { "model": ["unet", 0], "seed": seed, "steps": 16, "cfg": 1.0, "sampler_name": "euler", "scheduler": "simple", "positive": ["ref", 0], "negative": ["ref", 1], "latent_image": ["lat", 0], "denoise": 1.0 } },
        "dec":  { "class_type": "VAEDecode", "inputs": { "samples": ["ks", 0], "vae": ["vae", 0] } },
        "save": { "class_type": "SaveImage", "inputs": { "images": ["dec", 0], "filename_prefix": filename_prefix } }
    });
    for (idx, img) in reference_images.iter().take(4).enumerate() {
        let nid = format!("ref_img_{}", idx);
        g[&nid] = json!({ "class_type": "LoadImage", "inputs": { "image": img } });
        g["ref"]["inputs"][format!("images.image{}", idx)] = json!([nid, 0]);
    }
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_turbo_transition_fasth3_and_flux3_ref_graphs() {
        let g1 = build_qwen_edit_4step_graph("in.png", "relight golden hour", 42, "out/qwen");
        assert_eq!(g1["ks"]["inputs"]["steps"], 4);

        let g2 = build_wan22_vace_4step_graph("in.png", "slow dolly", 1280, 720, 81, 42, "out/wan");
        assert_eq!(g2["ks_hi"]["inputs"]["steps"], 4);
        assert_eq!(g2["vace"]["inputs"]["length"], 81);

        let tr = build_ltx_transition_graph("a.png", "b.png", "smoke", 8, "16:9", 7, "out/tr").unwrap();
        assert_eq!(tr["lat"]["inputs"]["width"], 1280);
        assert_eq!(tr["lat"]["inputs"]["height"], 704);
        assert_eq!(ltx_frame_count(10.0, 24), 241);

        let h3 = build_fasth3_v2_graph("face.png", "speaking on stage", Some("voice.wav"), "16:9", 121, 9, "out/h3");
        assert_eq!(h3["ks"]["inputs"]["steps"], 8);
        assert!(h3.get("avatar_sync").is_some());

        let f3 = build_flux3_klein_ref_graph(&["ref1.png".into(), "ref2.png".into()], "concert portrait", 1024, 1344, 12, "out/f3").unwrap();
        assert_eq!(f3["ref"]["inputs"]["images.image1"], json!(["ref_img_1", 0]));
    }
}
