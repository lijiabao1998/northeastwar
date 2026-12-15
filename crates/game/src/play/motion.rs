//! Clip layout shared by the atlas baker, local view and co-op view.
//! No new snapshot fields. Simulation time stops the clips on pause.
use sim::figure::{pose, AnimState, Pose};
use std::f32::consts::TAU;

/// Two short, one-handed prop clips use dedicated coat variants. They are
/// triggered by accepted inventory changes, never by a raw button press.
#[derive(Default)]
pub(crate) struct Props {
    previous: Option<(u32, u32, f32)>,
    active: Option<(u8, f32)>,
}

impl Props {
    pub fn select(
        &mut self,
        actor: &Actor,
        inv: &sim::survival::Inventory,
        coat: u8,
        time: f32,
        clip: (AnimState, u8),
    ) -> (u8, AnimState, u8) {
        use AnimState::*;
        let base = (coat | (u8::from(inv.has_rifle) << 1), clip.0, clip.1);
        if let Some((bottles, calls, last)) =
            self.previous
                .replace((inv.molotov, inv.radio_strikes, time))
        {
            if time < last || time - last > 1.0 {
                self.active = None;
            } else if inv.molotov < bottles {
                self.active = Some((6, time));
            } else if inv.radio_strikes < calls && inv.has_radio {
                self.active = Some((4, time));
            }
        }
        if let Some((variant, start)) = self.active {
            let length = if variant == 4 { 0.95 } else { 0.42 };
            if time - start >= length
                || matches!(clip.0, Dead | Prone | Vault | HandsUp | Shoot | Loot)
            {
                self.active = None;
            } else if actor.speed > 0.2 {
                return (variant + coat, Walk, cyclic(actor.phase / TAU, STRIDE));
            } else {
                return (variant + coat, Idle, once((time - start) / length, REST));
            }
        }
        base
    }
}

const STRIDE: u8 = 12;
const REST: u8 = 4;
const IMPACT: f32 = 0.18;

pub(super) const fn frames(anim: AnimState) -> u8 {
    use AnimState::*;
    match anim {
        Idle | Crouch | HandsUp => REST,
        Walk | Run => STRIDE,
        Aim => REST + STRIDE,
        Shoot => REST * 2 + STRIDE,
        Vault | Loot => 6,
        Prone => 2,
        Dead => 4,
    }
}

fn cyclic(turns: f32, count: u8) -> u8 {
    ((turns.rem_euclid(1.0) * count as f32) as u8).min(count - 1)
}

fn once(progress: f32, count: u8) -> u8 {
    ((progress.clamp(0.0, 1.0) * count as f32) as u8).min(count - 1)
}

/// Separate stride and upper-body phases without caching their Cartesian product.
pub(super) fn sample(state: AnimState, speed: f32, f: u8) -> Pose {
    use AnimState::*;
    let n = frames(state);
    let moving = (state == Aim && f >= REST) || (state == Shoot && f >= 2 * REST);
    let cycle = match state {
        Aim | Shoot if moving => (f - (n - STRIDE)) as f32 / STRIDE as f32,
        Aim | Shoot => (f % REST) as f32 / REST as f32,
        _ => f as f32 / n as f32,
    };
    let phase = cycle * TAU;
    let t = f as f32 / (n - 1) as f32;
    let low = state == Shoot && (REST..2 * REST).contains(&f);
    let mut p = pose(
        if low { Crouch } else { state },
        if moving { 2.8 } else { speed },
        phase,
        phase / 1.7,
    );
    match state {
        Idle | HandsUp | Crouch | Prone => {
            p.hd_y = phase.sin() * 0.13;
            p.ch_x += phase.cos() * 0.022;
            p.sp_y += phase.sin() * 0.035;
            if state == HandsUp {
                p.la_l += 0.06 * phase.cos();
                p.la_r -= 0.06 * phase.cos();
            }
        }
        Aim if !moving => {
            p.hd_x -= 0.09;
            p.ch_x += phase.sin() * 0.023;
        }
        Shoot => {
            let punch = if moving {
                0.85
            } else {
                [0.62, 1.0, 0.42, 0.08][(f % REST) as usize]
            };
            p.raise = 1.0;
            p.pulse = punch;
            p.ch_x -= 0.095 * punch;
            p.hd_x -= 0.06 * punch;
            p.ch_y += 0.055 * punch;
        }
        Loot => {
            let bend = (t * std::f32::consts::PI).sin().max(0.0);
            p.sp_x = 0.12 + 0.58 * bend;
            p.hd_x += 0.17 * bend;
            p.ua_l = -0.25 - 0.85 * bend;
            p.ua_r = -0.19 - 0.62 * bend;
            p.sp_y += 0.15 * phase.sin();
            p.th_l -= 0.51 * bend;
            p.th_r -= 0.48 * bend;
            p.sh_l += 1.02 * bend;
            p.sh_r += 0.96 * bend;
            p.ft_l = -p.th_l - p.sh_l;
            p.ft_r = -p.th_r - p.sh_r;
            p.hip_y -= 0.10 * bend;
        }
        Vault => {
            let tuck = (std::f32::consts::PI * t).sin().max(0.0);
            p.hip_y += 0.06 * (1.0 - tuck);
            p.th_l = -0.25 - 0.86 * tuck + 0.37 * t;
            p.th_r = 0.22 + 0.35 * tuck - 0.60 * t;
            p.sh_l = 0.37 + 0.98 * tuck;
            p.sh_r = 0.22 + 0.63 * tuck;
            p.ft_l = -p.th_l - p.sh_l;
            p.ft_r = -p.th_r - p.sh_r;
            p.sp_x = 0.12 + 0.29 * tuck;
            p.ch_y += 0.28 * (0.5 - t);
            p.ua_l -= 0.5 * tuck;
            p.ua_r += 0.24 * tuck;
        }
        Dead if f > 0 => {
            // Index zero stays the settled pose for saved games and stills.
            let fall = f as f32 / n as f32;
            p.body_x *= fall;
            p.hip_y += 0.70 * (fall * std::f32::consts::FRAC_PI_2).cos();
            p.th_l -= 0.66 * (1.0 - fall);
            p.sh_l += 0.85 * (1.0 - fall);
            p.ua_lz += 0.53 * fall;
            p.ua_rz -= 0.39 * fall;
        }
        _ => {}
    }
    if moving || matches!(state, Walk | Run) {
        // Crowd meshes are shared. Bake the same smooth return and a flat
        // stance into the twelve samples, keeping the root on its own floor.
        let speed = if moving { 2.8 } else { speed };
        let run = if state == Run { 1.0 } else { 0.0 };
        let length = (0.95 + 0.42 * speed).min(3.04);
        let duty = 0.51 - 0.15 * run;
        p.hem = 0.13 * (phase - 0.7).sin();
        p.contacts = Some(std::array::from_fn(|i| {
            let u = (cycle + 0.75 + 0.5 * i as f32).fract();
            let swing = ((u - duty) / (1.0 - duty)).max(0.0);
            let arc = (std::f32::consts::PI * swing).sin().powi(2);
            let stride = length * (0.5 * duty - u + swing * swing * (3.0 - 2.0 * swing));
            [
                if i == 0 { 0.13 } else { -0.13 },
                0.075 + arc * (0.11 + 0.09 * run),
                stride,
            ]
        }));
    }
    p
}

fn clip(state: AnimState, phase: f32, time: f32, vault: f32, search: f32) -> u8 {
    use AnimState::*;
    match state {
        Walk | Run => cyclic(phase / TAU, STRIDE),
        Idle | Crouch | HandsUp | Prone => cyclic(time / 3.7, frames(state)),
        Loot => once(search / sim::survival::SEARCH_SECONDS, frames(Loot)),
        Vault => once(1.0 - vault / 0.45, frames(Vault)),
        Aim => cyclic(time / 3.7, REST),
        Dead | Shoot => 0,
    }
}

pub(crate) struct Actor {
    pub state: AnimState,
    pub speed: f32,
    pub phase: f32,
    pub low: bool,
    pub vault: f32,
}

impl Actor {
    pub fn frame(&self, time: f32, search: f32, impact_age: f32) -> (AnimState, u8) {
        use AnimState::*;
        let state = self.state;
        if !matches!(state, Dead | Prone | Vault | HandsUp | Loot) {
            let moving = self.speed > 0.2;
            if (0.0..IMPACT).contains(&impact_age) {
                let f = if moving {
                    2 * REST + cyclic(self.phase / TAU, STRIDE)
                } else {
                    u8::from(self.low) * REST + once(impact_age / IMPACT, REST)
                };
                return (Shoot, f);
            }
            if matches!(state, Aim | Shoot) || (IMPACT..0.32).contains(&impact_age) {
                if moving {
                    return (Aim, REST + cyclic(self.phase / TAU, STRIDE));
                }
                if self.low {
                    return (Crouch, clip(Crouch, self.phase, time, 0.0, 0.0));
                }
                return (Aim, clip(Aim, self.phase, time, 0.0, 0.0));
            }
        }
        (state, clip(state, self.phase, time, self.vault, search))
    }
}

pub(crate) fn impact_age(cd: f32, inv: &sim::survival::Inventory) -> f32 {
    if cd > 0.0 && inv.has_rifle {
        (inv.active_primary.cooldown() - cd).max(0.0)
    } else {
        f32::INFINITY
    }
}

/// A rise on an existing actor starts a short clip. First observation of a
/// loaded actor only seeds the clock, avoiding phantom reactions on load.
#[derive(Default)]
pub(super) struct Reaction {
    previous: Option<f32>,
    health: Option<(f32, f32)>,
    recoil: Option<f32>,
    hit: Option<f32>,
    fall: Option<f32>,
}

impl Reaction {
    /// Presentation-only impact. A pooled id's first sample, a save load
    /// or a clock rewind must never invent an injury.
    pub fn stagger(&mut self, hp: f32, time: f32) -> f32 {
        if let Some((last, then)) = self.health.replace((hp, time)) {
            if time < then || time - then > 0.6 {
                self.recoil = None;
                self.previous = None;
                self.hit = None;
                self.fall = None;
            } else if hp < last {
                self.recoil = Some(time);
            }
        }
        if hp <= 0.0 {
            return 0.0;
        }
        let t = self
            .recoil
            .map_or(1.0, |start| ((time - start) / 0.34).clamp(0.0, 1.0));
        (std::f32::consts::PI * t).sin().max(0.0) * (1.0 - t)
    }

    pub fn frame(&mut self, actor: Actor, time: f32, cd: f32) -> (AnimState, u8) {
        if self.previous.replace(cd).is_some_and(|old| cd > old) {
            self.hit = Some(time);
        }
        if actor.state == AnimState::Dead {
            let started = *self.fall.get_or_insert(time);
            let f = once((time - started) / 0.46, frames(AnimState::Dead));
            return (AnimState::Dead, (f + 1) % frames(AnimState::Dead));
        }
        self.fall = None;
        actor.frame(
            time,
            0.0,
            self.hit.map_or(f32::INFINITY, |start| time - start),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::figure::{build_figure, FigureOpts, HeldItem};
    use AnimState::*;

    fn actor(state: AnimState) -> Actor {
        Actor {
            state,
            speed: 0.0,
            phase: 0.0,
            low: false,
            vault: 0.0,
        }
    }

    #[test]
    fn baked_frames_are_distinct_finite_and_reachable() {
        for state in [
            Idle, Walk, Run, Aim, Shoot, Loot, HandsUp, Crouch, Prone, Vault, Dead,
        ] {
            let speed = match state {
                Walk => 3.4,
                Run => 6.0,
                _ => 0.0,
            };
            let opts = FigureOpts {
                item: HeldItem::Rifle,
                ..Default::default()
            };
            let start = build_figure(&opts, &sample(state, speed, 0));
            for i in 1..frames(state) {
                let model = build_figure(&opts, &sample(state, speed, i));
                assert_eq!(model.pos.len(), start.pos.len());
                assert!(model.pos.iter().flatten().all(|p| p.is_finite()));
                assert!(
                    model
                        .pos
                        .iter()
                        .zip(&start.pos)
                        .any(|(a, b)| a.iter().zip(b).any(|(a, b)| (a - b).abs() > 0.001)),
                    "{state:?}/{i}"
                );
            }
        }
        for phase in [-5.0, 0.0, 0.4, 2.0, 5.9, 12.0, 20000.0] {
            for state in [
                Idle, Walk, Run, Aim, Shoot, Loot, HandsUp, Crouch, Prone, Vault, Dead,
            ] {
                for age in [0.0, 0.07, 0.18, 5.0] {
                    for speed in [0.0, 3.0] {
                        let a = Actor {
                            phase,
                            speed,
                            low: speed < 0.2,
                            vault: phase,
                            ..actor(state)
                        };
                        let (anim, f) = a.frame(phase, phase, age);
                        assert!(f < frames(anim));
                        if matches!(state, Dead | Prone | Vault | HandsUp | Loot) {
                            assert_eq!(anim, state);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn reaction_does_not_transfer_across_resets() {
        let mut r = Reaction::default();
        assert_eq!(r.stagger(50.0, 1.0), 0.0);
        r.stagger(45.0, 1.1);
        assert!(r.stagger(45.0, 1.21) > 0.4);
        assert_eq!(r.stagger(10.0, 0.3), 0.0);
        assert_eq!(r.stagger(0.0, 0.4), 0.0);
    }

    #[test]
    fn action_keeps_stride_and_crouch_and_recovers() {
        let mut a = actor(Shoot);
        a.low = true;
        assert_eq!(a.frame(0.0, 0.0, 0.0), (Shoot, REST));
        assert_eq!(a.frame(0.0, 0.0, 0.25).0, Crouch);
        a.speed = 2.0;
        let (s, f) = a.frame(0.0, 0.0, 0.0);
        a.phase = TAU * 0.25;
        let (next, g) = a.frame(0.0, 0.0, 0.12);
        assert!(s == Shoot && next == Shoot && f != g && f >= 2 * REST);
        assert_ne!(sample(s, 0.0, f).th_l, sample(next, 0.0, g).th_l);
        let mut r = Reaction::default();
        assert_eq!(r.frame(actor(Idle), 0.0, 1.0).0, Idle);
        assert_eq!(r.frame(actor(Idle), 0.1, 1.2).0, Shoot);
        assert_eq!(r.frame(actor(Idle), 0.5, 0.8).0, Idle);
        assert_ne!(r.frame(actor(Dead), 0.6, 0.8).1, 0);
        assert_eq!(r.frame(actor(Dead), 1.6, 0.8), (Dead, 0));
    }

    #[test]
    fn one_handed_clips_follow_consumption_and_keep_the_coat() {
        let mut inv = sim::survival::Inventory {
            has_rifle: true,
            has_radio: true,
            radio_strikes: 2,
            molotov: 1,
            ..Default::default()
        };
        let mut props = Props::default();
        let a = actor(Idle);
        assert_eq!(props.select(&a, &inv, 1, 0.0, (Idle, 0)).0, 3);
        inv.radio_strikes -= 1;
        assert_eq!(props.select(&a, &inv, 1, 0.1, (Idle, 0)).0, 5);
        assert_eq!(props.select(&a, &inv, 1, 1.1, (Idle, 0)).0, 3);
        inv.molotov -= 1;
        assert_eq!(props.select(&a, &inv, 1, 1.2, (Idle, 0)).0, 7);
        assert_eq!(props.select(&a, &inv, 1, 1.3, (Vault, 2)), (3, Vault, 2));
    }
}
