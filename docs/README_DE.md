# 🇩🇪 NALA-CreatorOS-Studio-rs (`v1.1.0`) — Deutsche Dokumentation

**[🇬🇧 English](README_EN.md) · [🇫🇷 Français](README_FR.md) · [🇮🇹 Italiano](README_IT.md) · [🇨🇭 Rumantsch](README_RM.md) · [⬅️ Master README](../README.md)**

**100 % Native Safe Rust Standalone Tri-OS AI-Cinema-Workstation** für **macOS (Apple Silicon & Intel)**, **Ubuntu Linux (`amd64` & `arm64`)** und **Windows 11 (`x86_64`)** — komplett ohne Python-Abhängigkeiten, ohne Node.js und ohne Electron (`~1.1 MB` Rust-Kern).

## Highlights & Performance-Gewinne
- **380× kleiner & ~80× schnellerer Kaltstart (`< 35 ms`)** gegenüber dem Node.js/Python-Monolithen.
- **Alle 8 Software-Perlen (`P1`–`P8`):** Visuelle Cinema Shot-Cards & 56 Studio-Looks, Zero-Python `ffmpeg` Auto-Clip-QA + 1× Auto-Retake, 4-Step Lightning/`lightx2v` Turbo-Rezepte (`440 s → 59 s`), Adaptiver `8–24 GB` VRAM-Swapper, 3er-Coverage, Re-Shoot Angle, Ripple Video-Element-Tausch, Persona LoRA-Stacker, Editor→API-Konverter & `SeedVR2` HD-Restaurierung.
- **Nahtlose NALA-OS- & ComfyUI-Anbindung:** Liest automatisch lokale Endpunkte aus `~/.config/nala-creatoros-studio/nala.env` (`chmod 0600`, Fallback `nala-cinesync-studio/nala.env`), registriert sich selbstständig in der `NALA/AppRegistry` und bietet **1-Klick „An CineSync senden“** (`:18790`).
- **Dream / REA / RSI 2-Klick-Cockpit & Multi-IDE Prompt-Studio:** Lokaler GPU Triple-Council (`Grand NALAtheON` + `Grand NEOP` + `Grand TheGremium`, 3–7 Runden), Lösungs- & Delta-Übersichtsmatrix (`Performance / Features / Sicherheit`), 2-Klick-Schutz (*„Wollen Sie wirklich?“*) und 1-Klick-Prompts für **Codex, Antigravity, ZCode & OpenCode**.

## Schnellstart
- **macOS:** Öffne `NALA-CreatorOS-Studio-1.1.0-macOS-AppleSilicon-ARM64.dmg` (oder `Intel-x86_64.dmg`) und ziehe die App in *Programme*.
- **Ubuntu/Debian:** `sudo dpkg -i nala-creatoros-studio-rs_1.1.0_amd64.deb` (oder `arm64.deb`).
- **Windows 11:** Starte `NALA-CreatorOS-Studio-1.1.0-windows-x86_64.exe` oder entpacke die `.zip` und führe `install.ps1` aus.
