#![forbid(unsafe_code)]
#![recursion_limit = "256"]
//! # NALA-CreatorOS-Studio-rs
//!
//! 100% Native Safe Rust AI Cinema, ComfyUI Turbo-Recipe, Adaptive VRAM-Swapper,
//! Zero-Python Auto-Clip-QA, Camera Director & MCP Engine.
//!
//! Designed both as a standalone single-binary workstation and as a drop-in
//! library scaffold (`nala_creatoros_studio_rs`) for `NALA-CineSync-Studio v4.2.0`.
//!
//! ## Included Software Pearls (`P1`–`P8`)
//! - `cinema` (`P1`): *"Direct, Don't Prompt"* Shot-Card Director, 56 Curated Looks, 10 Relight & 25 Camera/FX Presets.
//! - `clip_qa` (`P2`): Zero-Python Native Rust + FFmpeg Clip-QA (`blackdetect`/`freezedetect`/`blur`/jump/loop-SSIM), 1× Auto-Retake & Shot-Cut Splitter.
//! - `turbo` (`P3`): 4-Step Lightning / `lightx2v` Turbo Recipes, LTX-2.5 Single-Tile, 9 Morph Transitions & 7 IC-LoRA Video Effects.
//! - `vram` (`P4`): Adaptive `24 / 16 / 12 / 8 GB` VRAM-Tier Model Swapper (`UNETLoader`↔`UnetLoaderGGUF`, 8 GB 480p Wan downscale).
//! - `director` (`P5` & `P6`): 3-Shot Coverage Planner, Re-Shoot Angle / 3D Trajectory, Next-Shot Chainer, Clean-Plate & Ripple Video-Element Swap.
//! - `persona` (`P7`): Multi-Character Persona Vault, Automatic Multi-Arch LoRA-Stacker & `ai-toolkit` LoRA Trainer Configurator.
//! - `workflows` (`P8`): *"Nothing is a Black Box"* ComfyUI Editor→API Converter, Workflow/`.pilotage.json` Store & `SeedVR2` HD Restoration Pipeline.
//! - `security`: `sHeriFF` 5-Layer Shield (`SEC-01`..`SEC-05`) with zero third-party censorship or real-person upload locks.

pub mod cinema;
pub mod clip_qa;
pub mod comfy;
pub mod director;
pub mod mcp;
pub mod net;
pub mod persona;
pub mod security;
pub mod server;
pub mod turbo;
pub mod vram;
pub mod workflows;

/// Single Source of Truth release version from repository root `VERSION`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Embedded `VERSION` file text for Version-SSOT verification.
pub const VERSION_FILE: &str = include_str!("../VERSION");

/// Verifies Version-SSOT consistency between `Cargo.toml` and `VERSION`.
pub fn version_ssot_ok() -> bool {
    VERSION_FILE.trim() == VERSION
}
