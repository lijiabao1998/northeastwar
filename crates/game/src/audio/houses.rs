//! Short, original stereo Foley. Sample sets are cached by direction.
//! Timers belong to the listener. Loading a save cannot replay old actions.
use super::*;
use sim::{district::Task, geom::P2};
#[derive(Clone, Copy)]
enum Cue {
    Lid,
    Cloth,
    Wheel,
    Stove,
    Knock,
}
fn make(kind: Cue, pan: f32) -> PcmSound {
    let mut data = Vec::new();
    let mut seed = 70421_u32;
    let mut soft = 0.;
    let rate = 22050.;
    let length = match kind {
        Cue::Stove => 0.86,
        Cue::Wheel => 0.165,
        _ => 0.38,
    };
    for n in 0..(length * rate) as usize {
        let t = n as f32 / rate;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let white = (seed >> 8) as f32 / 8388608. - 1.;
        soft += 0.13 * (white - soft);
        let hit = |delay: f32, hz: f32, damp: f32| {
            let d = t - delay;
            if d < 0. {
                0.
            } else {
                let a = d * std::f32::consts::TAU * hz;
                (-d * damp).exp()
                    * (a.sin() * 0.56 + (a * 1.51).sin() * 0.18 + white * 0.16)
                    * (d * 1250.).min(1.)
            }
        };
        let env = (std::f32::consts::PI * t / length).sin().max(0.);
        let v = match kind {
            Cue::Lid => {
                hit(0.005, 185., 29.) + 0.56 * hit(0.102, 532., 49.) + 0.37 * hit(0.131, 1051., 32.)
            }
            Cue::Cloth => env * (soft * 0.77 + white * 0.07) + hit(0.191, 122., 36.) * 0.41,
            Cue::Wheel => {
                hit(0.005, 779., 98.) * 0.62 + hit(0.057, 345., 73.) * 0.43 + soft * env * 0.36
            }
            Cue::Stove => {
                env * (soft * 0.42 + hit(0.142, 427., 84.) * 0.33 + hit(0.48, 329., 86.) * 0.18)
            }
            Cue::Knock => hit(0.008, 129., 24.) + 0.78 * hit(0.154, 137., 30.),
        } * (1. - ((t - length + 0.014) / 0.014).clamp(0., 1.));
        data.extend([v * ((1. - pan) * 0.5).sqrt(), v * ((1. + pan) * 0.5).sqrt()]);
    }
    PcmSound {
        samples: data.into(),
        channels: NonZeroU16::new(2).unwrap(),
        sample_rate: NonZeroU32::new(22050).unwrap(),
    }
}
#[derive(Default)]
pub(super) struct Ear {
    counts: Option<[u32; 4]>,
    clock: f32,
    stove: f32,
    chain: [f32; 4],
    bank: std::collections::HashMap<(u8, i8), Handle<PcmSound>>,
}
pub(super) fn listen(
    mut commands: Commands,
    mut sounds: ResMut<Assets<PcmSound>>,
    state: Res<AudioState>,
    play: Res<crate::play::PlayState>,
    mut ear: Local<Ear>,
    tape: Res<crate::play::take::Tape>,
) {
    let s = &play.sim;
    let mut pending = Vec::new();
    let previous = ear
        .counts
        .replace(std::array::from_fn(|i| s.district.players[i].completed));
    let dt = s.sim_time - ear.clock;
    ear.clock = s.sim_time;
    if dt <= 0.
        || dt > 1.
        || state.muted
        || state.menu_open
        || !play.started
        || play.paused
        || tape.active()
    {
        return;
    }
    let Some(before) = previous else { return };
    for (i, e) in s.district.players.iter().enumerate() {
        if let Some(last) = e
            .last
            .filter(|_| e.completed == before[i].wrapping_add(1) && i == s.life_seat())
        {
            let cue = match last {
                Task::Visit | Task::Invite | Task::Part => Cue::Knock,
                Task::Give | Task::Take(_) | Task::Store(_) => Cue::Cloth,
                _ => Cue::Lid,
            };
            pending.push((
                cue,
                s.player_at
                    .add(P2::new(s.player_facing.cos(), s.player_facing.sin()).mul(0.65)),
                0.55,
            ));
        }
        ear.chain[i] -= dt;
        if let Some(at) = e
            .bike
            .at
            .filter(|_| e.bike.riding && e.bike.speed > 0.65 && ear.chain[i] <= 0.)
        {
            pending.push((
                Cue::Wheel,
                at,
                if s.active_interior.is_none() {
                    0.24
                } else if state.indoor_sealed {
                    0.034
                } else {
                    0.11
                },
            ));
            ear.chain[i] = (0.78 / e.bike.speed).clamp(0.146, 0.396);
        }
    }
    ear.stove -= dt;
    if let Some(room) = s.active_interior.and_then(|i| s.interiors.get(i)) {
        if let Some(at) = room
            .stove_at
            .filter(|_| room.stove_fuel_s > 0. && ear.stove <= 0.)
        {
            pending.push((
                Cue::Stove,
                at,
                if s.player_floor == 0 { 0.56 } else { 0.081 },
            ));
            ear.stove = 0.82;
        }
    }
    for (cue, pos, vol) in pending {
        let d = pos.sub(s.player_at);
        if d.len() > 11. {
            continue;
        }
        let pan = (d.x / (1. + d.len()) * 4.).round() as i8;
        let sound = ear
            .bank
            .entry((cue as u8, pan))
            .or_insert_with(|| sounds.add(make(cue, pan as f32 * 0.235)));
        let level = vol / (1. + 0.118 * d.dot(d));
        commands.spawn((
            AudioPlayer(sound.clone()),
            PlaybackSettings::DESPAWN.with_volume(Volume::Linear(level)),
        ));
    }
}
#[test]
fn foley_is_bounded_fades_and_tracks_the_listener() {
    for kind in [Cue::Lid, Cue::Cloth, Cue::Wheel, Cue::Stove, Cue::Knock] {
        let pcm = make(kind, 0.68);
        let mut energy = [0.; 2];
        for (i, &n) in pcm.samples.iter().enumerate() {
            assert!(n.is_finite() && n.abs() < 1.);
            energy[i % 2] += n * n
        }
        assert!(energy[1] > energy[0] * 3. && energy[0] > 0.01);
        assert!(pcm.samples.last().unwrap().abs() < 0.01);
    }
}
