//! A short in-memory review of the local actor, independent of save/host state.
//! The town stays at the present instant. No discarded input is re-simulated.
use bevy::prelude::*;
use sim::{
    figure::{rig, Frame},
    geom::P2,
};
use std::collections::VecDeque;
const SECONDS: f32 = 6.;
const LIMIT: usize = 250;

#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub time: f32,
    pub root: Transform,
    pub joints: [Frame; rig::BONES],
    pub outfit: u8,
}

#[derive(Resource, Default)]
pub struct Tape {
    frames: VecDeque<Sample>,
    cursor: Option<f32>,
    stopped: bool,
    prior: bool,
    pan: P2,
    pub lead: P2,
    cinema: bool,
    pub notice: &'static str,
    ttl: f32,
}

impl Tape {
    pub fn active(&self) -> bool {
        self.cursor.is_some()
    }
    pub(super) fn record(&mut self, s: Sample) {
        if self.active() {
            return;
        }
        if let Some(last) = self.frames.back() {
            let dt = s.time - last.time;
            let jump = s.root.translation.distance(last.root.translation);
            if !(0.0..=0.5).contains(&dt) || jump > 0.35 + dt * 12. {
                self.frames.clear();
            } else if dt < 1. / 45. {
                return;
            }
        }
        while self.frames.len() >= LIMIT
            || self
                .frames
                .front()
                .is_some_and(|f| s.time - f.time > SECONDS)
        {
            self.frames.pop_front();
        }
        self.frames.push_back(s);
    }
    pub(super) fn sample(&self) -> Option<&Sample> {
        let t = self.cursor?;
        let n = self.frames.partition_point(|s| s.time <= t);
        self.frames.get(n.saturating_sub(1))
    }
    fn begin(&mut self, paused: bool, pan: P2) -> bool {
        let Some(first) = self.frames.front() else {
            return false;
        };
        if self.frames.back().unwrap().time - first.time < 0.3 {
            return false;
        }
        self.cursor = Some(first.time);
        self.prior = paused;
        self.stopped = false;
        self.pan = pan;
        self.ttl = 0.;
        true
    }
    fn advance(&mut self, delta: f32) -> bool {
        if let Some(t) = self.cursor.as_mut() {
            *t = (*t + delta).max(self.frames.front().unwrap().time);
            *t <= self.frames.back().unwrap().time
        } else {
            false
        }
    }
    pub fn exit(&mut self, paused: &mut bool, pan: &mut P2) -> Option<Transform> {
        self.cursor.take()?;
        *paused = self.prior;
        *pan = self.pan;
        Some(self.frames.back()?.root)
    }
    fn announce(&mut self, what: &'static str) {
        self.notice = what;
        self.ttl = 2.;
    }
    pub fn controls(
        &mut self,
        keys: &ButtonInput<KeyCode>,
        dt: f32,
        at: P2,
        paused: &mut bool,
        pan: &mut P2,
        tf: &mut Transform,
        enabled: bool,
        online: bool,
    ) -> bool {
        self.ttl -= dt;
        if self.ttl <= 0. {
            self.notice = "";
        }
        let toggle = keys.just_pressed(KeyCode::F9);
        if keys.just_pressed(KeyCode::F4) && enabled && !self.active() {
            self.cinema = !self.cinema;
            self.announce(if self.cinema {
                "跟拍开启"
            } else {
                "镜头回中"
            });
        }
        if self.cinema && enabled && !*paused {
            let velocity = self
                .frames
                .back()
                .and_then(|s| {
                    self.frames
                        .iter()
                        .rev()
                        .find(|q| s.time - q.time >= 0.13)
                        .map(|q| {
                            at.sub(P2::new(q.root.translation.x, -q.root.translation.z))
                                .mul(1. / (s.time - q.time))
                        })
                })
                .unwrap_or_default();
            let want = velocity.norm().mul((velocity.len() * 0.39).min(1.75));
            self.lead = self.lead.lerp(want, 1. - (-dt * 5.).exp());
        } else {
            self.lead = P2::default();
        }
        if !self.active() {
            if !toggle {
                return false;
            }
            if online {
                self.announce("联机时不能回看");
                return false;
            }
            if !enabled || !self.begin(*paused, *pan) {
                self.announce("在街上走几步再回看");
                return false;
            }
        } else {
            if keys.just_pressed(KeyCode::KeyP) {
                self.stopped = !self.stopped;
            }
            let step = if keys.just_pressed(KeyCode::ArrowLeft) {
                -0.5
            } else if keys.just_pressed(KeyCode::ArrowRight) {
                0.5
            } else if self.stopped {
                0.
            } else {
                dt
            };
            if toggle || !enabled || online || !self.advance(step) {
                if let Some(root) = self.exit(paused, pan) {
                    *tf = root
                }
                return true;
            }
        }
        *paused = true;
        *pan = P2::default();
        *tf = self.sample().unwrap().root;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(time: f32, x: f32) -> Sample {
        let mut root = Transform::from_xyz(x, 0., 0.);
        root.rotation = Quat::from_rotation_y(time);
        Sample {
            time,
            root,
            outfit: 1,
            joints: [Frame {
                pos: [time; 3],
                rot: Mat3::IDENTITY.to_cols_array_2d(),
            }; rig::BONES],
        }
    }
    #[test]
    fn capped_review_can_pause_seek_exit_and_never_replays_an_old_run() {
        let mut tape = Tape::default();
        for i in 0..720 {
            tape.record(sample(i as f32 / 60., i as f32 / 60.));
        }
        assert!(tape.frames.len() <= LIMIT);
        let mut keys = ButtonInput::default();
        let mut paused = false;
        let original = P2::new(1., 2.);
        let mut pan = original;
        let mut root = Transform::default();
        keys.press(KeyCode::F9);
        assert!(!tape.controls(
            &keys,
            0.02,
            original,
            &mut paused,
            &mut pan,
            &mut root,
            true,
            true
        ));
        assert!(!paused);
        assert!(tape.controls(
            &keys,
            0.02,
            original,
            &mut paused,
            &mut pan,
            &mut root,
            true,
            false
        ));
        assert!(paused && root.translation.x > 5.95 && root.translation.x < 6.1);
        keys.reset_all();
        keys.press(KeyCode::KeyP);
        let saved = root;
        tape.controls(
            &keys,
            0.2,
            original,
            &mut paused,
            &mut pan,
            &mut root,
            true,
            false,
        );
        assert_eq!(root, saved);
        keys.reset_all();
        keys.press(KeyCode::ArrowRight);
        tape.controls(
            &keys,
            0.2,
            original,
            &mut paused,
            &mut pan,
            &mut root,
            true,
            false,
        );
        assert!(root.translation.x > saved.translation.x + 0.4);
        assert_eq!(tape.sample().unwrap().joints[0].pos[0], root.translation.x);
        keys.reset_all();
        keys.press(KeyCode::F9);
        tape.controls(
            &keys,
            0.02,
            original,
            &mut paused,
            &mut pan,
            &mut root,
            true,
            false,
        );
        assert!(!paused && pan == original && root.translation.x > 11.9);
        tape.record(sample(0., 21.));
        assert_eq!(tape.frames.len(), 1);
        assert!(!tape.begin(false, pan));
    }
}
