//! Physical accents over authoritative state. Nothing here ticks the world.
use super::{
    driver::Spring,
    snow::{spot, Surface},
    PlayState,
};
use bevy::prelude::*;
use sim::{
    figure::{rig, AnimState, Frame, Pose},
    geom::{hash01, P2},
    look::{Rgb, SnowCover},
    soup::{world, Soup},
    street::Front,
    survival::{Weather, WorldSim},
};

pub(super) fn civilian(p: &mut Pose, kind: u8, state: AnimState, frame: u8) {
    let k = kind as f32 - 2.;
    let phase = std::f32::consts::TAU * frame as f32 / super::motion::frames(state) as f32;
    let glance = (phase + 1.7 * k).sin();
    p.body_z += k * 0.026;
    p.hd_y += glance * if state == AnimState::Idle { 0.47 } else { 0.12 };
    p.sp_x += 0.025 * (k + 2.);
    if matches!(state, AnimState::Walk | AnimState::Run) {
        p.ua_l += k * 0.08 * phase.sin();
        p.ua_r -= k * 0.073 * phase.sin();
        p.ch_y += k * 0.037 * glance;
        if kind == 2 || kind == 4 {
            p.la_l -= 0.78;
            p.ua_l -= 0.18;
        }
    }
    if state == AnimState::Crouch {
        p.hd_x += 0.28;
        p.sp_x += 0.24;
        p.hd_y += 0.46 * glance;
        p.ua_l = -0.94;
        p.la_l = -1.72;
        p.ua_lz = 0.28;
        if kind % 2 == 0 {
            p.ua_r = -0.87;
            p.la_r = -1.62;
            p.ua_rz = -0.3;
        }
    }
}

fn gust(t: f32) -> f32 {
    (0.50 + 0.29 * (t * 0.83).sin() + 0.21 * (t * 2.03).sin()).clamp(0., 1.)
}

#[derive(Default)]
pub(super) struct Gesture {
    last: Option<(u8, f32, P2)>,
    palms: [f32; 2],
    targets: [[f32; 3]; 2],
}
impl Gesture {
    pub fn shape(
        &mut self,
        sim: &WorldSim,
        ground: &sim::walk::Ground,
        surface: &Surface,
        pose: &mut Pose,
        id: u8,
        at: P2,
        yaw: f32,
        state: AnimState,
        speed: f32,
        free: bool,
        outside: bool,
    ) {
        let t = sim.sim_time;
        let dt = match self.last.replace((id, t, at)) {
            Some((who, prev, pos))
                if who == id && (0.0..=0.45).contains(&(t - prev)) && pos.dist(at) < 3. =>
            {
                t - prev
            }
            _ => {
                self.palms = [0.; 2];
                0.
            }
        };
        if !outside
            || !pose.grounded
            || !matches!(
                state,
                AnimState::Walk
                    | AnimState::Idle
                    | AnimState::Run
                    | AnimState::Crouch
                    | AnimState::Loot
            )
        {
            self.palms = [0.; 2];
            return;
        }
        let dir = P2::new(yaw.cos(), yaw.sin());
        let left = dir.right().mul(-1.);
        if let Some(feet) = &mut pose.contacts {
            // Resolve each boot independently where packed snow meets the kerb.
            let base = surface.at(at);
            for f in feet {
                let q = at.add(left.mul(f[0])).add(dir.mul(f[2]));
                f[1] += (surface.at(q) - base).clamp(-0.095, 0.13);
            }
        }
        let wind = gust(t)
            * if sim.weather == Weather::Flurries {
                1.
            } else {
                0.45
            };
        pose.scarf[1] += wind * left.x * 0.26;
        pose.hem += wind * 0.077;
        let tense = if sim.alert_stage >= 2 {
            1.
        } else if sim.blackout {
            0.63
        } else {
            0.
        };
        let beat = (t * 1.9 + id as f32 * 2.32).sin();
        if matches!(state, AnimState::Walk | AnimState::Idle | AnimState::Run) {
            // A short look over one shoulder, followed by the chest, plus
            // shallow breathing. Hands in use keep their authored pose.
            let look = tense * beat.powi(7) * (1. - speed / 8.).max(0.);
            pose.hd_y += 0.56 * look;
            pose.ch_y += 0.13 * look;
            pose.hd_x += 0.065 * tense;
            pose.sp_x += 0.038 * tense * (1. + (t * 6.2).sin());
            if free && speed < 1.4 {
                let fold = (0.18 + 0.41 * tense + wind * 0.44) * (1. - speed / 1.4);
                pose.la_l -= fold * 1.11;
                pose.ua_l -= fold * 0.34;
            }
        }
        if !free {
            self.palms = [0.; 2];
            return;
        }
        let mut aim = [0.; 2];
        if speed < 3.2 {
            if let Some((q, door)) = ground.handhold(at, &sim.interiors) {
                let delta = q.sub(at);
                let side = delta.dot(left);
                let ahead = delta.dot(dir);
                let j = if side >= 0. { 0 } else { 1 };
                let w = ((0.78 - delta.len()) / 0.28).clamp(0., 1.)
                    * ((ahead + 0.16) / 0.22).clamp(0., 1.)
                    * ((3.2 - speed) / 1.25).clamp(0., 1.);
                let offset = if door { 0.05 } else { 0.14 };
                let contact = delta.mul((1. - offset / delta.len().max(0.15)).max(0.));
                if w > 0. {
                    self.targets[j] = [
                        contact.dot(left),
                        if door { 1.08 } else { 1.23 },
                        contact.dot(dir),
                    ];
                    aim[j] = w;
                    pose.hd_y += w * 0.31 * side.signum();
                    pose.hd_x += w * if door { 0.25 } else { 0.09 };
                }
            }
        }
        for (i, a) in aim.iter().enumerate() {
            self.palms[i] += (a - self.palms[i]) * (1. - (-dt * 13.).exp());
        }
    }
    pub fn touch(&self, frames: &mut [Frame; rig::BONES]) {
        for i in 0..2 {
            if self.palms[i] > 0.01 {
                rig::brace(frames, i == 0, self.targets[i], self.palms[i]);
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Ride {
    last: Option<(P2, f32, f32)>,
    velocity: f32,
    pitch: Spring,
    roll: Spring,
    distance: f32,
    tilt: Quat,
    height: f32,
}

impl Ride {
    pub fn update(&mut self, p: P2, yaw: f32, t: f32, surface: &Surface) -> Transform {
        let base = Quat::from_rotation_y(yaw + std::f32::consts::FRAC_PI_2);
        let (old, angle, then) = self.last.unwrap_or((p, yaw, t));
        let dt = t - then;
        let step = p.dist(old);
        if self.last.is_none() || !(0.0..=0.5).contains(&dt) || step > dt * 26. + 0.18 {
            *self = Self {
                height: surface.at(p),
                ..default()
            };
        } else if dt > 0. {
            let speed = step / dt;
            let braking = (self.velocity - speed) / dt;
            self.velocity += (speed - self.velocity) * (1. - (-dt * 10.).exp());
            let turn = (yaw - angle).sin() / dt;
            self.distance += step;
            let bumps = (self.distance * 3.7).sin() * (speed * 0.0025).min(0.018);
            let pitch = self
                .pitch
                .follow((braking * 0.0017).clamp(-0.042, 0.044) + bumps, dt, 7.);
            let roll =
                self.roll
                    .follow((turn * speed * 0.008).clamp(-0.058, 0.058) - bumps, dt, 5.8);
            self.tilt = Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll);
            if step > 0. {
                self.height = surface.at(p);
            }
        }
        self.last = Some((p, yaw, t));
        Transform::from_xyz(p.x, self.height, -p.y).with_rotation(base * self.tilt)
    }
}

#[derive(Component)]
pub(super) struct Goods;
#[derive(Resource, Default)]
pub(super) struct Streets {
    last: Vec<(P2, Front)>,
    winter: bool,
    sites: Vec<(usize, P2, P2, f32)>,
    vents: Vec<(P2, f32)>,
    chunks: Vec<Entity>,
}
pub(super) fn setup(mut commands: Commands) {
    commands.insert_resource(Streets::default());
}
pub(super) const OAK: Rgb = Rgb {
    r: 0.61,
    g: 0.39,
    b: 0.22,
};
pub(super) const WOOD: Rgb = Rgb {
    r: 0.34,
    g: 0.23,
    b: 0.18,
};
pub(super) const CYAN: Rgb = Rgb {
    r: 0.14,
    g: 0.36,
    b: 0.40,
};
pub(super) const PAPER: Rgb = Rgb {
    r: 0.89,
    g: 0.81,
    b: 0.61,
};
pub(super) const COAL: Rgb = Rgb {
    r: 0.16,
    g: 0.15,
    b: 0.17,
};
pub(super) const RED: Rgb = Rgb {
    r: 0.73,
    g: 0.16,
    b: 0.08,
};
pub(super) const FROST: Rgb = Rgb {
    r: 0.78,
    g: 0.82,
    b: 0.86,
};

/// Derive the same small diorama even if intermediate days were slept through.
fn goods(g: &mut Soup, at: P2, dir: P2, base: f32, f: Front, i: usize, winter: bool) {
    let key = i as i64;
    let yaw = dir.y.atan2(dir.x);
    let pt = |x: f32, z: f32| at.add(dir.mul(x)).add(dir.right().mul(z));
    let mut block = |x, z, h, size, c| g.boxed(pt(x, z), base + h, size, yaw, c);
    let stack = f.layers(i);
    // Produce crates with cross battens. A searched shop has empty boxes
    // and loose wrapping. No loot or pathing state is created by the art.
    for j in 0..2 {
        let x = j as f32 * 0.79;
        let z = if j == 1 { 0.12 } else { 0. };
        let bottom = if f.searched { 0.025 } else { 0.19 };
        block(x, z, 0., [0.74, bottom, 0.58], WOOD);
        for side in [-1., 1.] {
            block(x, z + side * 0.265, 0.06, [0.73, 0.24, 0.043], OAK);
            block(x + side * 0.342, z, 0.06, [0.048, 0.24, 0.55], OAK);
            block(x + side * 0.216, z + 0.30, 0.04, [0.072, 0.28, 0.048], WOOD);
        }
        if !f.searched {
            for n in 0..3 {
                let col = if f.outage {
                    COAL
                } else if (i + j) % 2 == 0 {
                    RED
                } else {
                    PAPER
                };
                block(
                    x - 0.21 + n as f32 * 0.21,
                    z,
                    0.17,
                    [0.195, 0.18 + hash01(key, n + 51) * 0.17, 0.41],
                    col,
                );
            }
        }
        if winter && stack > 0 {
            block(x, z - 0.26, 0.30, [0.73, 0.054, 0.085], FROST);
        }
    }
    if f.displaced {
        // Makeshift canvas cover and wooden supports.
        for x in [-0.34, 1.13] {
            block(x, -0.24, 0., [0.07, 1.21, 0.07], WOOD);
        }
        block(0.40, -0.14, 1.16, [1.68, 0.08, 0.92], CYAN);
        block(0.40, 0.31, 1.06, [1.68, 0.14, 0.057], CYAN);
        if winter {
            block(0.46, -0.25, 1.24, [1.45, 0.076, 0.58], FROST);
        }
    }
    if i % 3 == 0 && !f.outage {
        // Warm drink urn. Keep the spout clear of the canopy.
        block(-0.69, 0.13, 0., [0.43, 0.38, 0.53], WOOD);
        block(-0.69, 0.13, 0.38, [0.31, 0.38, 0.29], CYAN);
        block(-0.69, 0.13, 0.75, [0.34, 0.04, 0.32], PAPER);
        block(-0.69, 0.13, 0.79, [0.09, 0.07, 0.09], COAL);
    }
    if f.outage {
        block(-0.68, 0.04, 0., [0.42, 0.53, 0.51], COAL);
        block(-0.68, 0.04, 0.37, [0.44, 0.065, 0.53], RED);
    }
    for n in 0..stack {
        let h = n as f32 * 0.121;
        block(
            1.69,
            0.08,
            h,
            [0.91 + hash01(key, 681 + n as u32) * 0.29, 0.117, 0.47],
            if n % 2 == 0 { OAK } else { WOOD },
        );
    }
    if stack > 1 && winter {
        block(1.67, 0.07, stack as f32 * 0.121, [1.02, 0.12, 0.48], FROST);
    }
    if f.searched || f.displaced {
        for j in 0..4 {
            let p = pt(
                hash01(key, 41 + j) * 1.47,
                0.52 + hash01(key, 61 + j) * 0.64,
            );
            g.boxed(
                p,
                base + 0.008,
                [0.19, 0.009, 0.27],
                yaw + hash01(key, 771 + j) * 4.,
                PAPER,
            );
        }
    }
}

pub(super) fn rebuild(
    play: Res<PlayState>,
    season: Res<crate::SeasonShown>,
    heihe: Res<crate::Heihe>,
    mut commands: Commands,
    surface: Res<Surface>,
    mut cache: ResMut<Streets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Res<crate::Mats>,
    mut show: Query<&mut Visibility, With<Goods>>,
) {
    let sim = &play.sim;
    let hide = !play.started || sim.active_interior.is_some() || sim.doors.is_empty();
    for mut v in &mut show {
        v.set_if_neq(if hide {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    if hide {
        return;
    }
    let snow = season.0.snow != SnowCover::None;
    let remap = surface.is_changed()
        || cache.last.len() != sim.doors.len()
        || cache
            .last
            .iter()
            .zip(&sim.doors)
            .any(|((p, _), d)| *p != d.at);
    if !remap
        && cache.winter == snow
        && cache
            .last
            .iter()
            .enumerate()
            .all(|(i, (_, f))| *f == Front::read(sim, i))
    {
        return;
    }
    if remap {
        // Only layout or surface changes invalidate projection onto the street.
        // A door opening, power cut or new day must not move an entire stall.
        cache.sites.clear();
        let mut sites = Vec::<P2>::new();
        for (i, door) in sim.doors.iter().enumerate() {
            // Keep the centre of every actual doorway clear. Face the street.
            let normal = heihe
                .ground
                .handhold(door.at, &[])
                .map(|(q, _)| door.at.sub(q).norm())
                .filter(|v| v.len() > 0.5)
                .unwrap_or_else(|| {
                    let mut best = (f32::MAX, P2::new(0., -1.));
                    for road in &heihe.city.roads {
                        for seg in road.line.windows(2) {
                            let p = sim::geom::nearest_on_segment(door.at, seg[0], seg[1]);
                            let d = p.dist(door.at);
                            if d < best.0 && d > 0.01 {
                                best = (d, p.sub(door.at).norm());
                            }
                        }
                    }
                    best.1
                });
            let dir = normal.right().mul(-1.);
            let mut pos = door.at.add(dir.mul(1.73)).add(normal.mul(0.71));
            if !heihe.ground.free(pos, 0.38) || sites.iter().any(|p| p.dist(pos) < 2.65) {
                pos = door.at.sub(dir.mul(2.83)).add(normal.mul(0.85));
            }
            if !heihe.ground.free(pos, 0.38) || sites.iter().any(|p| p.dist(pos) < 2.65) {
                continue;
            }
            let y = surface.at(pos);
            sites.push(pos);
            cache.sites.push((i, pos, dir, y));
        }
    }
    cache.winter = snow;
    cache.last.clear();
    cache.last.extend(
        sim.doors
            .iter()
            .enumerate()
            .map(|(i, d)| (d.at, Front::read(sim, i))),
    );
    cache.vents.clear();
    let mut g = Soup::default();
    for n in 0..cache.sites.len() {
        let (i, pos, dir, y) = cache.sites[n];
        let f = cache.last[i].1;
        if i % 3 == 0 && !f.outage {
            cache
                .vents
                .push((pos.sub(dir.mul(0.69)).add(dir.right().mul(0.13)), y));
        }
        goods(&mut g, pos, dir, y, f, i, snow);
        super::seasons::verge(&mut g,&surface,pos,dir,f,i,snow);
    }
    for id in cache.chunks.drain(..) {
        commands.entity(id).despawn();
    }
    // Tight bounds per tile let the camera and shadow passes cull distant
    // groups. No mesh or command traffic on the ordinary walking frame.
    for tile in g.chunks(54.) {
        let entity = commands
            .spawn((
                Goods,
                Mesh3d(meshes.add(crate::to_mesh(&tile))),
                MeshMaterial3d(mats.matte.clone()),
                Visibility::Inherited,
            ))
            .id();
        cache.chunks.push(entity);
    }
}

impl Streets {
    pub fn air(&self, g: &mut Soup, sim: &WorldSim, surface: &Surface) {
        if !self.winter || sim.active_interior.is_some() {
            return;
        }
        let t = sim.sim_time;
        let wind = gust(t);
        let origin = sim.player_at;
        let opacity = if sim.hour.rem_euclid(24.) < 7. || sim.hour.rem_euclid(24.) > 17. {
            0.38
        } else {
            1.
        };
        let snow = [0.84, 0.89, 0.96, 0.28 * opacity];
        // Light leaking onto packed snow stops when the shop loses power.
        for &(i, p, dir, y) in &self.sites {
            if p.dist(origin) > 34. {
                continue;
            }
            let q = p.add(dir.mul(0.38));
            let centre = Vec3::from_array(world(q, y + 0.018));
            spot(
                g,
                centre,
                Vec3::X * 1.55,
                Vec3::Z * 0.79,
                [0.037, 0.048, 0.07, 0.42],
            );
            if opacity < 0.5 && !self.last[i].1.outage {
                let c = centre + Vec3::from_array(world(dir.right().mul(0.63), 0.));
                spot(g, c, Vec3::X * 2.3, Vec3::Z * 1.7, [1., 0.46, 0.14, 0.21]);
            }
        }
        for &(p, y) in &self.vents {
            if p.dist(origin) > 45. {
                continue;
            }
            for j in 0..5 {
                let age = (t * 0.42 + j as f32 * 0.2 + p.x).rem_euclid(1.);
                let c = Vec3::from_array(world(p, y + 0.84 + age * 1.5))
                    + Vec3::new(age * age * (0.56 + wind), 0., age * 0.29);
                let size = 0.16 + age * 0.47;
                spot(
                    g,
                    c,
                    Vec3::X * size,
                    Vec3::new(0., size * 1.5, size * 0.19),
                    [snow[0], snow[1], snow[2], snow[3] * (1. - age) * 1.4],
                );
            }
        }
        // A small set of wind streaks anchored to street cells, never to the camera.
        let cx = (origin.x / 8.).floor() as i32;
        let cy = (origin.y / 8.).floor() as i32;
        for x in cx - 2..=cx + 2 {
            for y in cy - 2..=cy + 2 {
                let key = x as i64 * 113 + y as i64;
                let age = (t * 0.32 + hash01(key, 7)).fract();
                let p = P2::new(
                    x as f32 * 8. + hash01(key, 1) * 5. + age * 5.3,
                    y as f32 * 8. + hash01(key, 4) * 8. - age,
                );
                let a =
                    (age * std::f32::consts::PI).sin() * wind * (1. - origin.dist(p) / 19.).max(0.);
                if a < 0.08 {
                    continue;
                }
                let c = Vec3::from_array(world(p, surface.at(p) + 0.07 + 0.11 * age));
                let m = if sim.weather == Weather::Flurries {
                    0.52
                } else {
                    0.24
                };
                spot(
                    g,
                    c,
                    Vec3::new(1.1 + wind, 0.08, 0.32),
                    Vec3::Z * 0.34,
                    [0.92, 0.95, 1., m * a * opacity],
                );
            }
        }
        for tr in sim
            .tracks
            .iter()
            .rev()
            .filter(|tr| tr.is_vehicle && tr.age < 2.5 && origin.dist(tr.at) < 58.)
            .take(14)
        {
            let age = tr.age / 2.5;
            let h = surface.at(tr.at) + 0.12 + age * 0.52;
            for side in [-1., 1.] {
                let p = tr
                    .at
                    .add(tr.dir.right().mul((0.91 + age * 0.63) * side))
                    .add(P2::new(age * wind, 0.));
                let c = Vec3::from_array(world(p, h));
                spot(
                    g,
                    c,
                    Vec3::X * (0.68 + age),
                    Vec3::new(0., 0.39 + age * 0.5, 0.49),
                    [0.86, 0.91, 1., 0.5 * opacity * (1. - age)],
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_stop_settles_and_a_teleport_has_no_bounce() {
        let mut r = Ride::default();
        let floor = Surface::default();
        let p = P2::new(0., 0.);
        let base = r.update(p, 0., 0., &floor).rotation;
        let mut rise = 0.0f32;
        for i in 1..11 {
            let tf = r.update(P2::new(i as f32 * 0.21, 0.), 0., i as f32 * 0.05, &floor);
            rise = rise.max((tf.rotation * Vec3::Z).y);
        }
        assert!(rise > 0.01, "acceleration should raise the nose");
        let stop = P2::new(2.1, 0.);
        let first = r.update(stop, 0., 0.55, &floor);
        assert_eq!(first, r.update(stop, 0., 0.55, &floor));
        // A spring can cross level on the very first braking frame.
        // Check the signed excursion over the stop, then its final rest.
        let mut dip = 0.0f32;
        for i in 12..70 {
            let tf = r.update(stop, 0., i as f32 * 0.05, &floor);
            dip = dip.min((tf.rotation * Vec3::Z).y);
        }
        assert!(dip < -0.02, "braking should dip the nose before it settles");
        assert!(r.update(stop, 0., 3.5, &floor).rotation.dot(base) > 0.99998);
        assert_eq!(r.update(p, 0., 0., &floor).rotation, base);
    }
    #[test]
    fn a_shops_history_changes_its_real_mesh_without_random_draws() {
        let draw = |d: u32, empty: bool, power: bool| {
            let mut s = Soup::default();
            goods(
                &mut s,
                P2::default(),
                P2::new(1., 0.),
                0.,
                Front {
                    day: d,
                    quarter:0, year:0,cared:false,
                    searched: empty,
                    outage: !power,
                    displaced: d > 1,
                },
                3,
                true,
            );
            (s.pos, s.col)
        };
        assert_ne!(draw(0, false, true), draw(0, true, true));
        assert_ne!(draw(7, false, true), draw(7, false, false));
        assert_ne!(draw(7, false, false), draw(30, false, false));
        assert_eq!(draw(30, true, false), draw(30, true, false));
    }
}
