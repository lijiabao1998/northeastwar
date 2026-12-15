//! Continuous motion for a local or replicated seat. View state only.
use super::motion::{self, Actor, Props};
use sim::{
    figure::{pose, AnimState, Pose},
    geom::P2,
    survival::{Body, Inventory, SEARCH_SECONDS},
};
use std::f32::consts::{PI, TAU};

pub(crate) struct Input<'a> {
    pub id: u8,
    pub at: P2,
    pub facing: f32,
    pub time: f32,
    pub floor: u8,
    pub actor: Actor,
    pub body: &'a Body,
    pub inv: &'a Inventory,
    pub search: f32,
    pub cooldown: f32,
}

#[derive(Default)]
pub(crate) struct Driver {
    props: Props,
    last: Option<(u8, f32, P2, f32, u8, f32)>,
    appearance: Option<(AnimState, bool, bool, bool, f32, f32, f32)>,
    phase: f32,
    pace: f32,
    travel: P2,
    previous: P2,
    impulse: P2,
    pivot: f32,
    wound: f32,
    landing: f32,
    fall: Option<(Pose, f32)>,
    previous_pose: Option<Pose>,
    anchors: [Option<P2>; 2],
    variant: u8,
    change: f32,
    pub landed: bool,
    /// Scene heading lags a fast direction change. The simulation stays instantaneous.
    pub heading: f32,
    pub strike: Option<P2>,
    scarf: [Spring; 2],
    stop: f32,
    // Start time, initial foot targets, index of the first boot to recover.
    plant: Option<(f32, [[f32; 3]; 2], usize)>,
    sink: Spring,
    turn_phase: f32,
}

/// Closed form underdamped response to a held target. Stable even when a
/// snapshot spans several frames. Both displacement and velocity survive a turn.
#[derive(Default)]
pub(super) struct Spring {
    x: f32,
    v: f32,
}
impl Spring {
    pub(super) fn follow(&mut self, target: f32, dt: f32, rate: f32) -> f32 {
        let a = self.x - target;
        let b = a + self.v / rate;
        let (s, c) = (dt * rate).sin_cos();
        let k = (-dt * rate).exp();
        self.x = target + k * (a * c + b * s);
        self.v = k * rate * ((b - a) * c - (b + a) * s);
        self.x
    }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn blend(from: &Pose, to: &mut Pose, w: f32) {
    macro_rules! fields {
        ($($name:ident),*)=>{$(to.$name=from.$name+(to.$name-from.$name)*w;)*};
    }
    fields!(
        hip_y, raise, hip_yaw, body_x, body_z, sp_x, sp_y, ch_x, ch_y, hd_x, hd_y, th_l, th_r,
        th_lz, th_rz, sh_l, sh_r, ft_l, ft_r, ua_l, ua_r, ua_lz, ua_rz, ua_ly, ua_ry, la_l, la_r,
        hem
    );
}

impl Driver {
    pub fn sample(&mut self, input: Input<'_>) -> (u8, Pose) {
        use AnimState::*;
        let Input {
            id,
            time,
            at,
            facing,
            floor,
            mut actor,
            body,
            inv,
            search,
            cooldown,
        } = input;
        let speed = actor.speed;
        let current = (id, time, at, facing, floor, body.hp);
        let appearance = (
            actor.state,
            actor.low,
            body.coat_bonus > 0.0,
            inv.has_rifle,
            actor.vault,
            search,
            cooldown,
        );
        self.landed = false;
        self.strike = None;
        let mut dt = 0.0;
        let mut delta = P2::default();
        let mut turn = 0.0;
        if let Some((who, t, p, _yaw, level, hp)) = self.last {
            let gap = time - t;
            if id != who || !(0.0..=0.5).contains(&gap) || p.dist(at) > gap * 12.0 + 0.12 {
                *self = Self::default();
            } else if gap == 0.0 {
                // A paused snapshot is stable. A new scene can reuse the
                // same instant and position but replace the outfit and pose.
                if self.last == Some(current) && self.appearance == Some(appearance) {
                    return (self.variant, self.previous_pose.unwrap_or_default());
                }
                *self = Self::default();
            } else {
                dt = gap;
                if level != floor {
                    self.landing = 1.0;
                    self.anchors = [None; 2];
                } else {
                    delta = at.sub(p);
                }
                if body.hp < hp {
                    self.wound = 1.0;
                }
            }
        }
        self.appearance = Some(appearance);
        let first = self.last.replace(current).is_none();
        if first {
            self.phase = actor.phase.rem_euclid(TAU);
        }
        let follow = |rate: f32| if first { 1.0 } else { 1.0 - (-rate * dt).exp() };
        let target = (facing - self.heading)
            .sin()
            .atan2((facing - self.heading).cos());
        // Keep direct interaction responsive while the lower body catches up.
        let max_yaw = if matches!(actor.state, Aim | Shoot) {
            32.
        } else {
            15.
        };
        if first {
            self.heading = facing;
        } else {
            turn = (target * follow(24.)).clamp(-max_yaw * dt, max_yaw * dt);
            self.heading += turn;
            self.heading = self.heading.sin().atan2(self.heading.cos());
        }
        let dir = P2::new(self.heading.cos(), self.heading.sin());
        let local = |v: P2| P2::new(dir.cross(v), dir.dot(v));
        let velocity = if dt > 0.0 {
            delta.mul(1.0 / dt)
        } else {
            // A reported speed carries no direction on the first snapshot.
            P2::default()
        };
        let actual = velocity.len().min(8.0);
        if actual > 0.03 {
            let aim = local(velocity.norm());
            self.travel = if self.previous.len() < 0.03 {
                aim
            } else {
                self.travel.lerp(aim, follow(18.0))
            };
        }
        if !first {
            self.impulse = self
                .impulse
                .add(self.previous.sub(velocity).mul(0.016))
                .mul(1.0 - follow(11.0));
        }
        let braking = ((self.previous.len() - actual) / 5.).clamp(0., 1.);
        self.stop = (self.stop * (-10. * dt).exp() + braking).min(1.);
        if actual > 0.06 || turn.abs() > 0.05 {
            self.plant = None;
        } else if self.previous.len() > 0.06 {
            self.plant = self.previous_pose.and_then(|p| p.contacts).map(|feet| {
                let first = usize::from(feet[1][1] > feet[0][1]);
                (time, feet, first)
            });
        }
        self.previous = velocity;
        self.pivot +=
            ((-turn / dt.max(0.001) * 0.056).clamp(-0.62, 0.62) - self.pivot) * follow(16.0);
        self.pace += (if first { speed } else { actual } - self.pace) * follow(13.0);
        // Sideways lean must settle back to centre when the feet stop.
        let side = self.travel.x * smooth(self.pace / 0.65);
        let stride = ((0.95 + 0.42 * self.pace)
            * (1.0 - 0.35 * side.abs())
            * if actor.low { 0.77 } else { 1.0 })
        .clamp(0.78, 3.04);
        let prev = self.phase;
        self.phase += TAU * delta.len() / stride;
        self.landed =
            (prev / PI).floor() != (self.phase / PI).floor() && actual > 0.08 && actor.vault <= 0.0;
        self.phase = self.phase.rem_euclid(TAU);
        actor.phase = self.phase;
        let age = motion::impact_age(cooldown, inv);
        let (state, f) = actor.frame(time, search, age);
        let (variant, clip, frame) = self.props.select(
            &actor,
            inv,
            u8::from(body.coat_bonus > 0.0),
            time,
            (state, f),
        );
        if variant != self.variant && !first {
            self.change = 1.0;
        }
        self.variant = variant;
        let mut p = pose(clip, self.pace, self.phase + 0.5 * PI, time);
        if matches!(clip, Vault | Loot) {
            let t = if clip == Vault {
                1.0 - actor.vault / 0.45
            } else {
                search / SEARCH_SECONDS
            };
            let end = motion::frames(clip) - 1;
            let t = t.clamp(0.0, 1.0) * end as f32;
            let i = t.floor() as u8;
            let a = motion::sample(clip, 0.0, i);
            p = motion::sample(clip, 0.0, (i + 1).min(end));
            blend(&a, &mut p, t.fract());
        }
        if clip == Shoot {
            p.pulse = (1.0 - age / 0.18).clamp(0.0, 1.0);
            p.ch_x -= 0.09 * p.pulse;
            p.hd_x -= 0.05 * p.pulse;
        }
        if variant >= 4 {
            p.raise = if clip == Idle {
                [0.25, 1.0, 0.86, 0.23][frame as usize]
            } else {
                0.85
            };
            p.ch_y -= 0.24 * p.raise;
            p.hd_y += 0.12 * p.raise;
        }
        if clip == Dead {
            self.landed = false;
            if first {
                self.fall = Some((p, time - 1.0));
            }
            if let Some(previous) = self.previous_pose {
                let (start, then) = *self.fall.get_or_insert((previous, time));
                let t = ((time - then) / 0.68).clamp(0.0, 1.0);
                let buckle = (t * PI).sin();
                blend(&start, &mut p, smooth(t));
                p.hip_y -= 0.17 * buckle;
                p.th_l -= 0.68 * buckle;
                p.sh_l += 1.21 * buckle;
                p.ua_lz += 0.43 * buckle;
            }
        } else {
            self.fall = None;
            let wind = if body.heated || body.warm_room {
                0.0
            } else {
                smooth((6.0 - body.env_c) / 30.0)
            };
            let cold = smooth((36.7 - body.temp) / 1.65)
                .max(wind * if body.coat_bonus > 0.0 { 0.24 } else { 0.60 });
            let effort = (body.fatigue / 100.0).clamp(0.0, 1.0);
            let hurt = smooth((60.0 - body.hp) / 48.0).max(if body.bleeding { 0.45 } else { 0.0 });
            let shiver = cold * (time * 22.0 + id as f32).sin() * (0.5 + 0.5 * (time * 2.7).sin());
            let lean = local(self.impulse);
            let landing = (PI * self.landing).sin();
            let loading =
                self.sink
                    .follow(if actor.low || clip == Crouch { 1. } else { 0. }, dt, 13.);
            let weight = smooth(self.pace / 1.5);
            let away = (self.phase - 0.24).sin() * weight;
            let sprint = smooth((self.pace - 2.8) / 2.2);
            let lag = self.scarf[0].follow(
                (0.13 * weight + 0.72 * sprint - lean.y * 3.2
                    + 0.14 * away
                    + 0.13 * wind * (time * 4.7).sin())
                .clamp(-0.09, 1.14),
                dt,
                9.,
            );
            let billow = self.scarf[1].follow(
                0.10 * away + 0.94 * self.pivot - 0.28 * side + 0.09 * wind * (time * 3.4).cos(),
                dt,
                7.,
            );
            p.scarf = [lag.clamp(-0.10, 1.2), billow.clamp(-0.75, 0.75)];
            p.hip_yaw += self.pivot + side * 0.24;
            p.body_z += -0.064 * away + 0.20 * self.pivot * weight - lean.x.clamp(-0.12, 0.12);
            p.sp_x += (-2.45 * lean.y).clamp(-0.15, 0.21) + 0.13 * self.stop + 0.072 * loading;
            p.hd_y -= 0.54 * self.pivot;
            if matches!(clip, Walk | Run) {
                let drive = (self.phase + 0.22).cos() * weight;
                p.ua_l += 0.31 * drive * sprint;
                p.ua_r -= 0.31 * drive * sprint;
                p.ch_y += 0.12 * drive * sprint;
                p.hd_y -= 0.07 * drive * sprint;
            }
            p.hd_x += 0.094 * self.stop - 0.048 * loading;
            p.ua_lz += 0.29 * self.stop;
            p.ua_rz -= 0.29 * self.stop;
            p.sp_y -= self.pivot * 0.73 + side * 0.21;
            p.ch_y -= self.pivot * 0.27;
            p.body_z += 0.053 * shiver - 0.10 * side + 0.15 * self.wound;
            p.sp_x += 0.14 * cold + 0.14 * effort + 0.13 * landing - 0.23 * self.wound;
            p.ch_x += 0.046 * shiver + 0.05 * effort * (time * 4.7).sin();
            p.hd_x += 0.13 * cold + 0.09 * effort - 0.21 * self.wound;
            p.ua_l -= 0.28 * cold;
            p.la_l -= 0.61 * cold;
            p.ua_r -= 0.22 * cold;
            p.la_r -= 0.54 * cold;
            p.hd_y += 0.11 * shiver;
            p.hem = 0.22 * lag
                + 0.18 * self.stop
                + 0.13 * (self.phase - 0.7).sin() * smooth(self.pace / 3.0)
                + 0.09 * wind * (time * 3.1).sin();
            p.raise *= 1.0 - self.change;
            p.drift = [
                (lean.x + 0.043 * away).clamp(-0.10, 0.10),
                (lean.y - 0.092 * loading).clamp(-0.15, 0.10),
            ];
            if let Some(previous) = self.previous_pose {
                blend(
                    &previous,
                    &mut p,
                    follow(if clip == Shoot { 33.0 } else { 19.0 }),
                );
            }
            if p.grounded {
                let run = smooth((self.pace - 3.4) / 2.3);
                let walk = smooth(self.pace / 0.65);
                let duty = 0.51 - 0.15 * run;
                p.hip_y = p.hip_y.min(
                    0.924
                        - 0.064 * landing
                        - 0.065 * self.wound
                        - 0.045 * walk * self.phase.sin().powi(2),
                );
                // Yield at the knees on braking, then rise from a crouch
                // without the previous one-frame cap on pelvis height.
                p.hip_y = p
                    .hip_y
                    .min(0.924 - (0.17 - 0.11 * smooth(self.pace / 2.)) * loading);
                p.hip_y -= 0.069 * self.stop + 0.026 * loading;
                let swivel = (1. - walk) * smooth(self.pivot.abs() / 0.33);
                self.turn_phase = (self.turn_phase + turn.abs() * 2.7).rem_euclid(TAU);
                let mut feet = [[0.0; 3]; 2];
                for (i, foot) in feet.iter_mut().enumerate() {
                    let sign = if i == 0 { 1.0 } else { -1.0 };
                    let u = (self.phase / TAU + 0.5 * i as f32).fract();
                    let swing = ((u - duty) / (1.0 - duty)).max(0.0);
                    let arc = (PI * swing).sin().powi(2);
                    // Match stance speed through toe-off, then fold the heel under the knee.
                    // A long flat swing reads as a split leap in the orthographic view.
                    let arc_weight = (PI * swing).sin().max(0.);
                    let along = stride
                        * walk
                        * (duty * 0.5 - u + smooth(swing))
                        * (1. - (0.19 + 0.23 * run) * arc_weight);
                    let stance = P2::new(
                        sign * (0.13 + 0.05 * side.abs() * walk),
                        sign * (0.03 + side * 0.16 * walk),
                    );
                    let mut goal = stance.add(self.travel.mul(along));
                    let mut recovery = 0.;
                    if actual <= 0.06 {
                        let neutral = P2::new(0.13 * sign, 0.03 * sign);
                        goal = neutral;
                        if let Some((start, feet, lead)) = self.plant {
                            let [x, y, z] = feet[i];
                            let u = ((time - start) / 0.175 - if i == lead { 0. } else { 1. })
                                .clamp(0., 1.);
                            let from = P2::new(x, z);
                            goal = from.lerp(neutral, smooth(u));
                            recovery = (y - 0.075) * (1. - smooth(u))
                                + (PI * u).sin().max(0.) * (from.dist(neutral) * 0.35).min(0.093);
                        }
                    }
                    // Acquire an anchor at a real heel strike, never midway through
                    // a step on load or after the peer changes.
                    let held = actual > 0.06
                        && u < duty
                        && (self.anchors[i].is_some() || (self.landed && u < 0.5));
                    if held {
                        if let Some(anchor) = self.anchors[i] {
                            let pinned = local(anchor.sub(at));
                            if pinned.dist(goal) < 0.17 {
                                goal = pinned;
                            }
                        }
                        self.anchors[i] = Some(
                            at.add(P2::new(-dir.y, dir.x).mul(goal.x))
                                .add(dir.mul(goal.y)),
                        );
                    } else {
                        self.anchors[i] = None;
                    }
                    if held && self.landed && u < 0.5 {
                        self.strike = self.anchors[i];
                    }
                    // The toe leaves last, folds under the knee, then clears
                    // the ground before the heel. No rotation on a planted sole.
                    let moving = if actual > 0.06 { walk } else { 0. };
                    p.toe_pitch[i] = arc * moving * (0.38 + run * 0.52) * (TAU * swing).sin();
                    let lift = recovery
                        + 0.085 * swivel * (sign * self.turn_phase.sin()).max(0.)
                        + (0.11 + 0.15 * run)
                            * arc
                            * moving
                            * if i == 0 { 1.0 - 0.65 * hurt } else { 1.0 };
                    *foot = [goal.x, 0.075 + lift, goal.y];
                }
                p.contacts = Some(feet);
            } else {
                self.landed = false;
                self.anchors = [None; 2];
            }
        }
        self.wound = (self.wound - dt * 2.9).max(0.0);
        self.landing = (self.landing - dt * 3.1).max(0.0);
        self.change = (self.change - dt * 4.0).max(0.0);
        self.previous_pose = Some(p);
        (variant, p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::figure::{rig, FigureOpts};
    fn seat<'a>(body: &'a Body, inv: &'a Inventory, t: f32, v: P2) -> Input<'a> {
        Input {
            id: 1,
            at: v.mul(t),
            facing: 0.0,
            time: t,
            floor: 0,
            actor: Actor {
                state: AnimState::Walk,
                speed: v.len(),
                phase: 0.2,
                low: false,
                vault: 0.0,
            },
            body,
            inv,
            search: 0.0,
            cooldown: 0.0,
        }
    }
    #[test]
    fn actual_bones_hold_contact_through_advancing_strafing_and_backpedalling() {
        let b = Body::default();
        let inv = Inventory::default();
        for v in [
            P2::new(2.0, 0.0),
            P2::new(0.0, 2.35),
            P2::new(-2.0, 0.0),
            P2::new(5.4, 0.0),
        ] {
            let mut counts = Vec::new();
            for hz in [30, 60, 120] {
                let mut d = Driver::default();
                let mut last = [None; 2];
                let mut steps = 0;
                for n in 0..hz * 4 {
                    let t = n as f32 / hz as f32;
                    let input = seat(&b, &inv, t, v);
                    let (_, p) = d.sample(input);
                    let bones = rig::joints(&FigureOpts::default(), &p);
                    let mut contact = false;
                    for (i, j) in [8, 11].into_iter().enumerate() {
                        let [x, y, z] = bones[j].pos;
                        let world = v.mul(t).add(P2::new(z, x));
                        if d.anchors[i].is_some() {
                            assert!((y - 0.075).abs() < 0.0002, "{v:?} {hz} {n} {y}");
                            if let Some(prev) = last[i] {
                                assert!(world.dist(prev) < 0.0002, "{v:?} {hz} {n}");
                            } else {
                                contact = true;
                            }
                            last[i] = Some(world);
                        } else {
                            last[i] = None;
                        }
                    }
                    if n > 0 {
                        assert_eq!(contact, d.landed);
                    }
                    steps += usize::from(d.landed);
                }
                assert!(steps > 6);
                counts.push(steps);
            }
            assert_eq!(counts[0], counts[1]);
            assert_eq!(counts[0], counts[2]);
        }
    }
    #[test]
    fn new_scene_at_same_instant_does_not_keep_the_old_outfit() {
        let mut body = Body::default();
        let mut inv = Inventory::default();
        let mut d = Driver::default();
        let mut initial = seat(&body, &inv, 0.0, P2::default());
        initial.actor.state = AnimState::Idle;
        assert_eq!(d.sample(initial).0, 0);
        inv.has_rifle = true;
        body.coat_bonus = 1.0;
        let mut next = seat(&body, &inv, 0.0, P2::default());
        next.actor.state = AnimState::Aim;
        let (variant, p) = d.sample(next);
        assert_eq!(variant, 3);
        assert_eq!(p.raise, 1.0);
        assert!(!d.landed);
    }

    #[test]
    fn pause_warp_blocked_movement_and_new_peer_never_replay_events() {
        let mut d = Driver::default();
        let mut b = Body::default();
        let mut inv = Inventory {
            molotov: 2,
            ..Default::default()
        };
        let idle = P2::default();
        let (_, warm) = d.sample(seat(&b, &inv, 0.0, idle));
        b.temp = 34.0;
        b.hp = 40.0;
        inv.molotov -= 1;
        let (variant, cold) = d.sample(seat(&b, &inv, 0.1, idle));
        assert_eq!(variant, 6);
        assert!(d.wound > 0.0 && cold.la_l < warm.la_l);
        let paused = d.sample(seat(&b, &inv, 0.1, idle));
        assert_eq!(paused.1.sp_x, cold.sp_x);
        let mut second = seat(&b, &inv, 0.2, idle);
        second.id = 2;
        let (now, _) = d.sample(second);
        assert_eq!(now, 0);
        assert_eq!(d.wound, 0.0);
        for n in 0..100 {
            let mut blocked = seat(&b, &inv, 0.3 + n as f32 / 60.0, idle);
            blocked.id = 2;
            blocked.actor.speed = 5.2;
            blocked.at = P2::new(200.0, 25.0);
            d.sample(blocked);
            assert!(!d.landed);
        }
        assert!(d.pace < 0.001);
    }
    #[test]
    fn brake_replants_one_boot_at_a_time_and_turn_is_rate_limited() {
        let (body, inv) = (Body::default(), Inventory::default());
        for hz in [30, 60, 120] {
            let mut d = Driver::default();
            let mut previous = Pose::default();
            let mut min = 1.0_f32;
            let mut max = 0.0_f32;
            for n in 0..hz * 3 {
                let t = n as f32 / hz as f32;
                let mut input = seat(&body, &inv, t, P2::new(5.1, 0.));
                input.at = P2::new(5.1 * t.min(1.), 0.);
                input.actor.low = (1.48..2.12).contains(&t);
                input.actor.state = if t < 1. {
                    AnimState::Run
                } else if input.actor.low {
                    AnimState::Crouch
                } else {
                    AnimState::Idle
                };
                if t >= 1. {
                    input.actor.speed = 0.;
                }
                if t >= 2.25 {
                    input.facing = -3.1;
                }
                let yaw = d.heading;
                let (_, p) = d.sample(input);
                let turn = (yaw - d.heading).sin().atan2((yaw - d.heading).cos());
                assert!(turn.abs() <= 15.001 / hz as f32);
                // At t=1 the position has just advanced by the final running step.
                if n == hz + 1 {
                    let before = previous.contacts.unwrap();
                    let after = p.contacts.unwrap();
                    assert!(
                        (0..2).any(|i| after[i][0] == before[i][0] && after[i][2] == before[i][2])
                    );
                    assert!(p.scarf[0] > 0.4);
                }
                if n > hz && t < 1.35 {
                    let f = p.contacts.unwrap();
                    assert!(f[0][1].min(f[1][1]) <= 0.07501);
                }
                if (1.8..2.1).contains(&t) {
                    min = min.min(p.hip_y);
                }
                if t >= 2.6 {
                    max = max.max(p.hip_y);
                }
                previous = p;
            }
            assert!(max - min > 0.20);
            assert!((d.heading + 3.1).abs() < 0.01);
        }
    }
    #[test]
    fn transition_and_fall_recover_without_popping_at_the_end() {
        let b = Body::default();
        let inv = Inventory::default();
        for hz in [30, 60, 120] {
            let mut d = Driver::default();
            let mut last = 0.0;
            for n in 0..hz * 3 {
                let mut i = seat(&b, &inv, n as f32 / hz as f32, P2::default());
                i.actor.state = if n < hz {
                    AnimState::Loot
                } else {
                    AnimState::Dead
                };
                i.search = SEARCH_SECONDS * n as f32 / hz as f32;
                let (_, p) = d.sample(i);
                assert!(p.hip_y.is_finite() && p.hip_y > 0.0);
                assert!((p.body_x - last).abs() < 0.18);
                last = p.body_x;
            }
            assert!(last < -1.5);
        }
    }
}
