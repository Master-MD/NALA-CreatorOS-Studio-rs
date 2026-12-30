# 🇩🇪 NALA-CreatorOS-Studio-rs (`v1.2.0`) — Deutsche Dokumentation

**[🇬🇧 English](README_EN.md) · [🇫🇷 Français](README_FR.md) · [🇮🇹 Italiano](README_IT.md) · [🇨🇭 Rumantsch](README_RM.md) · [🪨 Caveman Guide](../CAVEMAN_GUIDE_5LANG.md) · [⬅️ Master README](../README.md)**

**100 % Native Safe Rust Standalone Tri-OS AI-Cinema-Workstation** für **macOS (Apple Silicon & Intel)**, **Ubuntu Linux (`amd64` & `arm64`)** und **Windows 11 (`x86_64`)** — `0` Python, `0` Node.js, `0` Electron (`~1.2–1.5 MB` Rust-Kern).

## Neu in `v1.2.0` (Upstream-Parität + Wave-1 Dreams LIVE + `SEC-01..06`)
- **Upstream-Parität (`main` + `macos` + `rocm`):** **Long Take Director** (MiniMax H3, `2–8` Fenster, `17.2–64.0 s`), **FastH3 V2 8-Step** & Talking Avatar, **FLUX 3 Image Klein Multi-Reference** (bis zu 4 Referenzfotos) sowie **Apple Metal 55 % Unified-Memory Sizing & automatisches `int8_convrot → bf16` Rewriting** für Metal/ROCm.
- **Wave-1 Dreams LIVE (`DREAM-COS-01..04`):** Zero-Crate **RFC-6455 WebSocket** Live-Fortschritt für ComfyUI (`src/ws.rs`), opt-in **SwitchYard VRAM-Lease** (`NALA_SWITCHYARD_LEASE=1`), **Zero-Copy Hardlink CineSync-Übergabe** + atomarer Persona-Sync und **Pure-Rust Optical-Flow Camera-Motion QA** (`< 50 ms`, `0` OpenCV).
- **Sicherheit & Bugfixes:** Strenge `Content-Security-Policy` & `Permissions-Policy` Header, Slowloris-Schutz (`15 s` Timeout + max. `128` Header / `16 KiB`), reparierter Linux `/usr/share/nala-creatoros-studio/workflows` Suchpfad, Native Rust GitHub Actions CI & **26 MCP-Tools**.
- **Wave-2 Dream / REA / RSI 2-Klick-Cockpit (`DREAM-COS-05..08`):** Lokaler GPU Triple-Council (3–7 Runden), Lösungs- & Delta-Matrix, 2-Klick-Bestätigung (*„Wollen Sie wirklich?“*) & 1-Klick Multi-IDE Prompts (**Codex, Antigravity, ZCode, OpenCode**).

## Schnellstart
- **macOS:** `NALA-CreatorOS-Studio-1.2.0-macOS-AppleSilicon-ARM64.dmg` (oder `Intel-x86_64.dmg`) öffnen und in *Programme* ziehen.
- **Ubuntu/Debian:** `sudo dpkg -i nala-creatoros-studio-rs_1.2.0_amd64.deb` (oder `arm64.deb`).
- **Windows 11:** `NALA-CreatorOS-Studio-1.2.0-windows-x86_64.exe` starten oder `.zip` entpacken & `install.ps1` ausführen.
