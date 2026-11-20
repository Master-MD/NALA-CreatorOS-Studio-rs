//! **Pearl P1 — "Direct, Don't Prompt": Visual Cinema Shot-Card Director, 56 Curated Looks,
//! 10 Relight Presets & 25 One-Click Camera/FX Presets.**
//!
//! Clean-Room Native Rust port of `cinema.ts`, `lumieres.ts`, `looks.json`, and `presets.js`
//! (Apache-2.0 upstream inspiration from `thePloggy/CreatorOS-Studio`), enriched with
//! gender-neutral subject support and bilingual labels for `NALA-CineSync-Studio v4.2.0`.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::OnceLock;

const LOOKS_JSON: &str = include_str!("../data/looks.json");

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CinemaOption {
    pub id: &'static str,
    pub label: &'static str,
    pub prompt: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StudioLook {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub en: String,
    pub consigne: String,
    #[serde(default)]
    pub famille: String,
    #[serde(default)]
    pub style: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelightPreset {
    pub id: &'static str,
    pub label: &'static str,
    pub instruction: &'static str,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetLora {
    pub name: &'static str,
    pub strength: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraMotionPreset {
    pub id: &'static str,
    pub family: &'static str,
    pub engine: &'static str,
    pub label_de: &'static str,
    pub label_en: &'static str,
    pub icon: &'static str,
    pub prompt: &'static str,
    pub lora: Option<PresetLora>,
    pub camera_pose: Option<&'static str>,
    pub two_pass_followup: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotCard {
    #[serde(default)]
    pub scene: String,
    #[serde(default = "default_body")]
    pub camera_body: String,
    #[serde(default = "default_optic")]
    pub lens_optic: String,
    #[serde(default = "default_focal")]
    pub focal_length: String,
    #[serde(default = "default_aperture")]
    pub aperture: String,
    #[serde(default = "default_framing")]
    pub framing: String,
    #[serde(default = "default_lighting")]
    pub lighting: String,
    #[serde(default = "default_film")]
    pub film_stock: String,
    #[serde(default = "default_mood")]
    pub mood: String,
    #[serde(default = "default_grade")]
    pub color_grade: String,
    #[serde(default)]
    pub palette: Vec<String>,
    /// Optional subject pronoun/reference replacement (default: `"the subject"`).
    #[serde(default)]
    pub subject_pronoun: Option<String>,
}

fn default_body() -> String { "cine-num".into() }
fn default_optic() -> String { "spherique".into() }
fn default_focal() -> String { "50mm".into() }
fn default_aperture() -> String { "f2.8".into() }
fn default_framing() -> String { "poitrine".into() }
fn default_lighting() -> String { "heure-doree".into() }
fn default_film() -> String { "aucune".into() }
fn default_mood() -> String { "drame".into() }
fn default_grade() -> String { "naturel".into() }

impl Default for ShotCard {
    fn default() -> Self {
        Self {
            scene: String::new(),
            camera_body: default_body(),
            lens_optic: default_optic(),
            focal_length: default_focal(),
            aperture: default_aperture(),
            framing: default_framing(),
            lighting: default_lighting(),
            film_stock: default_film(),
            mood: default_mood(),
            color_grade: default_grade(),
            palette: Vec::new(),
            subject_pronoun: None,
        }
    }
}

pub const CAMERA_BODIES: &[CinemaOption] = &[
    CinemaOption { id: "cine-num", label: "ARRI Digital Cinema", prompt: "a large-format digital cinema camera" },
    CinemaOption { id: "pellicule35", label: "35mm Motion Picture Film", prompt: "a 35mm motion picture film camera" },
    CinemaOption { id: "pellicule16", label: "16mm Film Grain", prompt: "a 16mm film camera, visible grain" },
    CinemaOption { id: "moyen-format", label: "Medium Format", prompt: "a medium format camera" },
    CinemaOption { id: "reflex-vintage", label: "Vintage 35mm SLR", prompt: "a vintage 35mm SLR" },
    CinemaOption { id: "telephone", label: "Smartphone Raw", prompt: "a smartphone camera, casual handheld snapshot" },
    CinemaOption { id: "jetable", label: "Disposable Flash", prompt: "a disposable camera with direct flash" },
];

pub const LENS_OPTICS: &[CinemaOption] = &[
    CinemaOption { id: "spherique", label: "Spherical Prime", prompt: "spherical prime lens" },
    CinemaOption { id: "anamorphique", label: "Anamorphic Oval Bokeh", prompt: "anamorphic lens, oval bokeh and horizontal flares" },
    CinemaOption { id: "vintage", label: "Vintage Halation", prompt: "vintage lens with soft halation" },
    CinemaOption { id: "macro", label: "Macro", prompt: "macro lens" },
];

pub const FOCAL_LENGTHS: &[&str] = &["14mm", "24mm", "35mm", "50mm", "85mm", "135mm"];

pub const APERTURES: &[CinemaOption] = &[
    CinemaOption { id: "f1.4", label: "f/1.4", prompt: "at f/1.4, very shallow depth of field, creamy background blur" },
    CinemaOption { id: "f2.8", label: "f/2.8", prompt: "at f/2.8, shallow depth of field" },
    CinemaOption { id: "f5.6", label: "f/5.6", prompt: "at f/5.6, moderate depth of field" },
    CinemaOption { id: "f11", label: "f/11", prompt: "at f/11, deep focus, everything sharp" },
];

pub const FRAMINGS: &[CinemaOption] = &[
    CinemaOption { id: "gros-plan", label: "Close-Up", prompt: "close-up on the subject's face" },
    CinemaOption { id: "poitrine", label: "Medium Close-Up", prompt: "medium close-up, chest up" },
    CinemaOption { id: "americain", label: "Medium Shot (American)", prompt: "medium shot from the thighs up" },
    CinemaOption { id: "pied", label: "Full Body", prompt: "full body shot" },
    CinemaOption { id: "large", label: "Wide Establishing", prompt: "wide establishing shot, subject small in the frame" },
    CinemaOption { id: "plongee", label: "High Angle", prompt: "high angle shot looking down at the subject" },
    CinemaOption { id: "contre-plongee", label: "Low Angle", prompt: "low angle shot looking up at the subject" },
    CinemaOption { id: "profil", label: "Side Profile", prompt: "profile shot, side view" },
    CinemaOption { id: "epaule", label: "Over-the-Shoulder", prompt: "over-the-shoulder shot" },
];

pub const LIGHTINGS: &[CinemaOption] = &[
    CinemaOption { id: "heure-doree", label: "Golden Hour", prompt: "warm golden hour sunlight, low sun, long soft shadows" },
    CinemaOption { id: "heure-bleue", label: "Blue Hour", prompt: "blue hour twilight, cool ambient light, first city lights" },
    CinemaOption { id: "neon", label: "Neon Night", prompt: "neon signs at night, magenta and cyan light spilling across the subject" },
    CinemaOption { id: "clair-obscur", label: "Chiaroscuro", prompt: "chiaroscuro, a single hard key light, deep shadows" },
    CinemaOption { id: "fenetre", label: "Window Daylight", prompt: "soft natural window light from the side" },
    CinemaOption { id: "bougie", label: "Candlelight", prompt: "warm candlelight, flickering glow" },
    CinemaOption { id: "contre-jour", label: "Rim Backlight", prompt: "strong backlight, rim light outlining the silhouette" },
    CinemaOption { id: "couvert", label: "Overcast Diffuse", prompt: "overcast diffuse daylight, no harsh shadows" },
    CinemaOption { id: "studio", label: "3-Point Studio", prompt: "three-point studio lighting, clean key, fill and rim" },
];

/// "Same shot, 4 lights" sweep set.
pub const LIGHTING_SWEEP_4: &[&str] = &["heure-doree", "heure-bleue", "neon", "clair-obscur"];

pub const FILM_STOCKS: &[CinemaOption] = &[
    CinemaOption { id: "aucune", label: "Clean Digital", prompt: "clean digital image" },
    CinemaOption { id: "portra", label: "Color Portrait 400", prompt: "shot on 400 ISO color portrait film, gentle grain, natural skin tones" },
    CinemaOption { id: "cine-500", label: "Cinema 500T Tungsten", prompt: "shot on tungsten 500T motion picture film stock, halation around highlights" },
    CinemaOption { id: "inversible", label: "Slide Film", prompt: "shot on slide film, punchy saturated colors" },
    CinemaOption { id: "nb", label: "Black & White Silver", prompt: "black and white film, rich silver tones" },
    CinemaOption { id: "polaroid", label: "Instant Film", prompt: "instant film photo, soft faded colors" },
];

pub const MOODS: &[CinemaOption] = &[
    CinemaOption { id: "drame", label: "Arthouse Drama", prompt: "quiet arthouse drama still" },
    CinemaOption { id: "polar", label: "Film Noir", prompt: "film noir mood" },
    CinemaOption { id: "sf", label: "Sci-Fi", prompt: "moody science fiction film still" },
    CinemaOption { id: "romance", label: "Romance", prompt: "romantic film still" },
    CinemaOption { id: "clip", label: "Music Video", prompt: "music video frame, bold styling" },
    CinemaOption { id: "pub", label: "Fashion Editorial", prompt: "high-end fashion campaign" },
    CinemaOption { id: "docu", label: "Documentary", prompt: "candid documentary photograph" },
    CinemaOption { id: "action", label: "Action Blockbuster", prompt: "blockbuster action film still, sense of speed and scale" },
];

pub const COLOR_GRADES: &[CinemaOption] = &[
    CinemaOption { id: "naturel", label: "Natural", prompt: "natural color grade" },
    CinemaOption { id: "teal-orange", label: "Teal & Orange", prompt: "teal and orange color grade" },
    CinemaOption { id: "chaud", label: "Warm Amber", prompt: "warm amber color grade" },
    CinemaOption { id: "froid", label: "Cool Blue", prompt: "cool blue color grade" },
    CinemaOption { id: "desature", label: "Desaturated", prompt: "muted desaturated color grade" },
    CinemaOption { id: "bleach", label: "Bleach Bypass", prompt: "bleach bypass look, high contrast, low saturation" },
    CinemaOption { id: "pastel", label: "Pastel", prompt: "soft pastel color grade" },
];

pub const RELIGHT_PRESETS: &[RelightPreset] = &[
    RelightPreset { id: "gauche", label: "Key Left", instruction: "Relight the photo with a strong directional key light coming from the left: bright, crisp light on the left side of the subject and deep shadows falling right, dramatic chiaroscuro. Only the light changes: keep the same place, background, subject, face, pose, outfit and framing." },
    RelightPreset { id: "droite", label: "Key Right", instruction: "Relight the photo with a strong directional key light coming from the right: bright, crisp light on the right side of the subject and deep shadows falling left, dramatic chiaroscuro. Only the light changes: keep the same place, background, subject, face, pose, outfit and framing." },
    RelightPreset { id: "fenetre", label: "Window Daylight", instruction: "Relight the photo with bright, soft daylight coming from one side only, gradual fall-off into soft shadow, natural colours. Only the light changes: keep the same place, background, subject, face, pose, outfit and framing." },
    RelightPreset { id: "studio", label: "Studio 45° + Rim", instruction: "Relight the subject with punchy professional studio lighting: strong key at 45 degrees, bright rim light, dark background falloff. Do not add equipment or backdrop. Keep the same place, subject, face, pose, outfit and framing." },
    RelightPreset { id: "bleue", label: "Blue Hour", instruction: "Relight the photo to cool blue hour dusk light. Only the light changes: keep the same place, background, subject, face, pose, outfit and framing." },
    RelightPreset { id: "neon", label: "Club Neon", instruction: "Relight the photo with magenta and cyan neon light falling on the subject from both sides at night; do not add new signs or buildings. Keep the same place, subject, face, pose, outfit and framing." },
    RelightPreset { id: "bougie", label: "Candlelight", instruction: "Relight the photo with warm flickering candlelight falling on the subject, rest of the scene dimmer; do not add walls or candles. Keep the same place, subject, face, pose, outfit and framing." },
    RelightPreset { id: "or", label: "Golden Hour", instruction: "Relight the photo to warm golden hour sunlight with long soft shadows. Keep the person, pose, outfit and framing unchanged." },
    RelightPreset { id: "nuit", label: "Night Moonlight", instruction: "Turn the same scene into night time: soft cool moonlight, deep blue night sky, warm light only from existing sources. Keep exactly the same place, background, subject, pose, outfit and framing." },
    RelightPreset { id: "coucher", label: "Crimson Sunset", instruction: "Change the sky and light to a dramatic burning orange and crimson sunset. Keep the person, pose, outfit and framing unchanged." },
];

pub const CAMERA_MOTION_PRESETS: &[CameraMotionPreset] = &[
    CameraMotionPreset {
        id: "push-in", family: "camera", engine: "ltx_hq", label_de: "Push-In (Fahrt vorwärts)", label_en: "Push in", icon: "⇥",
        prompt: "The camera slowly and smoothly dollies forward toward the subject, steady cinematic push-in, ending closer on the face. {subject}",
        lora: Some(PresetLora { name: "ltx_camera/ltx-2-19b-lora-camera-control-dolly-in.safetensors", strength: 0.9 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "pull-out", family: "camera", engine: "wan_funcam", label_de: "Pull-Out Reveal", label_en: "Pull out reveal", icon: "⇤",
        prompt: "The subject stays in place facing the camera while the camera smoothly pulls back away, revealing the entire environment around the subject, cinematic. {subject}",
        lora: None, camera_pose: Some("Zoom Out"), two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "travelling-lateral", family: "camera", engine: "ltx_hq", label_de: "Seitliches Tracking", label_en: "Side tracking", icon: "⇆",
        prompt: "The camera trucks sideways to the left on a rail, moving parallel to the scene, background sliding past while the subject stays centered. {subject}",
        lora: Some(PresetLora { name: "ltx_camera/ltx-2-19b-lora-camera-control-dolly-left.safetensors", strength: 0.9 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "drone", family: "camera", engine: "ltx_hq", label_de: "Kran / Drohne hoch", label_en: "Jib up", icon: "⤒",
        prompt: "The camera rises smoothly on a jib, lifting above the subject and revealing the location from higher up. {subject}",
        lora: Some(PresetLora { name: "ltx_camera/ltx-2-19b-lora-camera-control-jib-up.safetensors", strength: 0.9 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "jib-down", family: "camera", engine: "ltx_hq", label_de: "Kran abwärts (2-Pass)", label_en: "Jib down", icon: "⤓",
        prompt: "The camera rises smoothly straight up above the subject, revealing the place from higher up. {subject}",
        lora: Some(PresetLora { name: "ltx_camera/ltx-2-19b-lora-camera-control-jib-up.safetensors", strength: 0.9 }),
        camera_pose: None,
        two_pass_followup: Some("The camera descends smoothly from high above down to eye level and settles on the subject, one continuous smooth crane move. {subject}"),
    },
    CameraMotionPreset {
        id: "fixe-vivant", family: "camera", engine: "ltx_hq", label_de: "Lebendiges Standbild", label_en: "Living still", icon: "▣",
        prompt: "Locked-off static camera. Only subtle natural motion: hair and clothes move slightly in the breeze, natural breathing, soft flickering ambient light. {subject}",
        lora: Some(PresetLora { name: "ltx_camera/ltx-2-19b-lora-camera-control-static.safetensors", strength: 0.9 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "epaule", family: "camera", engine: "ltx_hq", label_de: "Schulterkamera", label_en: "Handheld follow", icon: "✋",
        prompt: "Handheld camera follows the subject closely with natural slight shake, documentary style, intimate and energetic. {subject}",
        lora: None, camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "panoramique", family: "camera", engine: "ltx_hq", label_de: "Schwenk (Pan)", label_en: "Pan", icon: "↔",
        prompt: "The camera pans slowly from left to right across the scene and settles on the subject, smooth tripod pan. {subject}",
        lora: None, camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "orbite", family: "camera", engine: "wan21_hq", label_de: "360° Orbit", label_en: "360° orbit", icon: "↻",
        prompt: "0rb4it 360 degree orbit. The camera orbits all the way around the subject while the subject stays in place. {subject}",
        lora: Some(PresetLora { name: "wan_camera/wan21_i2v_remade_360_Orbit.safetensors", strength: 1.0 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "arc", family: "camera", engine: "wan21_hq", label_de: "Kamera-Bogen (Arc)", label_en: "Arc shot", icon: "◠",
        prompt: "34Ar2c arc shot. The camera moves in a short smooth arc from front-left to front-right, keeping the subject facing the lens. {subject}",
        lora: Some(PresetLora { name: "wan_camera/wan21_i2v_remade_Arc_shot.safetensors", strength: 1.0 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "crash-zoom", family: "camera", engine: "wan21_hq", label_de: "Crash Zoom In", label_en: "Crash zoom", icon: "⊕",
        prompt: "The video begins with a wide shot. Suddenly the camera performs a cr34sh crash zoom in effect, zooming rapidly onto the subject's face with whip motion blur. {subject}",
        lora: Some(PresetLora { name: "wan_camera/wan21_i2v_remade_crash_zoom_in.safetensors", strength: 1.0 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "crash-zoom-out", family: "camera", engine: "wan21_hq", label_de: "Crash Zoom Out", label_en: "Crash zoom out", icon: "⊖",
        prompt: "The video begins with a close-up. The cr34sh crash zoom out effect quickly pulls back to reveal the entire location. {subject}",
        lora: Some(PresetLora { name: "wan_camera/wan21_i2v_remade_crash_zoom_out.safetensors", strength: 1.0 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "bullet-time", family: "camera", engine: "wan21_hq", label_de: "Bullet Time", label_en: "Bullet time", icon: "⧗",
        prompt: "b4ll3t t1m3 bullet time shot. Action is frozen mid-air with suspended dust and fabric while the camera smoothly orbits around the frozen moment. {subject}",
        lora: Some(PresetLora { name: "wan_camera/wan21_i2v_remade_matrix_shot.safetensors", strength: 1.0 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "grue-haute", family: "camera", engine: "wan21_hq", label_de: "Overhead Kran", label_en: "Overhead crane", icon: "⊙",
        prompt: "cr4n3 crane over the head movement, the camera passes high above the subject. {subject}",
        lora: Some(PresetLora { name: "wan_camera/wan21_i2v_remade_crane_overhead.safetensors", strength: 1.0 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "dolly-zoom", family: "camera", engine: "wan21_hq", label_de: "Vertigo Dolly Zoom", label_en: "Dolly zoom", icon: "◎",
        prompt: "d011Ye33ect dolly effect. The camera slowly zooms out while dollying forward, keeping the face the same size while the background stretches dramatically. {subject}",
        lora: Some(PresetLora { name: "wan_camera/wan21_i2v_remade_dolly_25_epochs.safetensors", strength: 1.0 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "explode", family: "effect", engine: "wan21", label_de: "Explosion Hintergrund", label_en: "Explode", icon: "💥",
        prompt: "3xp105ion huge explosion behind the subject, debris and fire, subject stands firm. {subject}",
        lora: Some(PresetLora { name: "wan_effects/wan21_i2v_remade_explode_30_epochs.safetensors", strength: 1.0 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "electrify", family: "effect", engine: "wan21_hq", label_de: "Elektrisiert", label_en: "Electrify", icon: "⚡",
        prompt: "The subject is suddenly struck by e13c7r1c electricity, arcs of glowing lightning crackling across the silhouette. {subject}",
        lora: Some(PresetLora { name: "wan_effects/wan21_i2v_remade_electrify_50_epochs.safetensors", strength: 1.0 }),
        camera_pose: None, two_pass_followup: None,
    },
    CameraMotionPreset {
        id: "rotate", family: "effect", engine: "wan21_hq", label_de: "360° Drehung", label_en: "360° spin", icon: "🔄",
        prompt: "The subject performs a r0t4tion 360 degrees rotation, turning around a full circle and facing the camera again. {subject}",
        lora: Some(PresetLora { name: "wan_effects/wan21_i2v_remade_rotate_20_epochs.safetensors", strength: 1.0 }),
        camera_pose: None, two_pass_followup: None,
    },
];

/// Perceptual RGB named-color table (`cinema.ts`) — diffusion models respond better to color names than hex strings.
const NAMED_COLORS: &[(&str, i32, i32, i32)] = &[
    ("black", 15, 15, 18), ("charcoal", 54, 57, 64), ("slate grey", 112, 128, 144),
    ("silver", 192, 192, 196), ("white", 245, 245, 240), ("ivory", 240, 232, 210),
    ("beige", 214, 196, 160), ("sand", 194, 170, 120), ("tan", 170, 130, 90),
    ("brown", 110, 70, 40), ("chocolate", 70, 40, 25), ("burgundy", 110, 20, 40),
    ("crimson", 190, 20, 50), ("red", 220, 40, 40), ("coral", 250, 120, 100),
    ("dusty rose", 200, 140, 145), ("pink", 245, 160, 190), ("magenta", 210, 40, 160),
    ("plum", 110, 50, 100), ("lavender", 180, 160, 220), ("violet", 130, 70, 200),
    ("navy", 25, 35, 80), ("cobalt blue", 30, 80, 190), ("sky blue", 120, 180, 230),
    ("cyan", 40, 200, 220), ("teal", 20, 120, 125), ("emerald", 20, 140, 90),
    ("olive", 110, 115, 50), ("sage green", 150, 170, 130), ("lime", 170, 220, 60),
    ("mustard", 205, 160, 40), ("gold", 220, 175, 60), ("amber", 240, 150, 30),
    ("orange", 245, 120, 30), ("rust", 170, 80, 40),
];

/// Converts `#rrggbb` into the nearest perceptual English color name.
pub fn named_color(hex: &str) -> &'static str {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return "charcoal";
    }
    let r = i32::from_str_radix(&h[0..2], 16).unwrap_or(0);
    let g = i32::from_str_radix(&h[2..4], 16).unwrap_or(0);
    let b = i32::from_str_radix(&h[4..6], 16).unwrap_or(0);
    let mut best = NAMED_COLORS[0].0;
    let mut best_dist = i64::MAX;
    for &(name, cr, cg, cb) in NAMED_COLORS {
        let dr = (cr - r) as i64;
        let dg = (cg - g) as i64;
        let db = (cb - b) as i64;
        let dist = 2 * dr * dr + 4 * dg * dg + 3 * db * db;
        if dist < best_dist {
            best_dist = dist;
            best = name;
        }
    }
    best
}

fn pick_option<'a>(list: &'a [CinemaOption], id: &str) -> &'a CinemaOption {
    list.iter().find(|o| o.id == id).unwrap_or(&list[0])
}

/// Composes a natural English photography/cinema prompt sentence from a visual [`ShotCard`].
/// Optionally overrides lighting (for 4-light sweeps).
pub fn compose_shot_card(card: &ShotCard, light_override: Option<&str>) -> String {
    let mut parts: Vec<String> = Vec::new();
    let scene_clean = card.scene.trim().trim_end_matches(['.', ' ']);
    if !scene_clean.is_empty() {
        parts.push(scene_clean.to_string());
    }
    parts.push(pick_option(FRAMINGS, &card.framing).prompt.to_string());
    let focal = if FOCAL_LENGTHS.contains(&card.focal_length.as_str()) {
        card.focal_length.as_str()
    } else {
        "50mm"
    };
    parts.push(format!(
        "shot on {} with a {} {} {}",
        pick_option(CAMERA_BODIES, &card.camera_body).prompt,
        focal,
        pick_option(LENS_OPTICS, &card.lens_optic).prompt,
        pick_option(APERTURES, &card.aperture).prompt
    ));
    let light_id = light_override.unwrap_or(&card.lighting);
    parts.push(pick_option(LIGHTINGS, light_id).prompt.to_string());
    parts.push(pick_option(FILM_STOCKS, &card.film_stock).prompt.to_string());
    parts.push(format!(
        "{}, {}",
        pick_option(MOODS, &card.mood).prompt,
        pick_option(COLOR_GRADES, &card.color_grade).prompt
    ));

    if !card.palette.is_empty() {
        let mut seen = HashSet::new();
        let mut names = Vec::new();
        for hex in card.palette.iter().take(8) {
            let n = named_color(hex);
            if seen.insert(n) {
                names.push(n);
            }
        }
        if !names.is_empty() {
            parts.push(format!("color palette of {}", names.join(", ")));
        }
    }

    let mut sentence = format!("{}.", parts.join(". "));
    if let Some(subj) = card.subject_pronoun.as_deref().filter(|s| !s.trim().is_empty()) {
        sentence = sentence.replace("the subject", subj.trim());
    }
    sentence
}

/// Composes a 4-light sweep (`Golden Hour`, `Blue Hour`, `Neon`, `Chiaroscuro`) for one [`ShotCard`].
pub fn compose_four_light_sweep(card: &ShotCard) -> Vec<(String, String)> {
    LIGHTING_SWEEP_4
        .iter()
        .map(|&light| (light.to_string(), compose_shot_card(card, Some(light))))
        .collect()
}

/// Loads and caches all 56 curated studio looks embedded from `data/looks.json`.
pub fn studio_looks() -> &'static [StudioLook] {
    static CACHE: OnceLock<Vec<StudioLook>> = OnceLock::new();
    CACHE.get_or_init(|| serde_json::from_str(LOOKS_JSON).unwrap_or_default())
}

/// Finds a single look by ID.
pub fn find_look(id: &str) -> Option<&'static StudioLook> {
    studio_looks().iter().find(|l| l.id == id)
}

/// Filters looks by optional query string and/or family.
pub fn filter_looks(query: Option<&str>, family: Option<&str>) -> Vec<&'static StudioLook> {
    let q = query.unwrap_or("").trim().to_ascii_lowercase();
    let fam = family.unwrap_or("").trim().to_ascii_lowercase();
    studio_looks()
        .iter()
        .filter(|l| {
            let fam_ok = fam.is_empty() || l.famille.to_ascii_lowercase().contains(&fam);
            let q_ok = q.is_empty()
                || l.id.to_ascii_lowercase().contains(&q)
                || l.label.to_ascii_lowercase().contains(&q)
                || l.en.to_ascii_lowercase().contains(&q)
                || l.consigne.to_ascii_lowercase().contains(&q);
            fam_ok && q_ok
        })
        .collect()
}

/// Returns a complete JSON catalog of all Shot-Card options, 56 looks, relight & motion presets.
pub fn full_catalog_json() -> serde_json::Value {
    serde_json::json!({
        "camera_bodies": CAMERA_BODIES,
        "lens_optics": LENS_OPTICS,
        "focal_lengths": FOCAL_LENGTHS,
        "apertures": APERTURES,
        "framings": FRAMINGS,
        "lightings": LIGHTINGS,
        "lighting_sweep_4": LIGHTING_SWEEP_4,
        "film_stocks": FILM_STOCKS,
        "moods": MOODS,
        "color_grades": COLOR_GRADES,
        "relight_presets": RELIGHT_PRESETS,
        "camera_motion_presets": CAMERA_MOTION_PRESETS,
        "looks_count": studio_looks().len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_all_56_looks() {
        let looks = studio_looks();
        assert_eq!(looks.len(), 56);
        assert!(find_look("etal").is_some());
        assert!(find_look("manga").is_some());
    }

    #[test]
    fn composes_director_prompt_and_colors() {
        assert_eq!(named_color("#14787d"), "teal");
        assert_eq!(named_color("#f5781e"), "orange");
        let card = ShotCard {
            scene: "DJ performing under laser beams in an underground warehouse".into(),
            camera_body: "cine-num".into(),
            lens_optic: "anamorphique".into(),
            focal_length: "35mm".into(),
            aperture: "f1.4".into(),
            framing: "americain".into(),
            lighting: "neon".into(),
            film_stock: "cine-500".into(),
            mood: "clip".into(),
            color_grade: "teal-orange".into(),
            palette: vec!["#14787d".into(), "#f5781e".into()],
            subject_pronoun: None,
        };
        let prompt = compose_shot_card(&card, None);
        assert!(prompt.contains("anamorphic lens"));
        assert!(prompt.contains("teal and orange color grade"));
        assert!(prompt.contains("color palette of teal, orange"));
        let sweep = compose_four_light_sweep(&card);
        assert_eq!(sweep.len(), 4);
    }
}
