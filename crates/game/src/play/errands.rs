//! Small shared meshes with transforms driven by the authoritative trip.
use super::{snow::Surface, PlayState};
use bevy::prelude::*;
use sim::{
    district::{Errands, Task},
    figure::{rig, Frame, Pose},
    geom::P2,
    interior::FLOOR_H,
    look::Rgb,
    soup::Soup,
};

const TIRE: Rgb = Rgb {
    r: 0.095,
    g: 0.108,
    b: 0.12,
};
const RIM: Rgb = Rgb {
    r: 0.68,
    g: 0.71,
    b: 0.70,
};
const JADE: Rgb = Rgb {
    r: 0.057,
    g: 0.38,
    b: 0.31,
};
const OAK: Rgb = Rgb {
    r: 0.48,
    g: 0.255,
    b: 0.117,
};
const SACK: Rgb = Rgb {
    r: 0.84,
    g: 0.65,
    b: 0.37,
};
const RED: Rgb = Rgb {
    r: 0.86,
    g: 0.172,
    b: 0.055,
};
const ORIGIN: P2 = P2 { x: 0., y: 0. };

#[derive(Component, Clone, Copy)]
pub(super) enum Prop {
    Frame,
    Wheel(f32),
    Pedal(f32),
    Parcel,
    Load,
}
#[derive(Component)]
pub(super) struct Part(usize, Prop);
#[derive(Component)]
pub(super) struct Warmth;
#[derive(Default, Resource)]
pub(super) struct Hands(pub [Option<Transform>; 4]);

fn model(part: Prop) -> Soup {
    let mut s = Soup::default();
    match part {
        Prop::Frame => {
            let seat = [-0.085, 0.85, 0.];
            let crank = [0.056, 0.318, 0.];
            let crown = [0.43, 0.83, 0.];
            for (a, b) in [
                (seat, crank),
                (crank, crown),
                ([-0.032, 0.55, 0.], crown),
                (crown, [0.394, 1.09, 0.]),
            ] {
                s.beam(a, b, 0.054, JADE)
            }
            for z in [-0.076, 0.076] {
                let rear = [-0.57, 0.34, z];
                let front = [0.575, 0.34, z];
                for (a, b) in [(rear, seat), (rear, crank), (front, crown)] {
                    s.beam(a, b, 0.032, JADE)
                }
                s.beam(rear, [-0.62, 0.73, z], 0.024, RIM);
            }
            s.beam([0.394, 1.09, -0.29], [0.394, 1.09, 0.29], 0.037, RIM);
            for j in [-1., 1.] {
                s.beam(
                    [0.394, 1.09, j * 0.29],
                    [0.312, 1.09, j * 0.231],
                    0.05,
                    TIRE,
                )
            }
            s.boxed(P2::new(-0.083, 0.), 0.823, [0.28, 0.077, 0.215], 0., TIRE);
            s.boxed(P2::new(0.473, 0.), 0.936, [0.102, 0.106, 0.103], 0., SACK);
            s.boxed(P2::new(-0.61, 0.), 0.704, [0.49, 0.044, 0.46], 0., OAK);
            s.boxed(P2::new(-0.867, 0.), 0.712, [0.03, 0.054, 0.144], 0., RED);
            for dz in [-0.22, 0.22] {
                for dx in [-0.847, -0.378] {
                    s.boxed(P2::new(dx, dz), 0.74, [0.034, 0.262, 0.033], 0., TIRE)
                }
                for k in 0..3 {
                    let y = 0.761 + 0.082 * k as f32;
                    s.boxed(P2::new(-0.61, dz), y, [0.49, 0.054, 0.025], 0., OAK);
                    s.boxed(P2::new(-0.61 + dz, 0.), y, [0.025, 0.054, 0.456], 0., OAK);
                }
            }
        }
        Prop::Wheel(_) => {
            let p = |i: usize, r: f32| {
                let a = std::f32::consts::TAU * i as f32 / 24.;
                [a.cos() * r, a.sin() * r, 0.]
            };
            for i in 0..24 {
                s.beam(p(i, 0.318), p(i + 1, 0.318), 0.052, TIRE);
                s.beam(p(i, 0.284), p(i + 1, 0.284), 0.017, RIM);
                if i % 2 == 0 {
                    s.beam([0., 0., 0.], p(i, 0.283), 0.009, RIM)
                }
            }
            s.boxed(ORIGIN, -0.036, [0.067, 0.072, 0.171], 0., TIRE);
            s.boxed(P2::new(0.20, 0.), -0.018, [0.078, 0.045, 0.027], 0., SACK);
        }
        Prop::Pedal(_) => s.boxed(ORIGIN, -0.018, [0.116, 0.035, 0.096], 0., TIRE),
        Prop::Load => {
            for (i, shade) in [SACK, JADE, RED].into_iter().enumerate() {
                let p = P2::new(-0.745 + 0.133 * i as f32, 0.);
                s.boxed(p, 0.748, [0.126, 0.38 - i as f32 * 0.043, 0.356], 0., shade);
                s.boxed(p, 0.781, [0.043, 0.35 - i as f32 * 0.043, 0.362], 0., RIM);
            }
        }
        Prop::Parcel => {
            s.boxed(ORIGIN, -0.084, [0.246, 0.17, 0.177], 0., SACK);
            s.boxed(ORIGIN, -0.087, [0.036, 0.177, 0.183], 0., RED);
            s.boxed(ORIGIN, -0.027, [0.25, 0.051, 0.181], 0., OAK);
        }
    }
    s
}
pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mats: Res<crate::Mats>,
) {
    commands.init_resource::<Hands>();
    for part in [
        Prop::Frame,
        Prop::Wheel(-0.57),
        Prop::Wheel(0.575),
        Prop::Pedal(-1.),
        Prop::Pedal(1.),
        Prop::Load,
        Prop::Parcel,
    ] {
        let mesh = meshes.add(crate::to_mesh(&model(part)));
        for i in 0..4 {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(mats.matte.clone()),
                Part(i, part),
                Visibility::Hidden,
            ));
        }
    }
    commands.spawn((
        PointLight {
            color: Color::srgb(1., 0.475, 0.19),
            intensity: 0.,
            range: 5.8,
            radius: 0.22,
            shadow_maps_enabled: false,
            ..default()
        },
        Warmth,
        Visibility::Hidden,
    ));
}

fn foot(t: f32, sign: f32) -> [f32; 3] {
    [
        0.156 * sign,
        0.425 + 0.15 * sign * t.sin(),
        0.056 + 0.15 * sign * t.cos(),
    ]
}

pub(super) fn pose(e: &Errands, p: &mut Pose) {
    p.raise = 0.;
    p.released = true;
    p.free_left = true;
    if e.bike.riding {
        let a = e.bike.wheel;
        p.contacts = Some([foot(a, 1.), foot(a, -1.)]);
        p.hip_y = 0.946;
        p.drift = [0.012 * a.sin(), -0.075];
        p.hip_yaw = 0.;
        p.sp_x = 0.258;
        p.ch_x = 0.156;
        p.hd_x = -0.291;
        p.ch_y = 0.;
        p.sp_y = 0.;
        p.body_z = 0.032 * a.cos();
        p.body_x = 0.;
        p.toe_pitch = [0.06 * a.cos(), -0.06 * a.cos()];
    } else if let Some(j) = &e.job {
        let t = j.elapsed / j.plan.task.seconds();
        let w = (t * std::f32::consts::PI).sin().max(0.);
        let bend = match j.plan.task {
            Task::Sort | Task::Unfold => 0.245,
            Task::Take(_) | Task::Store(_) => 0.14,
            _ => 0.034,
        };
        p.contacts = Some([[0.145, 0.078, 0.106], [-0.146, 0.078, -0.113]]);
        p.hip_y = 0.944 - bend * w;
        p.drift = [0., -bend * w * 0.38];
        p.sp_x += w * (0.09 + bend);
        p.ch_x += 0.134 * w;
        p.hd_x += w * 0.25;
        p.ch_y += 0.115 * (t * 6.28).sin() * w;
    }
}

pub(super) fn hold(e: &Errands, frames: &mut [Frame; rig::BONES]) -> Option<Vec3> {
    if e.bike.riding {
        for left in [true, false] {
            rig::brace(
                frames,
                left,
                [if left { 0.246 } else { -0.246 }, 1.105, 0.343],
                1.,
            );
        }
        return None;
    }
    let j = e.job.as_ref()?;
    let t = j.elapsed / j.plan.task.seconds();
    let extend = ((t * 4.6).min((1. - t) * 5.4)).clamp(0., 1.);
    let show = match j.plan.task {
        Task::Give | Task::Store(_) => (0.10..=0.67).contains(&t),
        Task::Take(_) => (0.38..=0.91).contains(&t),
        _ => false,
    };
    let reach = match j.plan.task {
        Task::Give | Task::Store(_) => t * 1.6,
        Task::Take(_) => (1. - t) * 1.7,
        _ => 1.,
    };
    let z = (0.29 + 0.355 * reach.min(1.)).min(j.from.dist(j.focus).max(0.34));
    let y = match j.plan.task {
        Task::Sort => 0.78 + 0.075 * (t * 17.).sin(),
        Task::Unfold => 0.62,
        Task::Take(_) | Task::Store(_) => 0.92,
        Task::Give => 1.12,
        _ => 1.26,
    };
    for l in [true, false] {
        let x = if l { 0.139 } else { -0.139 };
        rig::brace(frames, l, [x, y, z], extend)
    }
    show.then(|| (Vec3::from_array(frames[14].pos) + Vec3::from_array(frames[17].pos)) * 0.5)
}

pub(super) fn draw(
    play: Res<PlayState>,
    floor: Res<Surface>,
    hands: Res<Hands>,
    tape: Res<super::take::Tape>,
    mut parts: Query<(&Part, &mut Visibility, &mut Transform), Without<Warmth>>,
    mut light: Single<(&mut PointLight, &mut Transform, &mut Visibility), With<Warmth>>,
) {
    let s = &play.sim;
    let ready = play.started && !tape.active();
    let (lamp, lt, lv) = &mut *light;
    let room = s.active_interior.and_then(|i| s.interiors.get(i));
    let warm = room.is_some_and(|r| r.stove_fuel_s > 0.) && s.player_floor == 0;
    let centre = room.and_then(|r| {
        if warm {
            r.stove_at
        } else if !s.blackout {
            Some(r.to_world(0., r.depth * 0.51))
        } else {
            None
        }
    });
    if let (Some(p), Some(r)) = (centre.filter(|_| ready), room) {
        let (u, v) = r.to_local(p);
        let x = u.clamp(-r.half_w * 0.49, r.half_w * 0.49);
        let z = v.clamp(r.depth * 0.22, r.depth * 0.78);
        let p = r.to_world(x, z);
        // Bound the local light by the closest exterior wall instead
        // of lighting the pavement through an unshadowed facade.
        lamp.range = (r.half_w - x.abs())
            .min(z)
            .min(r.depth - z)
            .clamp(0.51, 4.6);
        lt.translation = Vec3::new(
            p.x,
            s.player_floor as f32 * FLOOR_H + if warm { 1.1 } else { 2.31 },
            -p.y,
        );
        lamp.intensity = if warm {
            10000. + 710. * (s.sim_time * 5.36).sin()
        } else {
            19700.
        };
        lamp.color = if warm {
            Color::srgb(1., 0.445, 0.152)
        } else {
            Color::srgb(1., 0.803, 0.575)
        };
        lv.set_if_neq(Visibility::Inherited);
    } else {
        lv.set_if_neq(Visibility::Hidden);
    }
    for (&Part(i, part), mut v, mut tf) in &mut parts {
        let b = &s.district.players[i].bike;
        let mut active = None;
        if ready {
            if matches!(part, Prop::Parcel) {
                active = hands.0[i]
            } else if let Some(p) =
                b.at.filter(|_| room.is_none() && (!matches!(part, Prop::Load) || b.mass() > 0))
            {
                let mut base = Transform::from_xyz(p.x, floor.at(p) + 0.012, -p.y)
                    .with_rotation(Quat::from_rotation_y(b.yaw));
                match part {
                    Prop::Wheel(x) => {
                        base.translation = base.transform_point(Vec3::new(x, 0.34, 0.));
                        base.rotate_local_z(-b.wheel);
                    }
                    Prop::Pedal(sign) => {
                        let [x, y, z] = foot(b.wheel, sign);
                        base.translation = base.transform_point(Vec3::new(z, y - 0.094, -x));
                    }
                    _ => {}
                }
                active = Some(base)
            }
        }
        if let Some(t) = active {
            tf.set_if_neq(t);
            v.set_if_neq(Visibility::Inherited);
        } else {
            v.set_if_neq(Visibility::Hidden);
        }
    }
}
