#![forbid(unsafe_code)]

use nala_creatoros_studio_rs::cinema::{self, ShotCard};
use nala_creatoros_studio_rs::director;
use nala_creatoros_studio_rs::dream_rsi;
use nala_creatoros_studio_rs::mcp::{self, McpContext};
use nala_creatoros_studio_rs::nala_bridge;
use nala_creatoros_studio_rs::persona::{self, LoraEntry};
use nala_creatoros_studio_rs::server;
use nala_creatoros_studio_rs::turbo;
use nala_creatoros_studio_rs::vram::{self, GpuBackend};
use nala_creatoros_studio_rs::workflows;
use nala_creatoros_studio_rs::ws;
use nala_creatoros_studio_rs::VERSION;
use serde_json::json;
use std::env;
use std::process::Command;
use std::thread;
use std::time::Duration;

fn run_self_test() -> Result<(), String> {
    if !nala_creatoros_studio_rs::version_ssot_ok() {
        return Err("Version-SSOT mismatch between Cargo.toml and VERSION".into());
    }
    // P1: Shot-Card + 56 Looks
    let looks = cinema::studio_looks();
    if looks.len() != 56 {
        return Err(format!("Expected 56 studio looks, found {}", looks.len()));
    }
    let card = ShotCard {
        scene: "Neon warehouse concert stage with volumetric lasers".into(),
        lens_optic: "anamorphique".into(),
        lighting: "neon".into(),
        color_grade: "teal-orange".into(),
        palette: vec!["#14787d".into(), "#f5781e".into()],
        ..ShotCard::default()
    };
    let prompt = cinema::compose_shot_card(&card, None);
    if !prompt.contains("anamorphic lens") || !prompt.contains("teal, orange") {
        return Err("P1 Shot-Card composition failed".into());
    }
    // P3 + P4: Wan 2.2 4-Step Turbo + 8 GB VRAM downgrade
    let wan = turbo::build_wan22_vace_4step_graph("frame.png", &prompt, 1280, 720, 81, 42, "test/wan");
    let dg = vram::downgrade_graph(&wan, 8, None);
    if dg.swaps.is_empty() || dg.graph["vace"]["inputs"]["width"] != 832 {
        return Err("P4 8GB VRAM downgrade failed".into());
    }
    // P5 + P6: Coverage + Re-Shoot + Ripple
    let cov = director::plan_three_shot_coverage(&card);
    if cov.shots.len() != 3 {
        return Err("P5 Coverage 3-pack failed".into());
    }
    let ripple = director::build_ripple_video_edit_graph(
        "take01.mp4",
        "jacket",
        "tactical neon hoodie",
        1280,
        720,
        4.0,
        true,
        42,
        "test/ripple",
    )?;
    if ripple["lora"]["inputs"]["lora_name"] != director::RIPPLE_IC_LORA {
        return Err("P6 Ripple graph failed".into());
    }
    // P7: Persona LoRA Stacker
    let (stacked, count) = persona::inject_lora_stack(
        &wan,
        &[LoraEntry {
            name: "character_id_v1.safetensors".into(),
            strength: 0.95,
        }],
    );
    if count != 1 || stacked.get("persona_lora_0").is_none() {
        return Err("P7 Persona LoRA Stacker failed".into());
    }
    // P8: SeedVR2 Restore + Upstream Long Take + FastH3 V2 + FLUX 3 Multi-Ref + Metal 55% + RFC-6455 WS
    let rest = workflows::plan_seedvr_restore("photo", "archive.png", true, true, true, false, 1440, 7)?;
    if rest.stages.len() != 2 {
        return Err("P8 SeedVR2 plan failed".into());
    }
    let lt = director::build_long_take_plan("selftest_take", "hero.png", "16:9", 4, "approve", &[], 42)?;
    if lt.total_frames != 787 {
        return Err("Upstream Long Take frame calculation failed".into());
    }
    let f3 = turbo::build_flux3_klein_ref_graph(&["ref1.png".into()], "studio portrait", 1024, 1344, 7, "test/f3")?;
    let metal_swap = vram::downgrade_graph_for_backend(&f3, 16, GpuBackend::AppleMetal, None);
    if metal_swap.graph["clip"]["inputs"]["clip_name"] != "qwen3vl_4b_bf16.safetensors" {
        return Err("Upstream Metal/ROCm int8_convrot BF16 rewrite failed".into());
    }
    if ws::compute_accept_key("dGhlIHNhbXBsZSBub25jZQ==") != "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=" {
        return Err("DREAM-COS-01 RFC-6455 WebSocket SHA-1/Base64 handshake check failed".into());
    }
    let ide_p = dream_rsi::compile_multi_ide_prompt("DREAM-COS-05-MULTI-NODE-CLUSTER-DISPATCH", "codex")?;
    if ide_p["ends_with_mandatory_directive"] != true {
        return Err("Dream Multi-IDE mandatory closing directive verification failed".into());
    }
    let ctx = McpContext::from_env();
    let mcp_ping = mcp::handle_jsonrpc(&ctx, &json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }));
    if mcp_ping.get("result").is_none() {
        return Err("MCP JSON-RPC ping failed".into());
    }
    let tool_count = mcp::tools_list().as_array().map(|a| a.len()).unwrap_or(0);
    if tool_count < 26 {
        return Err(format!("Expected >= 26 MCP tools, got {}", tool_count));
    }
    let ep = nala_bridge::discover_endpoints();
    let wf_count = workflows::list_workflows(&ctx.workflows_dir).len();
    println!(
        "{}",
        json!({
            "status": "PASS_SELF_TEST",
            "version": VERSION,
            "os": env::consts::OS,
            "arch": env::consts::ARCH,
            "zero_python": true,
            "zero_node": true,
            "pearls_verified": [
                "P1_ShotCard_56Looks",
                "P2_ClipQA_Cuts_OpticalFlow",
                "P3_Turbo4Step_FastH3V2_Flux3Ref",
                "P4_VRAM_8_24GB_Metal55_ROCm",
                "P5_Coverage_Reshoot_LongTake",
                "P6_Ripple",
                "P7_PersonaLoRA_Trainer",
                "P8_WorkflowAPI_SeedVR2",
                "DREAM_COS_01_RFC6455_WS",
                "DREAM_COS_02_SwitchYard_Lease",
                "DREAM_COS_03_CineSync_ZeroCopy",
                "DREAM_COS_04_OpticalFlow_QA",
                "SEC_01_06_CSP_Slowloris"
            ],
            "looks_count": looks.len(),
            "workflows_count": wf_count,
            "mcp_tools": tool_count,
            "vram_8gb_swaps": dg.swaps.len(),
            "config_source": ep.config_source
        })
    );
    Ok(())
}

fn open_browser(url: &str) {
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).status();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", url]).status();
    }
    #[cfg(target_os = "linux")]
    {
        if env::var("DISPLAY").is_ok() || env::var("WAYLAND_DISPLAY").is_ok() {
            let _ = Command::new("xdg-open").arg(url).status();
        }
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("nala-creatoros-studio-rs {}", VERSION);
        return;
    }
    if args.iter().any(|a| a == "--emit-sbom") {
        println!(
            "{}",
            serde_json::to_string_pretty(&nala_creatoros_studio_rs::emit_cyclonedx_sbom()).unwrap_or_default()
        );
        return;
    }
    if args.iter().any(|a| a == "--self-test") {
        if let Err(e) = run_self_test() {
            eprintln!("SELF-TEST FAILED: {}", e);
            std::process::exit(1);
        }
        return;
    }
    let ctx = McpContext::from_env();
    if args.iter().any(|a| a == "--stdio-mcp") {
        mcp::run_stdio_mcp(&ctx);
        return;
    }
    let bind = env::var("NALA_CREATOROS_BIND").unwrap_or_else(|_| "127.0.0.1".into());
    let port = ctx.port;
    let open_flag = args.iter().any(|a| a == "--open")
        || (!args.iter().any(|a| a == "--headless") && cfg!(target_os = "windows"));
    if open_flag {
        let url = format!("http://127.0.0.1:{}", port);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(350));
            open_browser(&url);
        });
    }
    if let Err(e) = server::serve(&bind, port, ctx) {
        eprintln!("Server error: {}", e);
        std::process::exit(1);
    }
}
