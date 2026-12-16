/// Cached uniform locations so no GL string lookups happen per frame/draw.
pub(super) struct MeshUniforms {
    pub(super) mvp: Option<glow::UniformLocation>,
    pub(super) model: Option<glow::UniformLocation>,
    pub(super) color: Option<glow::UniformLocation>,
    pub(super) rim: Option<glow::UniformLocation>,
    pub(super) eye: Option<glow::UniformLocation>,
    pub(super) emissive: Option<glow::UniformLocation>,
    pub(super) alpha: Option<glow::UniformLocation>,
    pub(super) fog_color: Option<glow::UniformLocation>,
    pub(super) fog_density: Option<glow::UniformLocation>,
    pub(super) grid_color: Option<glow::UniformLocation>,
    pub(super) grid_minor: Option<glow::UniformLocation>,
    pub(super) grid_major: Option<glow::UniformLocation>,
    pub(super) grid_intensity: Option<glow::UniformLocation>,
    pub(super) grid_fade: Option<glow::UniformLocation>,
}

pub(super) struct BgUniforms {
    pub(super) inv_vp: Option<glow::UniformLocation>,
    pub(super) eye: Option<glow::UniformLocation>,
    pub(super) top: Option<glow::UniformLocation>,
    pub(super) horizon: Option<glow::UniformLocation>,
    pub(super) glow: Option<glow::UniformLocation>,
}
