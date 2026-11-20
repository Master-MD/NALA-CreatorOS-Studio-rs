# 🎬 NALA-CreatorOS-Studio-rs

**100 % Native Safe Rust (`#![forbid(unsafe_code)]`) AI Cinema, ComfyUI Turbo-Recipe, Adaptive VRAM-Swapper, Zero-Python Auto-Clip-QA, Camera Director & MCP Engine.**

Clean-room Native Rust rebuild of the open-source creative core of [`thePloggy/CreatorOS-Studio`](https://github.com/thePloggy/CreatorOS-Studio) (`Apache-2.0`), architected simultaneously as:
1. **Standalone Single-Binary Studio & MCP Server** (`nala-creatoros-studio-rs`, `0` Python, `0` Node.js, only `serde` + `serde_json`), and
2. **Direct Cargo Library Crate (`nala_creatoros_studio_rs`)** — the ready-to-wire Rust scaffold for **`NALA-CineSync-Studio v4.2.0`**.

---

## Architecture & Included Software Pearls (`P1`–`P8`)

| Pearl | Rust Module | Capability |
| :--- | :--- | :--- |
| **P1** | `src/cinema.rs` | **"Direct, Don't Prompt"** Cinema Shot-Card Director (7 camera bodies, 4 optics, 6 focal lengths, 4 apertures, 9 framings, 9 lights + 4-light sweep, 6 film stocks, 8 moods, 7 color grades, 35 perceptual named colors), **56 Curated Studio Looks** (`data/looks.json`), **10 Relight Setups** & **18 One-Click Camera/FX Presets**. |
| **P2** | `src/clip_qa.rs` | **Zero-Python Auto-Clip-QA & 1× Auto-Retake** via native Rust + `ffmpeg` (`blackdetect`, `freezedetect`, 64×112 grayscale mid-shot jump detection, edge-energy blur analysis, loop-seam `ssim`) + **Shot-Cut Splitter**. |
| **P3** | `src/turbo.rs` | **4-Step / 8-Step Turbo ComfyUI Graph Builders:** `Qwen-Image-Edit 4-Step Lightning` (`44s → 7s`), `Wan 2.2 Fun VACE 4-Step lightx2v` (`440s → 59s`), `LTX-2.5 Single-Tile 10s`, **9 Shot-to-Shot Morph Transitions** & **7 Lightricks IC-LoRA Effects**. |
| **P4** | `src/vram.rs` | **Adaptive `24 / 16 / 12 / 8 GB` VRAM-Tier Swapper** backed by `data/modeles.json` (99 models): automatically rewrites `UNETLoader`/`CLIPLoader` → `UnetLoaderGGUF`/`CLIPLoaderGGUF` and clamps Wan 2.2 to `480p` (`832px`) on 8 GB GPUs. |
| **P5** | `src/director.rs` | **3-Shot Coverage Planner** (`Wide 24mm + Medium ¾ 50mm + Close-Up 85mm`), **Re-Shoot Angle / 3D Trajectory** (`LTX-2.3 CrossView-Warp v2`) & **Next-Shot** last-frame chainer. |
| **P6** | `src/director.rs` | **Ripple ("Paint-a-Plate") Video Element Swap:** SAM3 tracking + Frame-1 edit + `LTX25_Ripple_v11` temporal propagation + union-matte paste-back with audio preservation. |
| **P7** | `src/persona.rs` | **Multi-Character Persona Vault** (atomic `.tmp`+rename JSON), **Automatic Multi-Arch LoRA Stacker** (`Krea` / `Klein` / `FLUX 3` / `Video`) & **`ai-toolkit` Identity LoRA Trainer** YAML/dataset planner. |
| **P8** | `src/workflows.rs` | **"Nothing is a Black Box"** ComfyUI Editor→API Converter (`nodes`, `links`, `Reroute`, `PrimitiveNode`, muted/bypassed modes, `COMFY_DYNAMICCOMBO_V3`, missing-input validator), Bundled Workflow Store (`workflows/*.json`), Sidecar Persistence & **`SeedVR2` HD Restoration Pipeline** (photo/video + 2-pass `vidstab` border mask). |
| **SEC** | `src/security.rs` | **`sHeriFF` 5-Layer Shield (`SEC-01`..`SEC-05`):** SSRF metadata block, HTML/SVG breakout sanitization, path-traversal lock, 10 MiB request cap (`HTTP 413`), and strict security headers — with **zero** third-party real-person upload or demo censorship locks. |

---

## Quick Start

```bash
# Build & run all unit tests (strict warnings-as-errors)
RUSTFLAGS="-D warnings" cargo test
RUSTFLAGS="-D warnings" cargo build --release

# Run built-in P1–P8 self-test
./target/release/nala-creatoros-studio-rs --self-test

# Start Native Rust Studio Cockpit & REST/MCP HTTP Server (default: http://127.0.0.1:8787)
CREATOROS_COMFY_URL=http://127.0.0.1:8188 ./target/release/nala-creatoros-studio-rs

# Run as JSON-RPC 2.0 MCP Server over stdio (16 tools)
./target/release/nala-creatoros-studio-rs --stdio-mcp
```

---

## Direct Integration into `NALA-CineSync-Studio v4.2.0`

Because `nala-creatoros-studio-rs` uses Edition 2021 and **only `serde` + `serde_json`** (matching `NALA-CineSync-Studio` 1:1), add it directly in `NALA-CineSync-Studio/Cargo.toml`:

```toml
[dependencies]
nala-creatoros-studio-rs = { git = "https://github.com/Master-MD/NALA-CreatorOS-Studio-rs", branch = "main" }
# or local sibling workspace path:
# nala-creatoros-studio-rs = { path = "../NALA-CreatorOS-Studio-rs" }
```

Example usage inside `NALA-CineSync-Studio`:

```rust
use nala_creatoros_studio_rs::{cinema, clip_qa, comfy, director, persona, turbo, vram, workflows};

let prompt = cinema::compose_shot_card(&card, None);
let graph = turbo::build_wan22_vace_4step_graph("frame.png", &prompt, 1280, 720, 81, 42, "cinesync/shot01");
let prepared = comfy::prepare_graph(&graph, 12, None, active_persona, persona::LoraArch::Video);
```

---

## License & Attribution

- Licensed under **Apache-2.0** (see [`LICENSE`](LICENSE)).
- Creative workflow presets, curated look instructions (`data/looks.json`), VRAM model manifest (`data/modeles.json`), and ComfyUI JSON recipes (`workflows/*.json`) are adapted from [`thePloggy/CreatorOS-Studio`](https://github.com/thePloggy/CreatorOS-Studio) under the Apache-2.0 License.
