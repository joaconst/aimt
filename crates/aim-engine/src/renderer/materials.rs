use glam::{Vec2, Vec3};

#[derive(Clone, Copy)]
pub(super) struct GridStyle {
    pub(super) color: Vec3,
    pub(super) minor_scale: f32,
    pub(super) major_scale: f32,
    pub(super) intensity: f32,
    pub(super) fade: Vec2,
}

#[derive(Clone, Copy)]
pub(super) struct Material {
    pub(super) color: Vec3,
    pub(super) rim: f32,
    pub(super) emissive: f32,
    /// 1.0 for every opaque mesh; the Switching trace lowers it to fade out.
    pub(super) alpha: f32,
    pub(super) grid: Option<GridStyle>,
}

impl Material {
    pub(super) fn solid(color: Vec3, rim: f32) -> Self {
        Self {
            color,
            rim,
            emissive: 0.0,
            alpha: 1.0,
            grid: None,
        }
    }

    pub(super) fn glow(color: Vec3, emissive: f32) -> Self {
        Self {
            color,
            rim: 0.0,
            emissive,
            alpha: 1.0,
            grid: None,
        }
    }

    pub(super) fn floor(color: Vec3, grid: GridStyle) -> Self {
        Self {
            color,
            rim: 0.0,
            emissive: 0.0,
            alpha: 1.0,
            grid: Some(grid),
        }
    }

    pub(super) fn with_alpha(mut self, alpha: f32) -> Self {
        self.alpha = alpha.clamp(0.0, 1.0);
        self
    }
}

pub(super) fn rgb(hex: u32) -> Vec3 {
    Vec3::new(
        ((hex >> 16) & 0xff) as f32 / 255.0,
        ((hex >> 8) & 0xff) as f32 / 255.0,
        (hex & 0xff) as f32 / 255.0,
    )
}
