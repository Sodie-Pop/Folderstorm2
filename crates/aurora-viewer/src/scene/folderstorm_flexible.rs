//! Folderstorm: a flexible prim's mesh stays as it is until it has moved
//! enough to be seen (`folderstorm/reviews/rendering-frame-time.md`,
//! finding 3). A child of `flexible.rs` (one `#[path]` line there).
//!
//! Every flexie a view can show was swept again and its vertices sent in
//! every frame, a flag 100 m away as one in front of the camera. The Legacy
//! Viewer updates the small ones every few frames, up to 32
//! (LLVolumeImplFlexible::doIdleUpdate), which shows as steps. Here the
//! physics still runs each frame, and the mesh is swept again as soon as a
//! point of its path is [`STILL_PX`] on screen away from where the mesh has
//! it: under that nothing on screen would change.
//! The flexies kept count as held (`flexies_held` in `perf summary`).
//!
//! `AURORA_FLEXI_CULL=0` sweeps every one each frame, as before.

use super::super::GeomKey;
use super::{FlexiViews, SHADOW_REACH};
use aurora_prim::flexible::FlexiblePoint;
use glam::Vec3;
use std::time::{Duration, Instant};

/// How far a mesh may be from its simulation, in pixels.
const STILL_PX: f32 = 0.25;

/// A mesh is swept again after this long in any case.
const KEPT_AT_MOST: Duration = Duration::from_secs(2);

/// What the mesh on the graphics card was swept from.
pub(super) struct Shown {
    key: GeomKey,
    path: [FlexiblePoint; 9],
    scale: Vec3,
    /// The bounds the sweep gave the geometry: one built again since
    /// (evicted, a lost device) has those of the prim at rest.
    bounds: (Vec3, Vec3),
    at: Instant,
}

impl Shown {
    pub(super) fn new(key: GeomKey, path: [FlexiblePoint; 9], scale: Vec3, bounds: (Vec3, Vec3), at: Instant) -> Self {
        Self {
            key,
            path,
            scale,
            bounds,
            at,
        }
    }

    /// The mesh `key` with these `bounds` is still the one swept, not long
    /// ago, and no point of `path` is `reach` metres away from it.
    pub(super) fn holds(
        &self,
        key: GeomKey,
        bounds: (Vec3, Vec3),
        path: &[FlexiblePoint; 9],
        scale: Vec3,
        reach: f32,
        now: Instant,
    ) -> bool {
        self.key == key
            && self.bounds == bounds
            && self.scale == scale
            && now.saturating_duration_since(self.at) < KEPT_AT_MOST
            && moved(&self.path, path, scale) < reach
    }
}

/// The farthest a point of the prim's surface goes from one path to the
/// other, at most (m): with its section's centre, and by the section's turn
/// as far out as the section reaches (its whole diagonal, for a skewed one).
fn moved(a: &[FlexiblePoint; 9], b: &[FlexiblePoint; 9], scale: Vec3) -> f32 {
    let radius = scale.truncate().length();
    a.iter()
        .zip(b)
        .map(|(a, b)| a.position.distance(b.position) + radius * turned(a, b))
        .fold(0.0, |far, m| if m.is_finite() { f32::max(far, m) } else { f32::INFINITY })
}

/// The angle between the two sections (rad), at most 11 % over it.
fn turned(a: &FlexiblePoint, b: &FlexiblePoint) -> f32 {
    // (both signs are the same rotation; for quaternions d apart the angle
    // is 4 asin(d / 2), at most this up to half a turn)
    let (qa, qb) = (a.rotation, b.rotation);
    let d = (qa - qb).length().min((qa + qb).length());
    d * std::f32::consts::PI / std::f32::consts::SQRT_2
}

/// How far (m) the flexie within the sphere (`c`, `r`) can move for
/// [`STILL_PX`] on screen: as near to the camera as it, or its shadow, can
/// be. (What the water or a mirror shows of it is farther away than it.)
pub(super) fn reach(views: &FlexiViews<'_>, c: Vec3, r: f32) -> f32 {
    let v = views.view;
    let shadow = |d: Vec3| (c + d * (v.eye - c).dot(d).clamp(0.0, SHADOW_REACH)).distance(v.eye);
    let near = views.shadows.iter().fold(c.distance(v.eye), |near, &d| near.min(shadow(d))) - r;
    STILL_PX * near.max(0.0) * 2.0 * v.tan_half_fov / v.screen_height.max(1.0)
}

#[cfg(test)]
mod tests {
    use super::super::super::CullView;
    use super::*;
    use aurora_prim::extra::FlexibleParams;
    use aurora_prim::flexible::Flexible;
    use glam::Quat;

    const SCALE: Vec3 = Vec3::new(0.3, 0.05, 1.5);

    fn view(eye: Vec3) -> CullView {
        let fov = 60f32.to_radians();
        let v = glam::camera::rh::view::look_at_mat4(eye, eye + Vec3::X, Vec3::Z);
        let proj = glam::camera::rh::proj::directx::perspective_infinite_reverse(fov, 16.0 / 9.0, 0.1);
        CullView::new(proj * v, eye, 1080.0, fov)
    }

    /// A sun and a moon straight above: the shadows fall straight down.
    fn views(view: &CullView) -> FlexiViews<'_> {
        FlexiViews {
            view,
            shadows: [-Vec3::Z; 2],
            mirror: None,
        }
    }

    fn key(hash: u64) -> GeomKey {
        GeomKey::Flexible {
            id: Default::default(),
            hash,
            lod: 0,
        }
    }

    fn straight() -> [FlexiblePoint; 9] {
        std::array::from_fn(|i| FlexiblePoint {
            position: Vec3::Z * (i as f32 / 8.0 - 0.5) * SCALE.z,
            rotation: Quat::IDENTITY,
        })
    }

    #[test]
    fn folderstorm_flexible_a_mesh_waits_for_a_move_that_shows() {
        let (now, path) = (Instant::now(), straight());
        let bounds = (-SCALE, SCALE);
        let shown = Shown::new(key(1), path, SCALE, bounds, now);
        let holds = |path: &[FlexiblePoint; 9], reach| shown.holds(key(1), bounds, path, SCALE, reach, now);
        assert!(holds(&path, 0.001));
        let mut bent = path;
        bent[8].position.x += 0.01;
        assert!(!holds(&bent, 0.009) && holds(&bent, 0.011), "its tip moved 1 cm");
        // a twist on the spot moves its edges; the other sign is no turn
        let mut twisted = path;
        twisted[8].rotation = -Quat::IDENTITY;
        assert!(holds(&twisted, 0.001));
        twisted[8].rotation = Quat::from_rotation_z(0.1);
        assert!(!holds(&twisted, 0.03) && holds(&twisted, 0.035), "0.1 rad, 30 cm out");
        bent[8].position.x = f32::NAN;
        assert!(!holds(&bent, 1e9));
        // the camera inside it: every move
        assert!(!holds(&path, 0.0));
    }

    #[test]
    fn folderstorm_flexible_another_mesh_is_swept_at_once() {
        let (now, path) = (Instant::now(), straight());
        let bounds = (-SCALE, SCALE);
        let shown = Shown::new(key(1), path, SCALE, bounds, now);
        let holds = |k, bounds, scale, now| shown.holds(k, bounds, &path, scale, 1.0, now);
        assert!(holds(key(1), bounds, SCALE, now));
        assert!(!holds(key(2), bounds, SCALE, now), "another shape");
        assert!(!holds(key(1), (-SCALE, SCALE * 0.9), SCALE, now), "built again");
        assert!(!holds(key(1), bounds, SCALE * 1.1, now), "resized");
        assert!(!holds(key(1), bounds, SCALE, now + KEPT_AT_MOST), "kept long enough");
    }

    #[test]
    fn folderstorm_flexible_the_reach_grows_with_the_distance() {
        let v = view(Vec3::new(0.0, 0.0, 20.0));
        let at = |c: Vec3| reach(&views(&v), c, 1.0);
        let (near, far) = (at(Vec3::new(5.0, 0.0, 20.0)), at(Vec3::new(41.0, 0.0, 20.0)));
        assert!((far / near - 10.0).abs() < 1e-3, "4 m and 40 m away: {near} {far}");
        // a quarter of a pixel of the 1080 across 46.2 m, 40 m away
        assert!((far - 0.0107).abs() < 1e-4, "{far}");
        assert_eq!(at(Vec3::new(0.5, 0.0, 20.0)), 0.0, "the camera within its bounds");
        // 50 m above, its shadow falls 5 m in front of the camera
        let above = at(Vec3::new(5.0, 0.0, 70.0));
        assert!((above / near - 1.0).abs() < 1e-3, "{above} {near}");
    }

    /// The sweeps of a flag `distance` metres away over ten seconds of `wind`
    /// (from the time, s), once five have gone by.
    fn sweeps(distance: f32, wind: impl Fn(f32) -> Vec3) -> usize {
        let v = view(Vec3::new(0.0, 0.0, 20.0));
        let pos = Vec3::new(distance, 0.0, 20.0);
        let p = FlexibleParams {
            softness: 2,
            tension: 1.0,
            air_friction: 2.0,
            gravity: 0.3,
            wind_sensitivity: 2.0,
            user_force: Vec3::ZERO,
        };
        let mut sim = Flexible::new(2, SCALE.z, pos, Quat::IDENTITY);
        let start = Instant::now();
        let (mut shown, mut count) = (None::<Shown>, 0);
        for frame in 0..900u32 {
            let push = wind(frame as f32 / 60.0);
            sim.update(p, pos, Quat::IDENTITY, 1.0 / 60.0, |_| push);
            let (path, now) = (sim.render_path(pos, Quat::IDENTITY), start + Duration::from_secs(1) / 60 * frame);
            let reach = reach(&views(&v), pos, 0.0);
            if shown.as_ref().is_some_and(|s| s.holds(key(1), s.bounds, &path, SCALE, reach, now)) {
                continue;
            }
            count += usize::from(frame >= 300);
            shown = Some(Shown::new(key(1), path, SCALE, (Vec3::ZERO, Vec3::ZERO), now));
        }
        count
    }

    #[test]
    fn folderstorm_flexible_a_flag_at_rest_is_left_alone() {
        // hanging, and held out by a wind that does not change: only the
        // sweep of every other second
        for wind in [Vec3::ZERO, Vec3::new(3.0, 1.0, 0.0)] {
            let count = sweeps(16.0, |_| wind);
            assert!((4..=20).contains(&count), "{count} of 600 frames in {wind}");
        }
        // one that swings: the nearer, the more often
        let swinging = |t: f32| Vec3::new((t * 0.7).sin(), (t * 0.5).cos(), 0.0) * 3.0;
        let counts = [2.0, 20.0, 200.0].map(|d| sweeps(d, swinging));
        assert!(counts[0] > counts[1] && counts[1] > counts[2], "{counts:?}");
    }
}
