use glam::Vec3;

/// Saturation/lightness pairs for the arena's background tones. They mirror
/// the original fixed teal arena, so only the hue changes with the player's
/// target colour and the scene keeps the same darkness and contrast.
const HORIZON: (f32, f32) = (0.56, 0.11);
const GLOW: (f32, f32) = (0.64, 0.15);
/// The horizon haze is layered on top of the gradient: keep it a whisper.
const GLOW_GAIN: f32 = 0.20;
const FOG: (f32, f32) = (0.53, 0.09);
const GRID: (f32, f32) = (0.53, 0.22);
const TRIM: (f32, f32) = (0.34, 0.25);
const ACCENT: (f32, f32) = (0.81, 0.21);

/// White has no hue. Like the menu accent, it maps to a warm sand instead of
/// picking a random colour; saturation is scaled down so the arena reads as a
/// neutral warm grey rather than brown.
const WHITE_HUE: f32 = 40.0;
const WHITE_SAT_SCALE: f32 = 0.30;
const WHITE_ACCENT_LIGHTNESS: f32 = 0.27;

/// Background accent tones for the arena: sky horizon, haze, fog, floor grid,
/// wall trims and glowing strips. Derived from the chosen target colour so the
/// whole scene follows the selected hue without competing with the targets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ArenaAccent {
    pub(crate) horizon: Vec3,
    pub(crate) glow: Vec3,
    pub(crate) fog: Vec3,
    pub(crate) grid: Vec3,
    pub(crate) trim: Vec3,
    pub(crate) accent: Vec3,
}

impl ArenaAccent {
    pub(crate) fn from_target(target: Vec3) -> Self {
        let clamped = target.clamp(Vec3::ZERO, Vec3::ONE);
        match target_hue(clamped) {
            Some(hue) => {
                let tone = |(saturation, lightness): (f32, f32)| hsl(hue, saturation, lightness);
                Self {
                    horizon: tone(HORIZON),
                    glow: tone(GLOW) * GLOW_GAIN,
                    fog: tone(FOG),
                    grid: tone(GRID),
                    trim: tone(TRIM),
                    accent: tone(ACCENT),
                }
            }
            None => {
                let tone = |(saturation, lightness): (f32, f32)| {
                    hsl(WHITE_HUE, saturation * WHITE_SAT_SCALE, lightness)
                };
                Self {
                    horizon: tone(HORIZON),
                    glow: tone(GLOW) * GLOW_GAIN,
                    fog: tone(FOG),
                    grid: tone(GRID),
                    trim: tone(TRIM),
                    accent: hsl(
                        WHITE_HUE,
                        ACCENT.0 * WHITE_SAT_SCALE,
                        WHITE_ACCENT_LIGHTNESS,
                    ),
                }
            }
        }
    }
}

/// Hue in degrees (0..360), or `None` when the colour carries no chroma.
fn target_hue(rgb: Vec3) -> Option<f32> {
    let max = rgb.x.max(rgb.y).max(rgb.z);
    let min = rgb.x.min(rgb.y).min(rgb.z);
    let delta = max - min;
    if delta < 1e-4 {
        return None;
    }

    let raw = if max == rgb.x {
        60.0 * (((rgb.y - rgb.z) / delta) % 6.0)
    } else if max == rgb.y {
        60.0 * ((rgb.z - rgb.x) / delta + 2.0)
    } else {
        60.0 * ((rgb.x - rgb.y) / delta + 4.0)
    };
    Some((raw % 360.0 + 360.0) % 360.0)
}

fn hsl(hue: f32, saturation: f32, lightness: f32) -> Vec3 {
    let h = (hue % 360.0 + 360.0) % 360.0;
    let chroma = (1.0 - (2.0 * lightness - 1.0).abs()) * saturation;
    let sector = h / 60.0;
    let second = chroma * (1.0 - ((sector % 2.0) - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    let match_light = lightness - chroma / 2.0;
    Vec3::new(r + match_light, g + match_light, b + match_light)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Vec3 = Vec3::new(1.0, 0.0, 0.0);
    const GREEN: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    const CYAN: Vec3 = Vec3::new(0.0, 1.0, 1.0);
    const MAGENTA: Vec3 = Vec3::new(1.0, 0.0, 1.0);

    #[test]
    fn arena_accent_follows_the_target_hue() {
        let red = ArenaAccent::from_target(RED);
        assert!(red.accent.x > 0.3 && red.accent.y < 0.05 && red.accent.z < 0.05);
        assert!(red.grid.x > red.grid.y && red.grid.x > red.grid.z);
        assert!(red.horizon.x > red.horizon.y);

        let green = ArenaAccent::from_target(GREEN);
        assert!(green.accent.y > green.accent.x && green.accent.y > green.accent.z);
        assert!(green.grid.y > green.grid.x);

        let cyan = ArenaAccent::from_target(CYAN);
        assert!(cyan.accent.y > cyan.accent.x && cyan.accent.z > cyan.accent.x);
        assert!(cyan.grid.y > cyan.grid.x && cyan.grid.z > cyan.grid.x);

        let magenta = ArenaAccent::from_target(MAGENTA);
        assert!(magenta.accent.x > magenta.accent.y && magenta.accent.z > magenta.accent.y);
        assert_ne!(red.accent, green.accent);
        assert_ne!(green.accent, magenta.accent);
    }

    #[test]
    fn arena_accent_stays_dark_so_targets_keep_contrast() {
        for target in [RED, GREEN, CYAN, MAGENTA, Vec3::new(0.98, 0.27, 0.34)] {
            let palette = ArenaAccent::from_target(target);
            // Background layers stay well below a lit target sphere, and no
            // derived channel ever leaves the 0..1 colour range.
            for (role, color) in [
                ("horizon", palette.horizon),
                ("glow", palette.glow),
                ("fog", palette.fog),
                ("grid", palette.grid),
                ("trim", palette.trim),
                ("accent", palette.accent),
            ] {
                assert!(color.x >= 0.0 && color.y >= 0.0 && color.z >= 0.0, "{role}");
                assert!(color.x <= 1.0 && color.y <= 1.0 && color.z <= 1.0, "{role}");
            }
            assert!(palette.horizon.max_element() < 0.18);
            assert!(palette.glow.max_element() < 0.06);
            assert!(palette.fog.max_element() < 0.15);
            assert!(palette.grid.max_element() < 0.36);
            assert!(palette.trim.max_element() < 0.38);
            assert!(palette.accent.max_element() < 0.48);
        }
    }

    #[test]
    fn white_target_uses_warm_neutral_fallback() {
        let white = ArenaAccent::from_target(Vec3::ONE);
        // Achromatic targets share one warm sand palette (no hue to follow).
        assert_eq!(white, ArenaAccent::from_target(Vec3::splat(0.5)));
        assert!(white.accent.x > white.accent.y && white.accent.y > white.accent.z);
        assert!(white.grid.x > white.grid.z);
        // Low chroma: reads as grey-sand, not as a saturated orange/brown.
        assert!(white.accent.x - white.accent.z < 0.22);
        assert!(white.grid.x - white.grid.z < 0.16);
    }

    #[test]
    fn arena_accent_clamps_out_of_range_targets() {
        assert_eq!(
            ArenaAccent::from_target(Vec3::new(2.0, 0.5, -1.0)),
            ArenaAccent::from_target(Vec3::new(1.0, 0.5, 0.0))
        );
    }
}
