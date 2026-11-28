use glam::Vec3;

/// Axis-aligned bounding box used for cover walls and arena boundaries.
#[derive(Debug, Clone, Copy)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    /// Creates an AABB from center coordinates and full extents `(width, height, depth)`.
    pub fn from_center_size(center: Vec3, size: Vec3) -> Self {
        let half = size * 0.5;
        Self {
            min: center - half,
            max: center + half,
        }
    }

    /// Returns center and full size for rendering.
    pub fn center_and_size(&self) -> (Vec3, Vec3) {
        ((self.min + self.max) * 0.5, self.max - self.min)
    }
}

/// Returns the closest positive hit distance `t` along `ray_dir` (assumed unit length)
/// intersecting a sphere at `center` with `radius`.
pub fn intersect_ray_sphere(
    ray_origin: Vec3,
    ray_dir: Vec3,
    center: Vec3,
    radius: f32,
) -> Option<f32> {
    let oc = ray_origin - center;
    let b = oc.dot(ray_dir);
    let c = oc.length_squared() - radius * radius;
    let discriminant = b * b - c;
    if discriminant < 0.0 {
        return None;
    }
    let sqrt_d = discriminant.sqrt();
    let t1 = -b - sqrt_d;
    if t1 >= 0.0 {
        return Some(t1);
    }
    let t2 = -b + sqrt_d;
    if t2 >= 0.0 {
        return Some(t2);
    }
    None
}

/// Slab-method ray-AABB intersection returning closest positive hit distance `t`.
pub fn intersect_ray_aabb(ray_origin: Vec3, ray_dir: Vec3, aabb: &Aabb) -> Option<f32> {
    let mut tmin = 0.0_f32;
    let mut tmax = f32::INFINITY;

    for axis in 0..3 {
        let origin = ray_origin[axis];
        let dir = ray_dir[axis];
        let min_b = aabb.min[axis];
        let max_b = aabb.max[axis];

        if dir.abs() < 1e-6 {
            if origin < min_b || origin > max_b {
                return None;
            }
        } else {
            let inv_d = 1.0 / dir;
            let mut t1 = (min_b - origin) * inv_d;
            let mut t2 = (max_b - origin) * inv_d;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
    }

    if tmin >= 0.0 {
        Some(tmin)
    } else {
        None
    }
}

/// Returns the distance to the nearest occluding wall along the ray, if any.
pub fn nearest_wall_hit(ray_origin: Vec3, ray_dir: Vec3, walls: &[Aabb]) -> Option<f32> {
    walls
        .iter()
        .filter_map(|w| intersect_ray_aabb(ray_origin, ray_dir, w))
        .fold(None, |acc, d| match acc {
            Some(prev) => Some(prev.min(d)),
            None => Some(d),
        })
}

/// Checks if a point (e.g., target center) is unoccluded from `eye` against `walls`.
pub fn has_line_of_sight(eye: Vec3, target_point: Vec3, walls: &[Aabb]) -> bool {
    let delta = target_point - eye;
    let dist = delta.length();
    if dist < 1e-4 {
        return true;
    }
    let dir = delta / dist;
    match nearest_wall_hit(eye, dir, walls) {
        Some(wall_dist) => wall_dist >= dist - 0.05,
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_sphere_hit_and_miss() {
        let hit = intersect_ray_sphere(Vec3::ZERO, Vec3::NEG_Z, Vec3::new(0.0, 0.0, -10.0), 0.5);
        assert!((hit.unwrap() - 9.5).abs() < 1e-4);

        let miss = intersect_ray_sphere(Vec3::ZERO, Vec3::NEG_Z, Vec3::new(2.0, 0.0, -10.0), 0.5);
        assert!(miss.is_none());
    }

    #[test]
    fn wall_occludes_target_line_of_sight() {
        let wall = Aabb::from_center_size(Vec3::new(0.0, 1.5, -5.0), Vec3::new(3.0, 3.0, 0.5));
        let eye = Vec3::new(0.0, 1.6, 0.0);
        let behind = Vec3::new(0.0, 1.6, -12.0);
        assert!(!has_line_of_sight(eye, behind, &[wall]));

        let peeked_eye = Vec3::new(3.0, 1.6, 0.0);
        assert!(has_line_of_sight(peeked_eye, behind, &[wall]));
    }
}
