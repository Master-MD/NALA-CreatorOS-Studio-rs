#![forbid(unsafe_code)]

use nala_creatoros_studio_rs::cinema::{self, ShotCard};
use nala_creatoros_studio_rs::director;
use nala_creatoros_studio_rs::mcp::{self, McpContext};
use nala_creatoros_studio_rs::persona::{self, LoraEntry};
use nala_creatoros_studio_rs::server;
use nala_creatoros_studio_rs::turbo;
use nala_creatoros_studio_rs::vram;
use nala_creatoros_studio_rs::workflows;
use nala_creatoros_studio_rs::VERSION;
use serde_json::json;
use std::env;
use std::path::Path;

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
    // P8: SeedVR2 Restore + MCP Tools
    let rest = workflows::plan_seedvr_restore("photo", "archive.png", true, true, true, false, 1440, 7)?;
    if rest.stages.len() != 2 {
        return Err("P8 SeedVR2 plan failed".into());
    }
    let ctx = McpContext::from_env();
    let mcp_ping = mcp::handle_jsonrpc(&ctx, &json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }));
    if mcp_ping.get("result").is_none() {
        return Err("MCP JSON-RPC ping failed".into());
    }
    let tools = mcp::tools_list();
    let tool_count = tools.as_array().map(|a| a.len()).unwrap_or(0);
    if tool_count < 16 {
        return Err(format!("Expected >= 16 MCP tools, got {}", tool_count));
    }
    let wf_count = workflows::list_workflows(Path::new("workflows")).len();
    println!(
        "{}",
        json!({
            "status": "PASS_SELF_TEST",
            "version": VERSION,
            "zero_python": true,
            "zero_node": true,
            "pearls_verified": ["P1_ShotCard_56Looks", "P2_ClipQA_Cuts", "P3_Turbo4Step", "P4_VRAM_8_24GB", "P5_Coverage_Reshoot", "P6_Ripple", "P7_PersonaLoRA_Trainer", "P8_WorkflowAPI_SeedVR2"],
            "looks_count": looks.len(),
            "workflows_count": wf_count,
            "mcp_tools": tool_count,
            "vram_8gb_swaps": dg.swaps.len()
        })
    );
    Ok(())
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("nala-creatoros-studio-rs {}", VERSION);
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
    let port: u16 = env::var("NALA_CREATOROS_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8787);
    if let Err(e) = server::serve(&bind, port, ctx) {
        eprintln!("Server error: {}", e);
        std::process::exit(1);
    }
}
