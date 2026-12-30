//! **Pearl P4 — Adaptive `24 / 16 / 12 / 8 GB` VRAM-Tier Model Swapper (`allege`-principle).**
//!
//! Clean-Room Native Rust port of `server/allege.js`, powered by the embedded `data/modeles.json`
//! manifest (99 verified open-weights models). Before submitting any ComfyUI API graph, inspects
//! the active VRAM profile (explicit override, `CREATOROS_VRAM` env, or live `/system_stats`) and
//! swaps heavy FP16/FP8 loaders for fitting GGUF/4B variants — preventing CUDA Out-of-Memory crashes.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const MODELS_MANIFEST_JSON: &str = include_str!("../data/modeles.json");

/// Supported VRAM tiers from largest to smallest (in GiB).
pub const VRAM_PROFILES: &[u32] = &[24, 16, 12, 8];

/// Hardware accelerator family (upstream `fe69290`: Metal / ROCm / CUDA awareness).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GpuBackend {
    Cuda,
    AppleMetal,
    AmdRocm,
    Cpu,
}

impl GpuBackend {
    /// Detects the active accelerator family from a ComfyUI `/system_stats` device name
    /// (falling back to the host platform when offline).
    pub fn detect(device_name: Option<&str>) -> Self {
        if let Some(name) = device_name {
            let low = name.to_ascii_lowercase();
            if low.contains("nvidia") || low.contains("cuda") || low.contains("rtx") || low.contains("gtx") {
                return Self::Cuda;
            }
            if low.contains("mps") || low.contains("metal") || low.contains("apple") {
                return Self::AppleMetal;
            }
            if low.contains("amd") || low.contains("radeon") || low.contains("rocm") || low.contains("gfx") {
                return Self::AmdRocm;
            }
        }
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            Self::AppleMetal
        } else {
            Self::Cuda
        }
    }
}

/// Maximum long side for Wan 2.2 on an 8 GB card (480p fits comfortably; 720p fits at 12 GB+).
const WAN_MAX_SIDE_8GB: f64 = 832.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LightVariantSpec {
    pub pour: u32,
    pub fichier: String,
    pub chargeur: String,
    pub suit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelSwapEntry {
    pub original: String,
    pub fits_profile: u32,
    pub variants: Vec<LightVariantSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapRecord {
    pub from: String,
    pub to: String,
    pub loader_changed_to: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DowngradeResult {
    pub profile_gb: u32,
    pub graph: Value,
    pub swaps: Vec<SwapRecord>,
}

#[derive(Debug, Deserialize)]
struct RawManifest {
    #[serde(default)]
    modeles: Vec<RawModel>,
}

#[derive(Debug, Deserialize)]
struct RawModel {
    #[serde(default)]
    chemin: String,
    #[serde(default)]
    tient: Option<u32>,
    #[serde(default)]
    leger: Option<RawLeger>,
}

#[derive(Debug, Deserialize)]
struct RawLeger {
    remplace: String,
    pour: u32,
    chargeur: String,
    #[serde(default)]
    suit: Option<String>,
}

/// Maps raw GPU VRAM bytes to the largest supported tier (`24`, `16`, `12`, or `8`).
pub fn profile_from_bytes(vram_bytes: u64) -> u32 {
    profile_from_bytes_for_backend(vram_bytes, GpuBackend::Cuda)
}

/// Maps GPU/Unified memory bytes to a VRAM tier, applying upstream `fe69290`'s
/// **55 % Apple Silicon Unified-Memory rule** on Metal (e.g., 16 GB Mac -> 8 GB tier, 36 GB -> 16 GB, 64+ GB -> 24 GB).
pub fn profile_from_bytes_for_backend(memory_bytes: u64, backend: GpuBackend) -> u32 {
    if memory_bytes == 0 {
        return 24;
    }
    let raw_gb = memory_bytes as f64 / (1024.0 * 1024.0 * 1024.0);
    let effective_gb = match backend {
        GpuBackend::AppleMetal => raw_gb * 0.55,
        _ => raw_gb,
    };
    if effective_gb >= 22.0 {
        24
    } else if effective_gb >= 14.0 {
        16
    } else if effective_gb >= 10.0 {
        12
    } else {
        8
    }
}

/// Replaces CUDA-only `*_int8_convrot*.safetensors` weights with Metal/ROCm-safe BF16/FP8 variants (`fe69290`).
pub fn rewrite_non_cuda_weights(graph: &mut Value, backend: GpuBackend) -> Vec<SwapRecord> {
    let mut swaps = Vec::new();
    if matches!(backend, GpuBackend::Cuda) {
        return swaps;
    }
    let Some(obj) = graph.as_object_mut() else {
        return swaps;
    };
    for node in obj.values_mut() {
        let Some(inputs) = node.get_mut("inputs").and_then(|v| v.as_object_mut()) else {
            continue;
        };
        for key in ["unet_name", "clip_name", "model"] {
            let Some(cur) = inputs.get(key).and_then(|v| v.as_str()).map(|s| s.to_string()) else {
                continue;
            };
            if !cur.contains("int8_convrot") {
                continue;
            }
            let replacement = if cur.contains("qwen3vl_4b") {
                "qwen3vl_4b_bf16.safetensors".to_string()
            } else if cur.contains("fasth3") {
                "fastvideo_fasth3_8step_v2_bf16.safetensors".to_string()
            } else {
                cur.replace("_int8_convrot", "_bf16")
            };
            inputs.insert(key.to_string(), Value::String(replacement.clone()));
            swaps.push(SwapRecord {
                from: cur,
                to: replacement,
                loader_changed_to: Some(format!("{:?}_bf16_fallback", backend)),
            });
        }
    }
    swaps
}

/// Downgrades a graph for BOTH VRAM tier AND non-CUDA accelerator compatibility (`Metal` / `ROCm`).
pub fn downgrade_graph_for_backend(
    graph: &Value,
    profile_gb: u32,
    backend: GpuBackend,
    installed_by_loader: Option<&HashMap<String, HashSet<String>>>,
) -> DowngradeResult {
    let mut res = downgrade_graph(graph, profile_gb, installed_by_loader);
    let non_cuda_swaps = rewrite_non_cuda_weights(&mut res.graph, backend);
    res.swaps.extend(non_cuda_swaps);
    res
}

/// Resolves active VRAM profile from optional job override -> `CREATOROS_VRAM` env -> detected bytes.
pub fn resolve_profile(job_override: Option<u32>, detected_bytes: u64) -> (u32, &'static str) {
    if let Some(p) = job_override.filter(|p| VRAM_PROFILES.contains(p)) {
        return (p, "job");
    }
    if let Ok(raw) = std::env::var("CREATOROS_VRAM") {
        if let Ok(p) = raw.trim().parse::<u32>() {
            if VRAM_PROFILES.contains(&p) {
                return (p, "CREATOROS_VRAM");
            }
        }
    }
    (profile_from_bytes(detected_bytes), "gpu")
}

/// Loads and indexes all verified VRAM downgrade rules from `data/modeles.json`.
pub fn swap_manifest() -> &'static HashMap<String, ModelSwapEntry> {
    static CACHE: OnceLock<HashMap<String, ModelSwapEntry>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let parsed: RawManifest = serde_json::from_str(MODELS_MANIFEST_JSON).unwrap_or(RawManifest { modeles: vec![] });
        let mut orig_fits: HashMap<String, u32> = HashMap::new();
        for m in &parsed.modeles {
            let fname = m.chemin.rsplit('/').next().unwrap_or(&m.chemin).to_string();
            if let Some(t) = m.tient {
                orig_fits.insert(fname, t);
            }
        }
        let mut map: HashMap<String, ModelSwapEntry> = HashMap::new();
        for m in parsed.modeles {
            let Some(leg) = m.leger else { continue };
            let fichier = m.chemin.rsplit('/').next().unwrap_or(&m.chemin).to_string();
            let fits = orig_fits.get(&leg.remplace).copied().unwrap_or(24);
            let entry = map.entry(leg.remplace.clone()).or_insert_with(|| ModelSwapEntry {
                original: leg.remplace.clone(),
                fits_profile: fits,
                variants: Vec::new(),
            });
            entry.variants.push(LightVariantSpec {
                pour: leg.pour,
                fichier,
                chargeur: leg.chargeur,
                suit: leg.suit,
            });
        }
        map
    })
}

fn loader_input_key(class_type: &str) -> Option<&'static str> {
    match class_type {
        "UNETLoader" | "UnetLoaderGGUF" => Some("unet_name"),
        "CLIPLoader" | "CLIPLoaderGGUF" => Some("clip_name"),
        _ => None,
    }
}

/// Downgrades heavy model loaders in a ComfyUI API-format graph for `profile_gb`.
///
/// If `installed_by_loader` is `Some`, only variants confirmed installed on ComfyUI are chosen;
/// if `None` (simulation / offline planning), all manifest variants are eligible.
pub fn downgrade_graph(
    graph: &Value,
    profile_gb: u32,
    installed_by_loader: Option<&HashMap<String, HashSet<String>>>,
) -> DowngradeResult {
    let mut out = graph.clone();
    let mut swaps = Vec::new();
    if profile_gb >= 24 {
        return DowngradeResult {
            profile_gb,
            graph: out,
            swaps,
        };
    }

    let Some(obj) = out.as_object_mut() else {
        return DowngradeResult {
            profile_gb,
            graph: out,
            swaps,
        };
    };

    // Process diffusion models BEFORE CLIP encoders (`suit` dependencies depend on chosen UNET).
    let mut node_keys: Vec<(u8, String)> = obj
        .iter()
        .filter_map(|(k, v)| {
            let ct = v.get("class_type")?.as_str()?;
            loader_input_key(ct)?;
            let rank = if ct.starts_with("CLIP") { 1 } else { 0 };
            Some((rank, k.clone()))
        })
        .collect();
    node_keys.sort();

    let manifest = swap_manifest();
    let mut chosen_files: HashSet<String> = HashSet::new();

    for (_, node_id) in node_keys {
        let Some(node) = obj.get_mut(&node_id) else { continue };
        let class_type = node
            .get("class_type")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let Some(input_key) = loader_input_key(&class_type) else { continue };
        let current_name = match node
            .get("inputs")
            .and_then(|i| i.get(input_key))
            .and_then(|v| v.as_str())
        {
            Some(s) => s.to_string(),
            None => continue,
        };
        let basename = current_name.rsplit('/').next().unwrap_or(&current_name);
        let Some(entry) = manifest.get(basename) else { continue };
        if profile_gb >= entry.fits_profile {
            continue;
        }

        // Prefer highest-fidelity variant that fits <= profile_gb, else lightest available.
        let mut fitting: Vec<&LightVariantSpec> = entry
            .variants
            .iter()
            .filter(|v| v.pour <= profile_gb)
            .collect();
        fitting.sort_by(|a, b| b.pour.cmp(&a.pour));
        let ordered: Vec<&LightVariantSpec> = if !fitting.is_empty() {
            fitting
        } else {
            let mut all: Vec<&LightVariantSpec> = entry.variants.iter().collect();
            all.sort_by(|a, b| a.pour.cmp(&b.pour));
            all
        };

        let mut picked: Option<&LightVariantSpec> = None;
        for v in ordered {
            if let Some(ref req) = v.suit {
                if !chosen_files.contains(req) {
                    continue;
                }
            }
            if let Some(inst) = installed_by_loader {
                let has = inst
                    .get(&v.chargeur)
                    .map(|set| set.contains(&v.fichier))
                    .unwrap_or(false);
                if !has {
                    continue;
                }
            }
            picked = Some(v);
            break;
        }

        let Some(variant) = picked else { continue };
        chosen_files.insert(variant.fichier.clone());

        let loader_changed = if variant.chargeur == class_type {
            if let Some(inp) = node.get_mut("inputs").and_then(|v| v.as_object_mut()) {
                inp.insert(input_key.to_string(), Value::String(variant.fichier.clone()));
            }
            None
        } else if variant.chargeur == "UnetLoaderGGUF" {
            node["class_type"] = Value::String("UnetLoaderGGUF".into());
            node["inputs"] = serde_json::json!({ "unet_name": variant.fichier });
            Some("UnetLoaderGGUF".to_string())
        } else if variant.chargeur == "CLIPLoaderGGUF" {
            let clip_type = node
                .get("inputs")
                .and_then(|i| i.get("type"))
                .cloned()
                .unwrap_or_else(|| Value::String("flux".into()));
            node["class_type"] = Value::String("CLIPLoaderGGUF".into());
            node["inputs"] = serde_json::json!({ "clip_name": variant.fichier, "type": clip_type });
            Some("CLIPLoaderGGUF".to_string())
        } else {
            None
        };

        swaps.push(SwapRecord {
            from: current_name,
            to: variant.fichier.clone(),
            loader_changed_to: loader_changed,
        });
    }

    // On 8 GB VRAM with Wan 2.2 GGUF: clamp video long side to 832px (480p, multiple of 16).
    let uses_wan_gguf = swaps
        .iter()
        .any(|s| s.to.starts_with("Wan2.2-") && s.to.ends_with(".gguf"));
    if profile_gb <= 8 && uses_wan_gguf {
        for node in obj.values_mut() {
            let ct = node.get("class_type").and_then(|v| v.as_str()).unwrap_or("");
            if !ct.starts_with("Wan") || !ct.ends_with("ToVideo") {
                continue;
            }
            let Some(inp) = node.get_mut("inputs").and_then(|v| v.as_object_mut()) else {
                continue;
            };
            let (Some(w), Some(h)) = (
                inp.get("width").and_then(|v| v.as_f64()),
                inp.get("height").and_then(|v| v.as_f64()),
            ) else {
                continue;
            };
            let scale = WAN_MAX_SIDE_8GB / w.max(h);
            if scale >= 1.0 {
                continue;
            }
            let nw = ((w * scale / 16.0).round() as u32).max(1) * 16;
            let nh = ((h * scale / 16.0).round() as u32).max(1) * 16;
            inp.insert("width".into(), Value::from(nw));
            inp.insert("height".into(), Value::from(nh));
            swaps.push(SwapRecord {
                from: format!("{}x{}", w as u32, h as u32),
                to: format!("{}x{}", nw, nh),
                loader_changed_to: Some("8GB_480p_clamp".into()),
            });
        }
    }

    DowngradeResult {
        profile_gb,
        graph: out,
        swaps,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn downgrades_wan_fp8_to_gguf_and_480p_on_8gb() {
        assert_eq!(profile_from_bytes(24 * 1024 * 1024 * 1024), 24);
        assert_eq!(profile_from_bytes(16 * 1024 * 1024 * 1024), 16);
        assert_eq!(profile_from_bytes(12 * 1024 * 1024 * 1024), 12);
        assert_eq!(profile_from_bytes(8 * 1024 * 1024 * 1024), 8);

        let graph = serde_json::json!({
            "1": { "class_type": "UNETLoader", "inputs": { "unet_name": "wan2.2_i2v_high_noise_14B_fp8_scaled.safetensors" } },
            "2": { "class_type": "WanImageToVideo", "inputs": { "width": 1280, "height": 720, "length": 81 } }
        });
        let res = downgrade_graph(&graph, 8, None);
        assert_eq!(res.graph["1"]["class_type"], "UnetLoaderGGUF");
        assert_eq!(res.graph["1"]["inputs"]["unet_name"], "Wan2.2-I2V-A14B-HighNoise-Q4_K_S.gguf");
        assert_eq!(res.graph["2"]["inputs"]["width"], 832);
        assert_eq!(res.graph["2"]["inputs"]["height"], 464);
    }

    #[test]
    fn downgrades_flux_klein_9b_and_qwen_clip_on_12gb() {
        let graph = serde_json::json!({
            "u": { "class_type": "UNETLoader", "inputs": { "unet_name": "flux-2-klein-9b-fp8.safetensors" } },
            "c": { "class_type": "CLIPLoader", "inputs": { "clip_name": "qwen_3_8b_fp8mixed.safetensors", "type": "flux2" } }
        });
        let res = downgrade_graph(&graph, 12, None);
        assert_eq!(res.graph["u"]["inputs"]["unet_name"], "flux-2-klein-4b.safetensors");
        assert_eq!(res.graph["c"]["inputs"]["clip_name"], "qwen_3_4b.safetensors");
    }

    #[test]
    fn applies_apple_metal_55pct_unified_rule_and_non_cuda_int8_swap() {
        let gb = 1024u64 * 1024 * 1024;
        // 16 GB Mac -> 8.8 GB effective -> 8 GB tier; 36 GB -> 19.8 -> 16 GB tier; 64 GB -> 35.2 -> 24 GB tier
        assert_eq!(profile_from_bytes_for_backend(16 * gb, GpuBackend::AppleMetal), 8);
        assert_eq!(profile_from_bytes_for_backend(36 * gb, GpuBackend::AppleMetal), 16);
        assert_eq!(profile_from_bytes_for_backend(64 * gb, GpuBackend::AppleMetal), 24);

        let g = serde_json::json!({
            "c": { "class_type": "CLIPLoader", "inputs": { "clip_name": "qwen3vl_4b_int8_convrot.safetensors", "type": "flux3" } },
            "h3": { "class_type": "UNETLoader", "inputs": { "unet_name": "fastvideo_fasth3_8step_v2_pruned_int8_convrot.safetensors" } }
        });
        let res = downgrade_graph_for_backend(&g, 24, GpuBackend::AppleMetal, None);
        assert_eq!(res.graph["c"]["inputs"]["clip_name"], "qwen3vl_4b_bf16.safetensors");
        assert_eq!(res.graph["h3"]["inputs"]["unet_name"], "fastvideo_fasth3_8step_v2_bf16.safetensors");
        assert_eq!(res.swaps.len(), 2);
    }
}
