//! **Pearl P7 — Multi-Character Persona Vault, Automatic Multi-Arch LoRA-Stacker &
//! In-UI `ai-toolkit` Identity LoRA Trainer Configurator.**
//!
//! Clean-Room Native Rust port of `server/persona.js` and `server/entrainement.js`.
//! Automatically chains character identity LoRAs directly behind ComfyUI diffusion loaders
//! (`UNETLoader`, `UnetLoaderGGUF`, `CheckpointLoaderSimple`) based on model architecture
//! (`krea`, `klein`, `flux3`, `video`) — zero manual node wiring required.

use crate::security;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LoraEntry {
    pub name: String,
    #[serde(default = "default_strength")]
    pub strength: f32,
}

fn default_strength() -> f32 {
    1.0
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Persona {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub trigger: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub preamble: String,
    #[serde(default)]
    pub loras: Vec<LoraEntry>,
    #[serde(default, rename = "lorasKlein")]
    pub loras_klein: Vec<LoraEntry>,
    #[serde(default, rename = "lorasFlux3")]
    pub loras_flux3: Vec<LoraEntry>,
    #[serde(default, rename = "videoLoras")]
    pub video_loras: Vec<LoraEntry>,
    #[serde(default)]
    pub voice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PersonaVault {
    pub active: Option<String>,
    #[serde(default)]
    pub personas: Vec<Persona>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LoraArch {
    Krea,
    Klein,
    Flux3,
    Video,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingEngineInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub arch: &'static str,
    pub default_model: &'static str,
    pub sec_per_step: f32,
    pub prep_seconds: u32,
    pub quantize_unet: bool,
}

pub const TRAINING_ENGINES: &[TrainingEngineInfo] = &[
    TrainingEngineInfo {
        id: "klein",
        label: "FLUX.2 Klein 9B",
        arch: "flux2_klein_9b",
        default_model: "black-forest-labs/FLUX.2-klein-base-9B",
        sec_per_step: 1.5,
        prep_seconds: 180,
        quantize_unet: true,
    },
    TrainingEngineInfo {
        id: "krea",
        label: "Krea 2 Raw BF16",
        arch: "krea2",
        default_model: "diffusion_models/_krea2/krea2_raw_bf16.safetensors",
        sec_per_step: 2.7,
        prep_seconds: 240,
        quantize_unet: true,
    },
    TrainingEngineInfo {
        id: "flux3",
        label: "FLUX 3 Image Klein 5.6B",
        arch: "flux3",
        default_model: "black-forest-labs/flux-3-image-klein-base",
        sec_per_step: 2.0,
        prep_seconds: 300,
        quantize_unet: false,
    },
];

impl PersonaVault {
    /// Loads a persona vault from disk (supports both multi-persona and legacy single-persona JSON).
    pub fn load(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        let Ok(val) = serde_json::from_str::<Value>(&raw) else {
            return Self::default();
        };
        if val.get("personas").and_then(|v| v.as_array()).is_some() {
            serde_json::from_value(val).unwrap_or_default()
        } else if val.as_object().map(|o| !o.is_empty()).unwrap_or(false) {
            if let Ok(mut single) = serde_json::from_value::<Persona>(val) {
                if single.id.is_empty() {
                    single.id = security::sanitize_slug(&single.name);
                    if single.id.is_empty() {
                        single.id = "default".into();
                    }
                }
                let id = single.id.clone();
                Self {
                    active: Some(id),
                    personas: vec![single],
                }
            } else {
                Self::default()
            }
        } else {
            Self::default()
        }
    }

    /// Atomic save via `.tmp` file + rename so concurrent jobs never read a half-written JSON.
    pub fn save_atomic(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        let serialized = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&tmp, format!("{}\n", serialized)).map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Returns the active persona (or first available).
    pub fn active_persona(&self) -> Option<&Persona> {
        if let Some(ref id) = self.active {
            if let Some(found) = self.personas.iter().find(|p| p.id == *id) {
                return Some(found);
            }
        }
        self.personas.first()
    }

    /// Upserts a persona by sanitized slug ID.
    pub fn upsert(&mut self, mut p: Persona) -> Persona {
        let slug = security::sanitize_slug(if p.id.is_empty() { &p.name } else { &p.id });
        p.id = if slug.is_empty() { "persona".into() } else { slug };
        // Sanitize LoRA filenames against path traversal.
        let clean = |v: Vec<LoraEntry>| -> Vec<LoraEntry> {
            v.into_iter()
                .filter(|l| !l.name.trim().is_empty() && !l.name.contains(".."))
                .map(|l| LoraEntry {
                    name: l.name.trim().to_string(),
                    strength: l.strength.clamp(-2.0, 2.5),
                })
                .collect()
        };
        p.loras = clean(p.loras);
        p.loras_klein = clean(p.loras_klein);
        p.loras_flux3 = clean(p.loras_flux3);
        p.video_loras = clean(p.video_loras);

        if let Some(existing) = self.personas.iter_mut().find(|x| x.id == p.id) {
            *existing = p.clone();
        } else {
            self.personas.push(p.clone());
        }
        if self.active.is_none() {
            self.active = Some(p.id.clone());
        }
        p
    }
}

impl Persona {
    /// Selects the right LoRA stack for a target engine architecture.
    pub fn loras_for_arch(&self, arch: LoraArch) -> &[LoraEntry] {
        match arch {
            LoraArch::Krea => &self.loras,
            LoraArch::Klein => &self.loras_klein,
            LoraArch::Flux3 => &self.loras_flux3,
            LoraArch::Video => &self.video_loras,
        }
    }

    /// Prepends the character's trigger word and preamble cleanly if not already present.
    pub fn decorate_prompt(&self, prompt: &str) -> String {
        let mut prefix = Vec::new();
        let low = prompt.to_ascii_lowercase();
        if !self.trigger.trim().is_empty() && !low.contains(&self.trigger.trim().to_ascii_lowercase()) {
            prefix.push(self.trigger.trim().to_string());
        }
        if !self.preamble.trim().is_empty() && !low.contains(&self.preamble.trim().to_ascii_lowercase()) {
            prefix.push(self.preamble.trim().to_string());
        }
        if prefix.is_empty() {
            prompt.to_string()
        } else {
            format!("{}, {}", prefix.join(", "), prompt.trim())
        }
    }
}

/// **Automatic Persona LoRA Stacker**: chains every [`LoraEntry`] directly behind the first
/// diffusion model loader (`UNETLoader`, `UnetLoaderGGUF`, or `CheckpointLoaderSimple`) in a
/// ComfyUI API graph, rewiring all downstream consumers (`["loader_id", 0]` → `["last_lora_id", 0]`).
pub fn inject_lora_stack(graph: &Value, loras: &[LoraEntry]) -> (Value, usize) {
    if loras.is_empty() {
        return (graph.clone(), 0);
    }
    let mut out = graph.clone();
    let Some(map) = out.as_object_mut() else {
        return (out, 0);
    };

    // Find primary diffusion model loader node ID.
    let loader_id = map
        .iter()
        .find(|(_, v)| {
            matches!(
                v.get("class_type").and_then(|c| c.as_str()),
                Some("UNETLoader" | "UnetLoaderGGUF" | "CheckpointLoaderSimple")
            )
        })
        .map(|(k, _)| k.clone());

    let Some(root_id) = loader_id else {
        return (out, 0);
    };

    let mut prev_node = root_id.clone();
    let mut injected_ids = Vec::new();
    for (idx, entry) in loras.iter().enumerate() {
        if entry.name.trim().is_empty() || entry.name.contains("..") {
            continue;
        }
        let nid = format!("persona_lora_{}", idx);
        let node = json!({
            "class_type": "LoraLoaderModelOnly",
            "inputs": {
                "model": [prev_node, 0],
                "lora_name": entry.name,
                "strength_model": entry.strength
            }
        });
        map.insert(nid.clone(), node);
        prev_node = nid.clone();
        injected_ids.push(nid);
    }

    if injected_ids.is_empty() {
        return (out, 0);
    }

    let final_lora_id = prev_node;
    let first_injected = injected_ids[0].clone();

    // Rewire every node (except our first injected LoRA node) that referenced `[root_id, 0]`.
    for (nid, node) in map.iter_mut() {
        if *nid == first_injected {
            continue;
        }
        if let Some(inputs) = node.get_mut("inputs").and_then(|v| v.as_object_mut()) {
            for val in inputs.values_mut() {
                if let Some(arr) = val.as_array() {
                    if arr.len() == 2 && arr[0].as_str() == Some(root_id.as_str()) && arr[1].as_u64() == Some(0) {
                        *val = json!([final_lora_id, 0]);
                    }
                }
            }
        }
    }

    (out, injected_ids.len())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrainingJobPlan {
    pub id: String,
    pub engine: String,
    pub trigger_word: String,
    pub steps: u32,
    pub estimated_seconds: u32,
    pub dataset_dir: PathBuf,
    pub output_dir: PathBuf,
    pub config_yaml: String,
}

/// Estimates `ai-toolkit` LoRA training duration in seconds.
pub fn estimate_training_seconds(engine: &str, steps: u32) -> u32 {
    let info = TRAINING_ENGINES
        .iter()
        .find(|e| e.id == engine)
        .unwrap_or(&TRAINING_ENGINES[0]);
    (steps as f32 * info.sec_per_step).round() as u32 + info.prep_seconds
}

/// Generates a clean, ready-to-run `ai-toolkit` YAML training configuration (`klein`, `krea`, or `flux3`).
pub fn build_training_plan(
    job_id: &str,
    engine: &str,
    trigger_word: &str,
    steps: u32,
    work_root: &Path,
    model_path_override: Option<&str>,
) -> Result<TrainingJobPlan, String> {
    let safe_id = security::sanitize_slug(job_id);
    if safe_id.is_empty() {
        return Err("Invalid training job ID".into());
    }
    let trigger = security::sanitize_slug(trigger_word);
    if trigger.is_empty() {
        return Err("Trigger word is required".into());
    }
    let info = TRAINING_ENGINES
        .iter()
        .find(|e| e.id == engine)
        .ok_or_else(|| format!("Unsupported training engine: {}", engine))?;
    let clamped_steps = steps.clamp(200, 4000);
    let root = work_root.join(&safe_id);
    let dataset_dir = root.join("images");
    let output_dir = root.join("output");
    let model_ref = model_path_override
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(info.default_model);
    let q_line = if info.quantize_unet {
        "qtype: qfloat8"
    } else {
        "qtype_te: qfloat8"
    };

    let config_yaml = format!(
        "job: extension\n\
config:\n\
  name: \"{id}\"\n\
  process:\n\
    - type: 'sd_trainer'\n\
      training_folder: \"{out}\"\n\
      device: cuda:0\n\
      trigger_word: \"{trigger}\"\n\
      network: {{ type: \"lora\", linear: 32, linear_alpha: 32 }}\n\
      save: {{ dtype: float16, save_every: {steps}, max_step_saves_to_keep: 1, push_to_hub: false }}\n\
      datasets:\n\
        - folder_path: \"{ds}\"\n\
          caption_ext: \"txt\"\n\
          caption_dropout_rate: 0.05\n\
          cache_latents_to_disk: true\n\
          resolution: [ 512, 768, 1024 ]\n\
      train:\n\
        batch_size: 1\n\
        steps: {steps}\n\
        gradient_accumulation_steps: 1\n\
        train_unet: true\n\
        train_text_encoder: false\n\
        gradient_checkpointing: true\n\
        noise_scheduler: \"flowmatch\"\n\
        timestep_type: weighted\n\
        optimizer: \"adamw8bit\"\n\
        lr: 1e-4\n\
        dtype: bf16\n\
      model:\n\
        arch: {arch}\n\
        name_or_path: \"{model}\"\n\
        quantize: {quant}\n\
        quantize_te: true\n\
        {qline}\n",
        id = safe_id,
        out = output_dir.display(),
        trigger = trigger,
        steps = clamped_steps,
        ds = dataset_dir.display(),
        arch = info.arch,
        model = model_ref,
        quant = info.quantize_unet,
        qline = q_line
    );

    Ok(TrainingJobPlan {
        id: safe_id,
        engine: info.id.to_string(),
        trigger_word: trigger,
        steps: clamped_steps,
        estimated_seconds: estimate_training_seconds(info.id, clamped_steps),
        dataset_dir,
        output_dir,
        config_yaml,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injects_persona_lora_chain_cleanly() {
        let g = json!({
            "unet": { "class_type": "UNETLoader", "inputs": { "unet_name": "flux-2-klein-9b-fp8.safetensors" } },
            "ks":   { "class_type": "KSampler", "inputs": { "model": ["unet", 0], "steps": 4 } }
        });
        let stack = vec![
            LoraEntry { name: "hero_id.safetensors".into(), strength: 0.95 },
            LoraEntry { name: "club_style.safetensors".into(), strength: 0.6 },
        ];
        let (out, count) = inject_lora_stack(&g, &stack);
        assert_eq!(count, 2);
        assert_eq!(out["persona_lora_0"]["inputs"]["model"], json!(["unet", 0]));
        assert_eq!(out["persona_lora_1"]["inputs"]["model"], json!(["persona_lora_0", 0]));
        assert_eq!(out["ks"]["inputs"]["model"], json!(["persona_lora_1", 0]));
    }

    #[test]
    fn builds_ai_toolkit_training_yaml() {
        let plan = build_training_plan("Hero V1", "klein", "hero_tok", 1000, Path::new("/tmp/train"), None).unwrap();
        assert_eq!(plan.id, "hero_v1");
        assert!(plan.config_yaml.contains("arch: flux2_klein_9b"));
        assert!(plan.config_yaml.contains("steps: 1000"));
        assert_eq!(plan.estimated_seconds, 1680);
    }
}
