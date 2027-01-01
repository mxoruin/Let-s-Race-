//! Conservative camera-only rejection against solid tower boxes. The
//! directional light still receives its own unmodified list of casters.
use super::*;
use bevy::render::{primitives::Aabb, view::VisibleEntities};
use std::any::TypeId;

pub(super) struct Wedge {
    normal: Vec2,
    depth: f32,
    left: Vec2,
    right: Vec2,
    bottom: f32,
    top: f32,
}

impl Wedge {
    // A vertical rectangle strictly inside a closed box. A cylinder is
    // hidden only when every ray to it must intersect that rectangle.
    fn new(t: &Record, eye: Vec3) -> Option<Self> {
        let center = Vec2::new(t[0], t[2]) - eye.xz();
        let x = Vec2::new(t[3], -t[7]);
        let z = x.perp();
        let (axis, width, depth) = if center.dot(z).abs() * t[4] >= center.dot(x).abs() * t[6] {
            (x, t[4], t[6])
        } else {
            (z, t[6], t[4])
        };
        let bottom = t[1] - t[5] * 0.5 + 0.02;
        let top = t[1] + t[5] * 0.5 - 0.02;
        if eye.y <= bottom || eye.y >= top {
            return None;
        }
        let normal = axis.perp() * axis.perp().dot(center).signum();
        let d = normal.dot(center) - depth * 0.5 + 0.02;
        if d < 0.5 {
            return None;
        }
        let c = center - normal * (depth * 0.5 - 0.02);
        let half = normal.perp() * (width * 0.5 - 0.02);
        Some(Self {
            normal,
            depth: d,
            left: (c - half).perp().normalize(),
            right: -(c + half).perp().normalize(),
            bottom,
            top,
        })
    }

    fn hides(&self, p: Vec2, r: f32, low: f32, high: f32) -> bool {
        low > self.bottom
            && high < self.top
            && self.normal.dot(p) > self.depth + r
            && self.left.dot(p) > r
            && self.right.dot(p) > r
    }
}

pub(super) fn cull(
    city: Res<VisibleCity>,
    capture: Res<crate::visuals::Capture>,
    mut sampled: Local<bool>,
    mut camera: Single<(&GlobalTransform, &mut VisibleEntities), With<Camera3d>>,
    trees: Query<(&GlobalTransform, &Aabb, &Mesh3d), With<MeshMaterial3d<scenery::sakura::Tree>>>,
    mut wedges: Local<Vec<Wedge>>,
    mut last: Local<Option<Arc<Batches>>>,
) {
    let Some(batch) = city.0.as_ref() else { return };
    if !render::READY.load(std::sync::atomic::Ordering::Acquire) {
        return;
    }
    let eye = camera.0.translation();
    wedges.clear();
    wedges.extend(
        batch.0[Tower as usize]
            .iter()
            .filter_map(|t| Wedge::new(t, eye)),
    );
    let mut total = 0;
    let mut hidden = 0;
    camera.1.get_mut(TypeId::of::<Mesh3d>()).retain(|&entity| {
        let Ok((transform, aabb, _)) = trees.get(entity) else {
            return true;
        };
        total += 1;
        let center = transform.transform_point(aabb.center.into());
        // All tree instances have unit scale and yaw only.
        let half = Vec3::from(aabb.half_extents);
        let r = half.xz().length() + 0.02;
        let delta = center.xz() - eye.xz();
        let blocked = wedges
            .iter()
            .any(|w| w.hides(delta, r, center.y - half.y, center.y + half.y));
        if blocked {
            hidden += 1;
        }
        !blocked
    });
    let settled = capture.settled == 32 && !*sampled;
    *sampled |= settled;
    if settled || !last.as_ref().is_some_and(|b| Arc::ptr_eq(b, batch)) {
        info!("RaceTrees in_frustum={total} occluded={hidden}");
        *last = Some(batch.clone());
    }
}
