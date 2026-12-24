use glam::{Mat4, Quat, Vec2, Vec3};
use glow::HasContext;
use wasm_bindgen::JsCast;

use crate::camera::ValorantCamera;
use crate::modes::{
    ExerciseMode, ExerciseState, HOLD_WALL_INNER_X, SWITCH_GUIDE_TOLERANCE_DEG, SWITCH_TRACE_TTL,
};
use crate::palette::ArenaAccent;
use crate::visuals::{target_highlight, target_tint};

use materials::{rgb, GridStyle, Material};
use mesh::{create_cube_mesh, create_fullscreen_triangle, create_sphere_mesh, Mesh};
use shaders::{compile_program, BG_FRAG_SRC, BG_VERT_SRC, MESH_FRAG_SRC, MESH_VERT_SRC};
use uniforms::{BgUniforms, MeshUniforms};

mod materials;
mod mesh;
mod shaders;
mod uniforms;

pub struct GlRenderer {
    gl: glow::Context,
    mesh_prog: glow::Program,
    bg_prog: glow::Program,
    mesh_uniforms: MeshUniforms,
    bg_uniforms: BgUniforms,
    sphere: Mesh,
    cube: Mesh,
    bg_vao: glow::VertexArray,
    _bg_vbo: glow::Buffer,
    width: i32,
    height: i32,
}

impl GlRenderer {
    pub fn new(canvas: &web_sys::HtmlCanvasElement) -> Result<Self, String> {
        let context = canvas
            .get_context("webgl2")
            .map_err(|e| format!("Failed to get webgl2 context: {e:?}"))?
            .ok_or_else(|| "WebGL2 context unavailable".to_string())?;
        let webgl2: web_sys::WebGl2RenderingContext = context
            .dyn_into()
            .map_err(|_| "Context is not WebGl2RenderingContext".to_string())?;
        let gl = glow::Context::from_webgl2_context(webgl2);

        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);

            let mesh_prog = compile_program(&gl, MESH_VERT_SRC, MESH_FRAG_SRC)?;
            let bg_prog = compile_program(&gl, BG_VERT_SRC, BG_FRAG_SRC)?;
            let mesh_uniforms = MeshUniforms {
                mvp: gl.get_uniform_location(mesh_prog, "u_mvp"),
                model: gl.get_uniform_location(mesh_prog, "u_model"),
                color: gl.get_uniform_location(mesh_prog, "u_color"),
                rim: gl.get_uniform_location(mesh_prog, "u_rim"),
                eye: gl.get_uniform_location(mesh_prog, "u_eye"),
                emissive: gl.get_uniform_location(mesh_prog, "u_emissive"),
                alpha: gl.get_uniform_location(mesh_prog, "u_alpha"),
                fog_color: gl.get_uniform_location(mesh_prog, "u_fog_color"),
                fog_density: gl.get_uniform_location(mesh_prog, "u_fog_density"),
                grid_color: gl.get_uniform_location(mesh_prog, "u_grid_color"),
                grid_minor: gl.get_uniform_location(mesh_prog, "u_grid_minor"),
                grid_major: gl.get_uniform_location(mesh_prog, "u_grid_major"),
                grid_intensity: gl.get_uniform_location(mesh_prog, "u_grid_intensity"),
                grid_fade: gl.get_uniform_location(mesh_prog, "u_grid_fade"),
            };
            let bg_uniforms = BgUniforms {
                inv_vp: gl.get_uniform_location(bg_prog, "u_inv_vp"),
                eye: gl.get_uniform_location(bg_prog, "u_eye"),
                top: gl.get_uniform_location(bg_prog, "u_top"),
                horizon: gl.get_uniform_location(bg_prog, "u_horizon"),
                glow: gl.get_uniform_location(bg_prog, "u_glow"),
            };
            let sphere = create_sphere_mesh(&gl, 20, 32)?;
            let cube = create_cube_mesh(&gl)?;
            let (bg_vao, bg_vbo) = create_fullscreen_triangle(&gl)?;

            let width = canvas.width().max(1) as i32;
            let height = canvas.height().max(1) as i32;
            gl.viewport(0, 0, width, height);

            Ok(Self {
                gl,
                mesh_prog,
                bg_prog,
                mesh_uniforms,
                bg_uniforms,
                sphere,
                cube,
                bg_vao,
                _bg_vbo: bg_vbo,
                width,
                height,
            })
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width.max(1) as i32;
        self.height = height.max(1) as i32;
        unsafe {
            self.gl.viewport(0, 0, self.width, self.height);
        }
    }

    pub fn aspect(&self) -> f32 {
        self.width as f32 / self.height.max(1) as f32
    }

    pub fn render(&self, camera: &ValorantCamera, state: &ExerciseState) {
        let gl = &self.gl;
        let vp = camera.projection_matrix(self.aspect()) * camera.view_matrix();

        unsafe {
            gl.clear_color(0.02, 0.03, 0.05, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);

            // Procedural sky gradient. It is drawn first without depth so it
            // fills the void above the arena walls.
            gl.disable(glow::DEPTH_TEST);
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
            gl.use_program(Some(self.bg_prog));

            let inv_vp = vp.inverse();
            gl.uniform_matrix_4_f32_slice(
                self.bg_uniforms.inv_vp.as_ref(),
                false,
                &inv_vp.to_cols_array(),
            );
            gl.uniform_3_f32(
                self.bg_uniforms.eye.as_ref(),
                camera.position.x,
                camera.position.y,
                camera.position.z,
            );
            // Background accent tones follow the player's target colour so
            // the arena and the menu accent stay in the same family.
            let palette = ArenaAccent::from_target(state.target_color);
            let top = rgb(0x04070c);
            let horizon = palette.horizon;
            let glow_color = palette.glow;
            gl.uniform_3_f32(self.bg_uniforms.top.as_ref(), top.x, top.y, top.z);
            gl.uniform_3_f32(
                self.bg_uniforms.horizon.as_ref(),
                horizon.x,
                horizon.y,
                horizon.z,
            );
            gl.uniform_3_f32(
                self.bg_uniforms.glow.as_ref(),
                glow_color.x,
                glow_color.y,
                glow_color.z,
            );

            gl.bind_vertex_array(Some(self.bg_vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_vertex_array(None);

            gl.depth_mask(true);
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);

            gl.use_program(Some(self.mesh_prog));
            self.set_eye(camera.position);
            let fog = palette.fog;
            gl.uniform_3_f32(self.mesh_uniforms.fog_color.as_ref(), fog.x, fog.y, fog.z);
            gl.uniform_1_f32(self.mesh_uniforms.fog_density.as_ref(), 0.022);

            let floor = Material::floor(
                rgb(0x0a1019),
                GridStyle {
                    color: palette.grid,
                    minor_scale: 2.0,
                    major_scale: 10.0,
                    intensity: 0.50,
                    fade: Vec2::new(13.0, 21.0),
                },
            );
            let back_wall = Material::solid(rgb(0x162333), 0.0);
            let side_wall = Material::solid(rgb(0x1a2a3c), 0.0);
            let trim = Material::glow(palette.trim, 0.12);
            let seam = Material::solid(rgb(0x101c2a), 0.0);
            let accent = Material::glow(palette.accent, 0.20);
            let cover = Material::solid(rgb(0x1d2a3b), 0.15);

            // Arena floor, backstop and side walls.
            self.draw_cube(
                vp,
                Vec3::new(0.0, -0.25, -8.0),
                Vec3::new(28.0, 0.5, 28.0),
                floor,
            );
            self.draw_cube(
                vp,
                Vec3::new(0.0, 4.0, -19.5),
                Vec3::new(28.0, 8.5, 0.6),
                back_wall,
            );
            for side in [-1.0, 1.0] {
                self.draw_cube(
                    vp,
                    Vec3::new(side * 12.5, 4.0, -8.0),
                    Vec3::new(0.6, 8.5, 26.0),
                    side_wall,
                );
            }

            // Architecture details: baseboards, top trims, panel seams and a
            // thin teal strip so the back wall reads as a built structure.
            self.draw_cube(
                vp,
                Vec3::new(0.0, 0.11, -19.16),
                Vec3::new(26.0, 0.22, 0.05),
                trim,
            );
            self.draw_cube(
                vp,
                Vec3::new(0.0, 8.16, -19.16),
                Vec3::new(26.0, 0.16, 0.05),
                trim,
            );
            self.draw_cube(
                vp,
                Vec3::new(0.0, 0.36, -19.14),
                Vec3::new(26.0, 0.12, 0.04),
                accent,
            );
            for x in [-8.0, -4.0, 0.0, 4.0, 8.0] {
                self.draw_cube(
                    vp,
                    Vec3::new(x, 4.1, -19.16),
                    Vec3::new(0.06, 8.2, 0.04),
                    seam,
                );
            }
            for side in [-1.0, 1.0] {
                let inner_x = side * 12.17;
                self.draw_cube(
                    vp,
                    Vec3::new(inner_x, 0.11, -8.0),
                    Vec3::new(0.05, 0.22, 26.0),
                    trim,
                );
                self.draw_cube(
                    vp,
                    Vec3::new(inner_x, 8.16, -8.0),
                    Vec3::new(0.05, 0.16, 26.0),
                    trim,
                );
                // Mid-height rail: breaks the large side surfaces and adds
                // perspective depth without competing with the targets.
                self.draw_cube(
                    vp,
                    Vec3::new(inner_x, 3.05, -8.0),
                    Vec3::new(0.05, 0.08, 26.0),
                    trim,
                );
                for z in [-18.0, -14.0, -10.0, -6.0, -2.0, 2.0] {
                    self.draw_cube(
                        vp,
                        Vec3::new(inner_x, 4.1, z),
                        Vec3::new(0.04, 8.2, 0.06),
                        seam,
                    );
                }
            }

            // Tactical cover walls (Angle Hold).
            for wall in &state.walls {
                let (center, size) = wall.center_and_size();
                self.draw_cube(vp, center, size, cover);
            }
            if state.mode == ExerciseMode::Hold {
                // Thin teal strip on each inner edge so the held angle reads
                // as a deliberate corner instead of a plain block.
                for side in [-1.0, 1.0] {
                    self.draw_cube(
                        vp,
                        Vec3::new(side * HOLD_WALL_INNER_X, 2.1, -8.67),
                        Vec3::new(0.05, 4.2, 0.04),
                        accent,
                    );
                }
            }

            // Targets. The player can repaint them from the menu, so every
            // variant is derived from `state.target_color`: time pressure reads
            // as brightness and "this one counts" as a bright wash of the same
            // hue, never as a fixed accent that could clash with the choice.
            for target in &state.targets {
                let base = state.target_color;
                // Priority Switch runs its timer on the highlighted bot only;
                // Angle Hold exposes a single target.
                let timed_duel = state.duel_window_state().is_some()
                    && (state.mode != ExerciseMode::PrioritySwitch || target.is_highlighted);
                let color = if timed_duel {
                    target_tint(base, state.duel_danger())
                } else if target.is_highlighted {
                    target_highlight(base)
                } else if let Some(ttl) = target.ttl {
                    let urgency = (target.age / ttl).clamp(0.0, 1.0);
                    target_tint(base, urgency)
                } else if matches!(
                    state.mode,
                    ExerciseMode::Switching | ExerciseMode::PrioritySwitch
                ) {
                    base * 0.55
                } else {
                    base
                };
                let rim = if target.is_highlighted { 0.9 } else { 0.5 };
                self.draw_sphere(vp, target.pos, target.radius, Material::solid(color, rim));
            }

            // Switching: the guide is a permanent channel from the bot that was
            // just cleared to the new highlight, kept until the next hit swaps
            // it for a fresh one. Its width mirrors the angular tolerance the
            // engine enforces. Priority Switch keeps its short-lived thin tracer.
            if matches!(
                state.mode,
                ExerciseMode::Switching | ExerciseMode::PrioritySwitch
            ) {
                if let Some(trace) = state.switch_trace {
                    let color = if state.mode == ExerciseMode::Switching && state.switch_guide_off()
                    {
                        // Off the channel: red is the cue that points are draining.
                        Vec3::new(1.0, 0.24, 0.30)
                    } else {
                        target_highlight(state.target_color)
                    };
                    gl.enable(glow::BLEND);
                    gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
                    gl.depth_mask(false);

                    if state.mode == ExerciseMode::Switching {
                        let eye = camera.position;
                        let u = trace.from - eye;
                        let v = trace.to - eye;
                        let normal = u.cross(v).normalize_or_zero();
                        let half_tan = SWITCH_GUIDE_TOLERANCE_DEG.to_radians().tan();
                        if normal.length_squared() > 0.5 {
                            let side_from = u.normalize().cross(normal).normalize();
                            let side_to = v.normalize().cross(normal).normalize();
                            let from_lo = trace.from - side_from * (u.length() * half_tan);
                            let from_hi = trace.from + side_from * (u.length() * half_tan);
                            let to_lo = trace.to - side_to * (v.length() * half_tan);
                            let to_hi = trace.to + side_to * (v.length() * half_tan);
                            for (a, b) in [(from_lo, to_lo), (from_hi, to_hi)] {
                                self.draw_line(
                                    vp,
                                    a,
                                    b,
                                    0.03,
                                    Material::glow(color, 0.45).with_alpha(0.55),
                                );
                            }
                        }
                        self.draw_line(
                            vp,
                            trace.from,
                            trace.to,
                            0.022,
                            Material::glow(color, 0.45).with_alpha(0.4),
                        );
                    } else {
                        let progress = (trace.age / SWITCH_TRACE_TTL).clamp(0.0, 1.0);
                        let alpha = 1.0 - progress;
                        self.draw_line(
                            vp,
                            trace.from,
                            trace.to,
                            0.035,
                            Material::glow(color, 0.45).with_alpha(alpha),
                        );
                    }

                    gl.depth_mask(true);
                    gl.disable(glow::BLEND);
                }
            }

            // Wall impact markers for missed shots (hits are audio-only).
            for imp in &state.impacts {
                self.draw_sphere(
                    vp,
                    imp.pos,
                    0.055,
                    Material::solid(Vec3::new(1.0, 0.72, 0.24), 1.0),
                );
            }
        }
    }

    unsafe fn set_eye(&self, eye: Vec3) {
        self.gl
            .uniform_3_f32(self.mesh_uniforms.eye.as_ref(), eye.x, eye.y, eye.z);
    }

    unsafe fn draw_cube(&self, vp: Mat4, center: Vec3, size: Vec3, material: Material) {
        let model = Mat4::from_translation(center) * Mat4::from_scale(size);
        self.draw_mesh(&self.cube, vp, model, material);
    }

    unsafe fn draw_sphere(&self, vp: Mat4, center: Vec3, radius: f32, material: Material) {
        let model = Mat4::from_translation(center) * Mat4::from_scale(Vec3::splat(radius));
        self.draw_mesh(&self.sphere, vp, model, material);
    }

    /// Draws a thin rod as a world-space line. The shared unit cube is scaled
    /// to `thickness x length x thickness` and rotated so its local Y axis
    /// points from `from` to `to`.
    unsafe fn draw_line(&self, vp: Mat4, from: Vec3, to: Vec3, thickness: f32, material: Material) {
        let delta = to - from;
        let length = delta.length();
        if length <= 1e-4 {
            return;
        }
        let rotation = Quat::from_rotation_arc(Vec3::Y, delta / length);
        let model = Mat4::from_scale_rotation_translation(
            Vec3::new(thickness, length, thickness),
            rotation,
            (from + to) * 0.5,
        );
        self.draw_mesh(&self.cube, vp, model, material);
    }

    unsafe fn draw_mesh(&self, mesh: &Mesh, vp: Mat4, model: Mat4, material: Material) {
        let gl = &self.gl;
        let mvp = vp * model;

        gl.uniform_matrix_4_f32_slice(self.mesh_uniforms.mvp.as_ref(), false, &mvp.to_cols_array());
        gl.uniform_matrix_4_f32_slice(
            self.mesh_uniforms.model.as_ref(),
            false,
            &model.to_cols_array(),
        );
        gl.uniform_3_f32(
            self.mesh_uniforms.color.as_ref(),
            material.color.x,
            material.color.y,
            material.color.z,
        );
        gl.uniform_1_f32(self.mesh_uniforms.rim.as_ref(), material.rim);
        gl.uniform_1_f32(self.mesh_uniforms.emissive.as_ref(), material.emissive);
        gl.uniform_1_f32(self.mesh_uniforms.alpha.as_ref(), material.alpha);

        let grid = material.grid.unwrap_or(GridStyle {
            color: Vec3::ZERO,
            minor_scale: 1.0,
            major_scale: 1.0,
            intensity: 0.0,
            fade: Vec2::ZERO,
        });
        gl.uniform_3_f32(
            self.mesh_uniforms.grid_color.as_ref(),
            grid.color.x,
            grid.color.y,
            grid.color.z,
        );
        gl.uniform_1_f32(self.mesh_uniforms.grid_minor.as_ref(), grid.minor_scale);
        gl.uniform_1_f32(self.mesh_uniforms.grid_major.as_ref(), grid.major_scale);
        gl.uniform_1_f32(self.mesh_uniforms.grid_intensity.as_ref(), grid.intensity);
        gl.uniform_2_f32(
            self.mesh_uniforms.grid_fade.as_ref(),
            grid.fade.x,
            grid.fade.y,
        );

        gl.bind_vertex_array(Some(mesh.vao));
        gl.draw_elements(glow::TRIANGLES, mesh.index_count, glow::UNSIGNED_SHORT, 0);
        gl.bind_vertex_array(None);
    }
}
