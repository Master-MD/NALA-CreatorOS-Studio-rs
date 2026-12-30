//! **Pearl P2 — Zero-Python Native Rust + FFmpeg Auto-Clip-QA, 1× Auto-Retake & Shot-Cut Engine.**
//!
//! Replaces `scripts/controle_clip.py`, `server/controle.js`, and `server/plans.js` completely
//! in Native Safe Rust using `ffmpeg` / `ffprobe` (`0` Python, `0` OpenCV).
//!
//! Checks rendered AI video clips in `< 1.5 s` for:
//! - Black frames (`blackdetect`) — severe defect
//! - Frozen frames (`freezedetect`) — severe defect
//! - Mid-shot jump cuts (64×112 grayscale MAD peak detection, `>= 3×` local median) — severe defect
//! - Heavy blur / flat-frame washout (edge energy via Sobel/grad magnitude on grayscale thumbnails)
//! - Seamless loop join quality (`ssim` between first and last frame, target `>= 0.90`)

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DefectKind {
    BlackFrames,
    FrozenVideo,
    MidShotJump,
    HeavyBlur,
    ShortBlurWarning,
    LoopSeamJump,
    CameraMotionMismatch,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CameraMotionClass {
    PushIn,
    PullOut,
    PanHorizontal,
    VerticalMove,
    Static,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpticalFlowSummary {
    pub detected_motion: CameraMotionClass,
    pub mean_dx: f64,
    pub mean_dy: f64,
    pub radial_zoom_score: f64,
    pub sampled_pairs: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipDefect {
    pub kind: DefectKind,
    pub severe: bool,
    pub detail: String,
    pub metric: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoopSeamScore {
    pub ssim: f64,
    pub clean: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipQaReport {
    pub path: String,
    pub take: u8,
    pub duration_s: f64,
    pub fps: f64,
    pub frame_count: usize,
    pub defects: Vec<ClipDefect>,
    pub severe_count: usize,
    pub weighted_score: usize,
    pub should_retake: bool,
    pub loop_seam: Option<LoopSeamScore>,
    #[serde(default)]
    pub optical_flow: Option<OpticalFlowSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TakeChoice {
    KeepTake1,
    TriggerAutoRetake,
    KeepTake2,
    KeepTake1OverTake2,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotCutAnalysis {
    pub cut_frames: Vec<usize>,
    pub total_frames: usize,
    pub fps: f64,
    pub shot_ranges: Vec<(usize, usize, f64)>,
}

const THUMB_W: usize = 64;
const THUMB_H: usize = 112;
const MIN_SHOT_SECONDS: f64 = 1.0;
const LOOP_CLEAN_SSIM: f64 = 0.90;

/// Computes weighted defect score (`severe * 10 + total`), matching CreatorOS QA semantics.
pub fn defect_weight(defects: &[ClipDefect]) -> usize {
    let severe = defects.iter().filter(|d| d.severe).count();
    severe * 10 + defects.len()
}

/// Decides whether Take 1 passes, triggers 1× auto-retake, or compares Take 1 vs Take 2.
pub fn decide_take(take1: &ClipQaReport, take2: Option<&ClipQaReport>) -> TakeChoice {
    match take2 {
        None => {
            if take1.severe_count > 0 {
                TakeChoice::TriggerAutoRetake
            } else {
                TakeChoice::KeepTake1
            }
        }
        Some(t2) => {
            if t2.weighted_score <= take1.weighted_score {
                TakeChoice::KeepTake2
            } else {
                TakeChoice::KeepTake1OverTake2
            }
        }
    }
}

/// Parses `black_duration:X` values from FFmpeg `blackdetect` stderr output.
pub fn parse_blackdetect(stderr: &str) -> Vec<f64> {
    let mut out = Vec::new();
    for line in stderr.lines() {
        if let Some(pos) = line.find("black_duration:") {
            let rest = &line[pos + "black_duration:".len()..];
            let token = rest.split_whitespace().next().unwrap_or("");
            if let Ok(val) = token.parse::<f64>() {
                out.push(val);
            }
        }
    }
    out
}

/// Parses `freeze_duration: X` values from FFmpeg `freezedetect` stderr output.
pub fn parse_freezedetect(stderr: &str) -> Vec<f64> {
    let mut out = Vec::new();
    for line in stderr.lines() {
        if let Some(pos) = line.find("freeze_duration:") {
            let rest = line[pos + "freeze_duration:".len()..].trim();
            let token = rest.split_whitespace().next().unwrap_or("");
            if let Ok(val) = token.parse::<f64>() {
                out.push(val);
            }
        }
    }
    out
}

/// Parses `All:0.954321` from FFmpeg `ssim` stderr output.
pub fn parse_ssim(stderr: &str) -> Option<f64> {
    for line in stderr.lines().rev() {
        if let Some(pos) = line.find("All:") {
            let rest = &line[pos + 4..];
            let token = rest.split([' ', '(']).next().unwrap_or("");
            if let Ok(v) = token.parse::<f64>() {
                return Some(v);
            }
        }
    }
    None
}

fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    sorted[sorted.len() / 2]
}

/// Pure-Rust shot-cut & mid-shot jump detector over raw 8-bit grayscale frames (`w * h` bytes each).
///
/// Ported from `server/plans.js`: an isolated frame-to-frame MAD peak (`>= 16.0` AND `>= 3.0 * local_median`)
/// is classified as a hard cut, ignoring sustained fast pans.
pub fn detect_cuts_from_gray_frames(raw: &[u8], w: usize, h: usize, fps: f64) -> ShotCutAnalysis {
    let frame_bytes = w * h;
    let total_frames = if frame_bytes > 0 { raw.len() / frame_bytes } else { 0 };
    if total_frames < 2 || fps <= 0.0 {
        return ShotCutAnalysis {
            cut_frames: Vec::new(),
            total_frames,
            fps,
            shot_ranges: if total_frames > 0 && fps > 0.0 {
                vec![(0, total_frames, total_frames as f64 / fps)]
            } else {
                Vec::new()
            },
        };
    }

    let mut diffs = Vec::with_capacity(total_frames - 1);
    for i in 1..total_frames {
        let a = &raw[(i - 1) * frame_bytes..i * frame_bytes];
        let b = &raw[i * frame_bytes..(i + 1) * frame_bytes];
        let sum: u64 = a
            .iter()
            .zip(b.iter())
            .map(|(&pa, &pb)| pa.abs_diff(pb) as u64)
            .sum();
        diffs.push(sum as f64 / frame_bytes as f64);
    }

    let mut cut_frames = Vec::new();
    let mut last_cut = 0usize;
    for i in 0..diffs.len() {
        let d = diffs[i];
        if d < 16.0 {
            continue;
        }
        let left_start = i.saturating_sub(8);
        let right_end = (i + 9).min(diffs.len());
        let mut neighbors = Vec::with_capacity(16);
        neighbors.extend_from_slice(&diffs[left_start..i]);
        if i + 1 < right_end {
            neighbors.extend_from_slice(&diffs[i + 1..right_end]);
        }
        let med = median(&neighbors).max(1.0);
        if d < 3.0 * med {
            continue;
        }
        if neighbors.iter().any(|&v| v > d) {
            continue;
        }
        let frame_idx = i + 1;
        if (frame_idx - last_cut) as f64 / fps < MIN_SHOT_SECONDS
            || (total_frames - frame_idx) as f64 / fps < MIN_SHOT_SECONDS
        {
            continue;
        }
        cut_frames.push(frame_idx);
        last_cut = frame_idx;
    }

    let mut bounds = Vec::with_capacity(cut_frames.len() + 2);
    bounds.push(0);
    bounds.extend_from_slice(&cut_frames);
    bounds.push(total_frames);
    let mut shot_ranges = Vec::new();
    for pair in bounds.windows(2) {
        let start = pair[0];
        let end = pair[1];
        shot_ranges.push((start, end, (end - start) as f64 / fps));
    }

    ShotCutAnalysis {
        cut_frames,
        total_frames,
        fps,
        shot_ranges,
    }
}

/// Computes mean edge-sharpness energy (horizontal + vertical gradient magnitude) per grayscale frame.
pub fn mean_sharpness_from_gray_frames(raw: &[u8], w: usize, h: usize) -> (f64, usize) {
    let frame_bytes = w * h;
    let total_frames = if frame_bytes > 0 { raw.len() / frame_bytes } else { 0 };
    if total_frames == 0 || w < 3 || h < 3 {
        return (0.0, 0);
    }
    let mut total_energy = 0.0;
    let mut blurry_frames = 0usize;
    let samples_per_frame = ((w - 2) * (h - 2)) as f64;
    for f in 0..total_frames {
        let base = f * frame_bytes;
        let mut energy = 0u64;
        for y in 1..(h - 1) {
            let row = base + y * w;
            for x in 1..(w - 1) {
                let gx = raw[row + x + 1].abs_diff(raw[row + x - 1]) as u64;
                let gy = raw[row + w + x].abs_diff(raw[row - w + x]) as u64;
                energy += gx + gy;
            }
        }
        let mean = energy as f64 / samples_per_frame;
        total_energy += mean;
        if mean < 4.2 {
            blurry_frames += 1;
        }
    }
    (total_energy / total_frames as f64, blurry_frames)
}

fn probe_fps_and_duration(path: &Path) -> (f64, f64) {
    let out = Command::new("ffprobe")
        .args([
            "-v", "error",
            "-select_streams", "v:0",
            "-show_entries", "stream=r_frame_rate:format=duration",
            "-of", "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output();
    let Ok(o) = out else {
        return (24.0, 0.0);
    };
    let text = String::from_utf8_lossy(&o.stdout);
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let fps_str = lines.next().unwrap_or("24/1");
    let dur_str = lines.next().unwrap_or("0");
    let fps = if let Some((a, b)) = fps_str.split_once('/') {
        let num: f64 = a.parse().unwrap_or(24.0);
        let den: f64 = b.parse().unwrap_or(1.0);
        if den > 0.0 { num / den } else { 24.0 }
    } else {
        fps_str.parse().unwrap_or(24.0)
    };
    let dur = dur_str.parse().unwrap_or(0.0);
    (fps, dur)
}

/// **`DREAM-COS-04` (LIVE in v1.2.0)**: Pure-Rust 32×32 Block-Matching Optical-Flow Camera-Motion Verifier (`0` OpenCV, `0` Python).
///
/// Estimates dominant global translation `(mean_dx, mean_dy)` and radial expansion/contraction (`radial_zoom_score`)
/// across 4 quadrant patches on grayscale frames in `< 50 ms` CPU time.
pub fn estimate_camera_motion_from_gray_frames(raw: &[u8], w: usize, h: usize) -> OpticalFlowSummary {
    let fb = w * h;
    let total = if fb > 0 { raw.len() / fb } else { 0 };
    if total < 4 || w < 24 || h < 24 {
        return OpticalFlowSummary {
            detected_motion: CameraMotionClass::Unknown,
            mean_dx: 0.0,
            mean_dy: 0.0,
            radial_zoom_score: 0.0,
            sampled_pairs: 0,
        };
    }

    let step = (total / 16).max(1);
    let patch_w = (w / 4).clamp(6, 16);
    let patch_h = (h / 4).clamp(6, 16);
    let search: isize = 3;
    let quadrants = [
        (w / 4, h / 4, -1.0f64, -1.0f64),
        ((3 * w) / 4, h / 4, 1.0, -1.0),
        (w / 4, (3 * h) / 4, -1.0, 1.0),
        ((3 * w) / 4, (3 * h) / 4, 1.0, 1.0),
    ];

    let mut sum_dx = 0.0f64;
    let mut sum_dy = 0.0f64;
    let mut sum_rad = 0.0f64;
    let mut pairs = 0usize;

    let mut idx = 0usize;
    while idx + step < total {
        let a = &raw[idx * fb..(idx + 1) * fb];
        let b = &raw[(idx + step) * fb..(idx + step + 1) * fb];
        let mut frame_dx = 0.0f64;
        let mut frame_dy = 0.0f64;
        let mut frame_rad = 0.0f64;

        for &(cx, cy, qx, qy) in &quadrants {
            let x0 = cx.saturating_sub(patch_w / 2).max(search as usize);
            let y0 = cy.saturating_sub(patch_h / 2).max(search as usize);
            let x1 = (x0 + patch_w).min(w - search as usize - 1);
            let y1 = (y0 + patch_h).min(h - search as usize - 1);
            let mut best_sad = u64::MAX;
            let mut best_dx = 0isize;
            let mut best_dy = 0isize;

            for dy in -search..=search {
                for dx in -search..=search {
                    let mut sad = 0u64;
                    for y in y0..y1 {
                        let by = (y as isize + dy) as usize;
                        let row_a = y * w;
                        let row_b = by * w;
                        for x in x0..x1 {
                            let bx = (x as isize + dx) as usize;
                            sad += a[row_a + x].abs_diff(b[row_b + bx]) as u64;
                        }
                    }
                    if sad < best_sad {
                        best_sad = sad;
                        best_dx = dx;
                        best_dy = dy;
                    }
                }
            }
            frame_dx += best_dx as f64;
            frame_dy += best_dy as f64;
            frame_rad += (best_dx as f64) * qx + (best_dy as f64) * qy;
        }
        sum_dx += frame_dx / 4.0;
        sum_dy += frame_dy / 4.0;
        sum_rad += frame_rad / 4.0;
        pairs += 1;
        idx += step;
    }

    if pairs == 0 {
        return OpticalFlowSummary {
            detected_motion: CameraMotionClass::Unknown,
            mean_dx: 0.0,
            mean_dy: 0.0,
            radial_zoom_score: 0.0,
            sampled_pairs: 0,
        };
    }

    let mean_dx = sum_dx / pairs as f64;
    let mean_dy = sum_dy / pairs as f64;
    let radial = sum_rad / pairs as f64;
    let trans_mag = (mean_dx * mean_dx + mean_dy * mean_dy).sqrt();

    let detected_motion = if radial.abs() >= 0.45 && radial.abs() > trans_mag * 0.75 {
        if radial > 0.0 {
            CameraMotionClass::PushIn
        } else {
            CameraMotionClass::PullOut
        }
    } else if trans_mag >= 0.45 {
        if mean_dx.abs() >= mean_dy.abs() {
            CameraMotionClass::PanHorizontal
        } else {
            CameraMotionClass::VerticalMove
        }
    } else {
        CameraMotionClass::Static
    };

    OpticalFlowSummary {
        detected_motion,
        mean_dx: (mean_dx * 1000.0).round() / 1000.0,
        mean_dy: (mean_dy * 1000.0).round() / 1000.0,
        radial_zoom_score: (radial * 1000.0).round() / 1000.0,
        sampled_pairs: pairs,
    }
}

/// Runs full Zero-Python Auto-Clip-QA on a rendered video clip using native `ffmpeg` + Rust analysis.
pub fn inspect_clip(path: &Path, take: u8, check_loop_seam: bool) -> Result<ClipQaReport, String> {
    if !path.exists() {
        return Err(format!("Clip not found: {}", path.display()));
    }
    let (fps, duration_s) = probe_fps_and_duration(path);
    let mut defects = Vec::new();

    // 1. FFmpeg blackdetect + freezedetect in a single fast null pass.
    let detect = Command::new("ffmpeg")
        .args(["-hide_banner", "-v", "info", "-i"])
        .arg(path)
        .args([
            "-vf",
            "blackdetect=d=0.18:pix_th=0.10,freezedetect=n=-55dB:d=0.6",
            "-an",
            "-f",
            "null",
            "-",
        ])
        .output()
        .map_err(|e| format!("Failed to invoke ffmpeg for QA: {}", e))?;
    let stderr = String::from_utf8_lossy(&detect.stderr);

    for dur in parse_blackdetect(&stderr) {
        if dur >= 0.18 {
            defects.push(ClipDefect {
                kind: DefectKind::BlackFrames,
                severe: true,
                detail: format!("Black frame segment detected ({:.2}s)", dur),
                metric: dur,
            });
        }
    }
    for dur in parse_freezedetect(&stderr) {
        if dur >= 0.60 {
            defects.push(ClipDefect {
                kind: DefectKind::FrozenVideo,
                severe: dur >= 0.90,
                detail: format!("Frozen video segment detected ({:.2}s)", dur),
                metric: dur,
            });
        }
    }

    // 2. Native Rust raw grayscale pass for mid-shot jump cuts + blur detection.
    let gray = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-vf",
            &format!("scale={}:{},format=gray", THUMB_W, THUMB_H),
            "-f",
            "rawvideo",
            "-",
        ])
        .output()
        .map_err(|e| format!("Failed to extract grayscale thumbnails: {}", e))?;

    let cuts = detect_cuts_from_gray_frames(&gray.stdout, THUMB_W, THUMB_H, fps);
    if !cuts.cut_frames.is_empty() {
        defects.push(ClipDefect {
            kind: DefectKind::MidShotJump,
            severe: true,
            detail: format!("Unexpected mid-shot jump cut(s) at frames {:?}", cuts.cut_frames),
            metric: cuts.cut_frames.len() as f64,
        });
    }

    let (sharpness, blurry_frames) = mean_sharpness_from_gray_frames(&gray.stdout, THUMB_W, THUMB_H);
    if cuts.total_frames > 0 {
        let blurry_ratio = blurry_frames as f64 / cuts.total_frames as f64;
        if blurry_ratio >= 0.45 {
            defects.push(ClipDefect {
                kind: DefectKind::HeavyBlur,
                severe: true,
                detail: format!("Sustained blur/washout ({:.0}% frames, edge energy {:.2})", blurry_ratio * 100.0, sharpness),
                metric: blurry_ratio,
            });
        } else if blurry_ratio >= 0.20 {
            defects.push(ClipDefect {
                kind: DefectKind::ShortBlurWarning,
                severe: false,
                detail: format!("Short blur warning ({:.0}% frames, edge energy {:.2})", blurry_ratio * 100.0, sharpness),
                metric: blurry_ratio,
            });
        }
    }

    // 3. Optional seamless loop join check (first frame vs last frame SSIM).
    let mut loop_seam = None;
    if check_loop_seam {
        if let Ok(o) = Command::new("ffmpeg")
            .args(["-hide_banner", "-i"])
            .arg(path)
            .args(["-sseof", "-0.05", "-i"])
            .arg(path)
            .args([
                "-lavfi",
                "[1:v]trim=end_frame=1,setpts=PTS-STARTPTS[b];[0:v]trim=end_frame=1,setpts=PTS-STARTPTS[a];[a][b]ssim",
                "-f",
                "null",
                "-",
            ])
            .output()
        {
            if let Some(ssim) = parse_ssim(&String::from_utf8_lossy(&o.stderr)) {
                let clean = ssim >= LOOP_CLEAN_SSIM;
                if !clean {
                    defects.push(ClipDefect {
                        kind: DefectKind::LoopSeamJump,
                        severe: false,
                        detail: format!("Loop seam discontinuity (SSIM {:.3} < {:.2})", ssim, LOOP_CLEAN_SSIM),
                        metric: ssim,
                    });
                }
                loop_seam = Some(LoopSeamScore { ssim, clean });
            }
        }
    }

    let optical_flow = Some(estimate_camera_motion_from_gray_frames(&gray.stdout, THUMB_W, THUMB_H));

    let severe_count = defects.iter().filter(|d| d.severe).count();
    let weighted_score = defect_weight(&defects);
    Ok(ClipQaReport {
        path: path.display().to_string(),
        take,
        duration_s,
        fps,
        frame_count: cuts.total_frames,
        defects,
        severe_count,
        weighted_score,
        should_retake: take == 1 && severe_count > 0,
        loop_seam,
        optical_flow,
    })
}

/// Detects hard scene cuts in an edited video clip (for shot-by-shot motion rendering).
pub fn detect_video_cuts(path: &Path) -> Result<ShotCutAnalysis, String> {
    if !path.exists() {
        return Err(format!("Video not found: {}", path.display()));
    }
    let (fps, _) = probe_fps_and_duration(path);
    let gray = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-vf",
            &format!("scale={}:{},format=gray", THUMB_W, THUMB_H),
            "-f",
            "rawvideo",
            "-",
        ])
        .output()
        .map_err(|e| format!("Failed to extract grayscale stream: {}", e))?;
    Ok(detect_cuts_from_gray_frames(&gray.stdout, THUMB_W, THUMB_H, fps))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ffmpeg_qa_metrics() {
        let log = "[blackdetect @ 0x1] black_start:0 black_end:0.42 black_duration:0.42\n\
                   [freezedetect @ 0x2] lavfi.freezedetect.freeze_duration: 1.25";
        assert_eq!(parse_blackdetect(log), vec![0.42]);
        assert_eq!(parse_freezedetect(log), vec![1.25]);
        assert_eq!(parse_ssim("SSIM Y:0.94 U:0.96 V:0.97 All:0.951234 (13.11)"), Some(0.951234));
    }

    #[test]
    fn detects_hard_cut_and_decides_retake() {
        let w = 8;
        let h = 8;
        let fb = w * h;
        let mut raw = Vec::new();
        for _ in 0..30 {
            raw.extend(std::iter::repeat_n(20u8, fb));
        }
        for _ in 0..30 {
            raw.extend(std::iter::repeat_n(220u8, fb));
        }
        let cuts = detect_cuts_from_gray_frames(&raw, w, h, 24.0);
        assert_eq!(cuts.cut_frames, vec![30]);
        assert_eq!(cuts.shot_ranges.len(), 2);

        let t1 = ClipQaReport {
            path: "a.mp4".into(),
            take: 1,
            duration_s: 5.0,
            fps: 24.0,
            frame_count: 120,
            defects: vec![ClipDefect {
                kind: DefectKind::BlackFrames,
                severe: true,
                detail: "black".into(),
                metric: 0.5,
            }],
            severe_count: 1,
            weighted_score: 11,
            should_retake: true,
            loop_seam: None,
            optical_flow: None,
        };
        let t2 = ClipQaReport {
            take: 2,
            defects: vec![],
            severe_count: 0,
            weighted_score: 0,
            should_retake: false,
            ..t1.clone()
        };
        assert_eq!(decide_take(&t1, None), TakeChoice::TriggerAutoRetake);
        assert_eq!(decide_take(&t1, Some(&t2)), TakeChoice::KeepTake2);
    }

    #[test]
    fn detects_horizontal_pan_in_pure_rust_optical_flow() {
        let (w, h) = (32usize, 32usize);
        let mut raw = Vec::new();
        for f in 0..8usize {
            for y in 0..h {
                for x in 0..w {
                    let shifted = (x + 64 - f * 2) % w;
                    let v = if (shifted / 4 + y / 4) % 2 == 0 { 220u8 } else { 30u8 };
                    raw.push(v);
                }
            }
        }
        let flow = estimate_camera_motion_from_gray_frames(&raw, w, h);
        assert_eq!(flow.detected_motion, CameraMotionClass::PanHorizontal);
        assert!(flow.mean_dx > 0.5);
    }
}
