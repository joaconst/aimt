use glam::Vec3;
use serde::Serialize;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

use crate::beat::{analyze_track as analyze_pcm, BeatAnalysis};
use crate::camera::ValorantCamera;
use crate::modes::{ExerciseMode, ExerciseState, FrameEvents, HudSnapshot};
use crate::physics::{PlayerPhysics, PLAYER_EYE_HEIGHT};
use crate::renderer::GlRenderer;

/// Analyzes mono PCM samples (`f32`, range -1..1) and returns the detected
/// tempo, beat grid and strengths: `{ bpm, offset_ms, duration, beats }`.
#[wasm_bindgen]
pub fn analyze_track(samples: &[f32], sample_rate: u32) -> Result<JsValue, JsValue> {
    let analysis: BeatAnalysis = analyze_pcm(samples, sample_rate);
    serde_wasm_bindgen::to_value(&analysis).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[derive(Serialize)]
struct TickOutput {
    hud: HudSnapshot,
    events: FrameEvents,
}

#[wasm_bindgen]
pub struct AimEngine {
    camera: ValorantCamera,
    physics: PlayerPhysics,
    state: ExerciseState,
    renderer: GlRenderer,
}

#[wasm_bindgen]
impl AimEngine {
    /// Initializes the WebGL2 renderer and Valorant 1:1 camera on the given `<canvas>` element ID.
    #[wasm_bindgen(constructor)]
    pub fn new(canvas_id: &str) -> Result<AimEngine, JsValue> {
        let window = web_sys::window().ok_or_else(|| JsValue::from_str("No window"))?;
        let document = window
            .document()
            .ok_or_else(|| JsValue::from_str("No document"))?;
        let elem = document
            .get_element_by_id(canvas_id)
            .ok_or_else(|| JsValue::from_str(&format!("Canvas '{canvas_id}' not found")))?;
        let canvas: web_sys::HtmlCanvasElement = elem
            .dyn_into()
            .map_err(|_| JsValue::from_str("Element is not an HtmlCanvasElement"))?;

        let renderer = GlRenderer::new(&canvas).map_err(|e| JsValue::from_str(&e))?;
        let spawn = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
        let seed = (js_sys::Date::now() as u64) ^ 0xA5A5_5A5A_1234_5678;

        Ok(Self {
            camera: ValorantCamera::new(spawn),
            physics: PlayerPhysics::new(
                spawn,
                Vec3::new(-9.0, 0.0, -3.5),
                Vec3::new(9.0, 5.0, 3.5),
            ),
            state: ExerciseState::new(seed),
            renderer,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
    }

    /// Updates Valorant sensitivity directly without arbitrary scaling factors.
    pub fn set_sensitivity(&mut self, sensitivity: f32) {
        self.camera.set_sensitivity(sensitivity);
    }

    pub fn get_sensitivity(&self) -> f32 {
        self.camera.sensitivity
    }

    pub fn set_mode(&mut self, mode_id: &str, counter_strafe_enabled: bool) {
        let mode = ExerciseMode::from_str_id(mode_id);
        self.state.setup_mode(mode, counter_strafe_enabled);
        self.physics.bounds_min = Vec3::new(-9.0, 0.0, -3.5);
        self.physics.bounds_max = Vec3::new(9.0, 5.0, 3.5);
        let spawn = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
        self.physics.reset(spawn);
        self.camera.position = spawn;
        self.camera.reset_angles();
    }

    pub fn set_counter_strafe(&mut self, enabled: bool) {
        self.state.counter_strafe_enabled = enabled;
    }

    /// Rhythm mode: rebuilds the generated level from beat times and
    /// strengths (the frontend applies its offset/BPM tweaks beforehand).
    pub fn set_beatmap(&mut self, bpm: f32, times: Vec<f32>, strengths: Vec<f32>, duration: f32) {
        self.state.set_beatmap(bpm, &times, &strengths, duration);
    }

    pub fn has_beatmap(&self) -> bool {
        self.state.has_beatmap()
    }

    /// Drops the loaded rhythm level and cancels an active Beat round.
    pub fn clear_beatmap(&mut self) {
        self.state.clear_beatmap();
    }

    /// Sets the song position (seconds) used as the rhythm clock.
    pub fn set_song_time(&mut self, seconds: f32) {
        self.state.set_song_time(seconds);
    }

    /// Sets the round length in seconds (clamped by the engine).
    pub fn set_duration(&mut self, seconds: f32) {
        self.state.set_duration(seconds);
    }

    pub fn get_duration(&self) -> f32 {
        self.state.duration
    }

    /// Tints the targets (bots). Components are clamped to 0..1; the UI passes
    /// the Valorant preset colour it picked.
    pub fn set_target_color(&mut self, r: f32, g: f32, b: f32) {
        self.state.set_target_color(Vec3::new(r, g, b));
    }

    pub fn start_session(&mut self) {
        self.state.start_session();
    }

    pub fn reset_session(&mut self) {
        self.state.reset_session();
        let spawn = Vec3::new(0.0, PLAYER_EYE_HEIGHT, 0.0);
        self.physics.reset(spawn);
        self.camera.position = spawn;
        self.camera.reset_angles();
    }

    /// Advances one frame: applies raw mouse deltas (dx, dy), steps A-D physics,
    /// runs raycast/target logic, renders WebGL2 scene, and returns HUD + event flags.
    pub fn tick(
        &mut self,
        dt_sec: f32,
        dx: f32,
        dy: f32,
        keys_mask: u8,
        mouse_down: bool,
        mouse_just_pressed: bool,
    ) -> Result<JsValue, JsValue> {
        self.camera.apply_mouse_delta(dx, dy);

        if self.state.mode.allows_movement() {
            self.physics.step(
                dt_sec,
                keys_mask,
                self.camera.forward_xz(),
                self.camera.right_xz(),
                false,
                &self.state.walls,
            );
            self.camera.position = self.physics.position;
        } else {
            self.physics.velocity_xz = Vec3::ZERO;
        }

        let events = self.state.step(
            dt_sec,
            self.camera.position,
            self.camera.forward(),
            &self.physics,
            mouse_down,
            mouse_just_pressed,
        );

        self.renderer.render(&self.camera, &self.state);

        let out = TickOutput {
            hud: self.state.snapshot(&self.physics),
            events,
        };
        serde_wasm_bindgen::to_value(&out).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Renders the current scene without advancing game logic (used while paused/menu open).
    pub fn render_idle(&self) {
        self.renderer.render(&self.camera, &self.state);
    }

    pub fn get_hud_state(&self) -> Result<JsValue, JsValue> {
        let hud = self.state.snapshot(&self.physics);
        serde_wasm_bindgen::to_value(&hud).map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
