use glam::Vec3;

/// Tint for a live target. `heat` is 0.0 right when it appears and 1.0 when its
/// reaction window is about to close: the target starts lit towards white and
/// deepens into the chosen hue, so time pressure reads on any colour instead of
/// relying on a fixed red-to-orange ramp.
pub fn target_tint(base: Vec3, heat: f32) -> Vec3 {
    let t = heat.clamp(0.0, 1.0);
    base.lerp(Vec3::ONE, 0.32).lerp(base * 0.62, t)
}

/// The target that currently counts (Switching). It has to be unmistakable
/// against its neighbours whatever hue the player picked, so the highlight is a
/// bright wash of the same colour instead of a fixed accent that could collide
/// with a custom base.
pub fn target_highlight(base: Vec3) -> Vec3 {
    base.lerp(Vec3::ONE, 0.82)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_tint_lights_up_on_spawn_and_deepens_with_urgency() {
        let base = Vec3::new(0.98, 0.27, 0.34);
        let fresh = target_tint(base, 0.0);
        let spent = target_tint(base, 1.0);
        assert!(fresh.y > base.y, "a fresh target reads brighter");
        assert!(fresh.length() > spent.length(), "urgency darkens the tint");
    }

    #[test]
    fn target_tint_clamps_heat_and_highlight_always_stands_out() {
        let base = Vec3::new(0.0, 0.5, 1.0);
        assert!((target_tint(base, -3.0) - target_tint(base, 0.0)).length() < 1e-6);
        assert!((target_tint(base, 9.0) - target_tint(base, 1.0)).length() < 1e-6);
        assert!(target_highlight(base).length() > base.length());
    }
}
