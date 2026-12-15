//! Repeatable real-time-step input strip for visual review. Screenshots are
//! GPU readbacks of the same town, lights, cameras and skins as interactive play.
//! No saves, network sessions, touch overrides or changes to game rules.
use crate::{
    play::{self, PlayState},
    Clock, Eye, Heihe, Player,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{save_to_disk, Capturing, Screenshot},
};
use sim::{
    geom::P2,
    survival::{Barricade, BarricadeKind, SimInput},
};
use std::fmt::Write;

const LENGTH: u32 = 360;
#[derive(Resource, Default)]
struct Reel {
    path: String,
    frame: u32,
    warm: u32,
    report: String,
    days: bool,
    show_take: bool,
}
pub fn install(app: &mut App, path: String) {
    std::fs::create_dir_all(&path).expect("create output directory");
    app.insert_resource(Reel {
        path,
        days: std::env::var_os("NORTHEAST_STREET_DAYS").is_some(),
        show_take: std::env::var_os("NORTHEAST_REVIEW").is_some(),
        report: "frame,time,x,y,zoom,state,speed,cover\n".into(),
        ..default()
    })
    .add_systems(
        Update,
        (
            route
                .before(crate::follow)
                .before(crate::cut_away)
                .before(crate::sky::follow_zoom)
                .before(crate::sky::apply),
            play::sync_actors.after(route),
        ),
    );
}

fn route(
    mut commands: Commands,
    mut film: ResMut<Reel>,
    heihe: Res<Heihe>,
    mut clock: ResMut<Clock>,
    mut play: ResMut<PlayState>,
    mut tape: ResMut<play::take::Tape>,
    mut player: Single<(&mut Player, &mut Transform)>,
    mut eye: Single<(&mut Eye, &mut Projection)>,
    capturing: Query<(), With<Capturing>>,
    mut exit: MessageWriter<AppExit>,
    time: Res<Time>,
) {
    let PlayState {
        sim,
        forces,
        paused,
        ..
    } = &mut *play;
    let along = P2::new(0.43, 0.903).norm();
    if film.warm == 0 {
        let start = P2::new(-136.5, -231.0).sub(along.right().mul(1.85));
        sim.player_at = heihe.ground.step(start, start, 0.35);
        sim.player_facing = along.y.atan2(along.x);
        sim.hour = 13.0;
        sim.active_interior = None;
        sim.player_floor = 0;
        sim.player_speed = 0.;
        sim.sim_time = 0.;
        player.0.at = sim.player_at;
        player.1.translation = Vec3::new(sim.player_at.x, 0., -sim.player_at.y);
        clock.hour = sim.hour;
    }
    film.warm += 1;
    if time.elapsed_secs() < 5. || film.warm < 80 || capturing.iter().count() > 3 {
        return;
    }
    let i = film.frame;
    let end = if film.days {
        96
    } else if film.show_take {
        LENGTH + 167
    } else {
        LENGTH
    };
    if i >= end {
        if capturing.is_empty() && i > end + 12 {
            std::fs::write(format!("{}/route.csv", film.path), &film.report)
                .expect("write pose report");
            exit.write(AppExit::Success);
        }
        film.frame += 1;
        return;
    }
    if film.days {
        // Explicit fixtures, not a time-lapse of an autonomous survival run.
        // Round-trip the real save on every change. Never touch a save slot.
        let step = (i / 16) as usize;
        let day = [1, 2, 4, 8, 15, 31][step];
        if i % 16 == 0 {
            let focus = P2::new(-139., -221.);
            sim.hour = (day - 1) as f32 * 24. + 13.;
            sim.alert_stage = if step > 0 { 2 } else { 0 };
            sim.blackout = step >= 2;
            sim.sim_time = 4.;
            sim.player_at = heihe.ground.step(focus, focus, 0.35);
            for d in &mut sim.doors {
                d.searched = step >= 3 && d.at.dist(focus) < 42.;
            }
            let bytes = sim::save::to_bytes(sim).expect("save fixture");
            *sim = sim::save::from_bytes(&bytes).expect("restore fixture");
            clock.hour = sim.hour;
            clock.blackout = sim.blackout;
            player.0.at = sim.player_at;
            player.1.translation = Vec3::new(sim.player_at.x, 0., -sim.player_at.y);
            eye.0.zoom = 2.95;
            crate::set_zoom(&mut eye.1, 2.95);
            writeln!(
                &mut film.report,
                "{i},4,{},{},2.95,day-{day},0,{}",
                sim.player_at.x, sim.player_at.y, sim.blackout
            )
            .unwrap();
            std::fs::write(format!("{}/day-{day:02}.sav", film.path), &bytes).unwrap();
        }
        if i % 16 == 15 {
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(format!("{}/day-{day:02}.png", film.path)));
        }
        film.frame += 1;
        return;
    }
    if i >= LENGTH {
        let mut keys = ButtonInput::default();
        if i == LENGTH {
            keys.press(KeyCode::F9);
        }
        let active = tape.controls(
            &keys,
            1. / 30.,
            sim.player_at,
            paused,
            &mut eye.0.cam_pan,
            &mut player.1,
            true,
            false,
        );
        assert!(
            active && tape.active(),
            "review must use recorded joint samples"
        );
        player.0.at = P2::new(player.1.translation.x, -player.1.translation.z);
        eye.0.zoom = 4.6;
        crate::set_zoom(&mut eye.1, 4.6);
        writeln!(
            &mut film.report,
            "{i},{:.4},{},{},4.6,Review,0,false",
            sim.sim_time, player.0.at.x, player.0.at.y
        )
        .unwrap();
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("{}/{i:04}.png", film.path)));
        film.frame += 1;
        return;
    }
    // A low roadside obstacle lets the normal simulation enter and leave cover.
    if i == 189 {
        sim.barricades.push(Barricade {
            at: sim.player_at.sub(along.right().mul(1.56)),
            yaw: along.y.atan2(along.x),
            kind: BarricadeKind::Concrete,
            shoved: false,
            hp: 180.,
        });
    }
    let wish_move = match i {
        28..=128 => along,
        148..=188 => along.mul(-1.),
        235..=265 => along.right().sub(along.mul(0.55)).norm(),
        266..=328 => along.mul(-1.),
        _ => P2::default(),
    };
    let input = SimInput {
        wish_move,
        sprinting: matches!(i,78..=128|266..=328),
        ..default()
    };
    sim.tick(&heihe.city, &heihe.ground, forces, &input, 1. / 30.);
    let smooth = |a: f32| {
        let u = a.clamp(0., 1.);
        u * u * (3. - 2. * u)
    };
    let zoom = 1. + 5.5 * smooth((i as f32 - 12.) / 65.) - 3.7 * smooth((i as f32 - 285.) / 68.);
    eye.0.zoom = zoom;
    crate::set_zoom(&mut eye.1, zoom);
    player.0.at = sim.player_at;
    player.1.translation = Vec3::new(sim.player_at.x, 0., -sim.player_at.y);
    clock.hour = sim.hour;
    writeln!(
        &mut film.report,
        "{i},{:.4},{:.3},{:.3},{zoom:.3},{:?},{:.2},{}",
        sim.sim_time,
        sim.player_at.x,
        sim.player_at.y,
        sim.player_anim,
        sim.player_speed,
        sim.player_in_cover
    )
    .unwrap();
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(format!("{}/{i:04}.png", film.path)));
    film.frame += 1;
}
