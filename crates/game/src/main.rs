//! Northeast: The Russian Invasion. Heihe, drawn.
//!
//! This crate only shows things and reads keys. What Heihe is, what colour it
//! is and where you can walk are decided in the `sim` crate.

mod audio;
mod bench;
mod boards;
mod graphics;
mod map_ui;
mod menu_ui;
mod play;
mod shots;
mod sky;
mod patina;
mod film;

use bevy::{
    asset::RenderAssetUsages,
    camera::ScalingMode,
    input::mouse::MouseWheel,
    mesh::Indices,
    prelude::*,
    render::render_resource::PrimitiveTopology,
};
use sim::{city::City, geom::P2, look::Palette, soup::Soup, walk::Ground};

/// The map, the colours and the ground you can stand on.
#[derive(Resource)]
pub struct Heihe {
    pub city: City,
    pub palette: Palette,
    pub ground: Ground,
}

/// The war clock: hours since midnight on 17 January 2031.
#[derive(Resource)]
pub struct Clock {
    pub hour: f32,
    pub speed: f32,
    pub running: bool,
    pub blackout: bool,
    pub fog: f32,
    /// Cloud over the sun: 1 in rain, 0 otherwise.
    pub overcast: f32,
    pub flashlight_on: bool,
}

#[derive(Component)]
pub struct Player {
    pub at: P2,
}

#[derive(Component)]
pub struct Eye {
    pub zoom: f32,
    pub cam_pan: P2,
}

#[derive(Component)]
struct ClockText;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Solid,
    Window,
}

/// A piece of a building that is cut away when the building hides you.
#[derive(Component)]
struct Cut {
    /// The building up to its parapet, and its crown if it has one (sim::cutaway::Occluder).
    block: usize,
    building_id: i64,
    part: Part,
    hidden: bool,
    peeled: bool,
    /// The building's own mesh, and the same shape in plain white that is drawn as
    /// glass while it hides you (made the first time it does). Glass tinted by the
    /// building's own colours turned dark once the roofs lost their snow.
    own_mesh: Option<Handle<Mesh>>,
    glass_mesh: Option<Handle<Mesh>>,
}

/// The speck that keeps the cut-away's shader built (see setup).
#[derive(Component)]
struct Speck;

/// A piece of the town drawn from the season's palette: thrown away and drawn again
/// when the season turns (see season_town).
#[derive(Component)]
struct TownMesh;

/// The materials the town is drawn with, kept to draw it again.
#[derive(Resource)]
struct TownMaterials {
    masonry: Handle<StandardMaterial>,
    matte: Handle<StandardMaterial>,
    snowy: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    window_glow: Handle<StandardMaterial>,
    lamp_glow: Handle<StandardMaterial>,
}

/// The season the town on screen is drawn in.
#[derive(Resource)]
pub struct SeasonShown(pub sim::look::Season);

/// The materials buildings are drawn with, for --bench to draw them merged.
#[derive(Resource)]
struct Mats {
    matte: Handle<StandardMaterial>,
    glass: Handle<StandardMaterial>,
    glow: Handle<StandardMaterial>,
}

#[derive(Resource)]
struct Cutaway {
    view: sim::cutaway::View,
    solid: Handle<StandardMaterial>,
    ghost: Handle<StandardMaterial>,
}

// Replaced atomically with the town, including on a season change. All
// parts of a building share one visibility result at the current footprint.
#[derive(Resource, Default)]
struct TownCuts {
    blocks: Vec<(sim::cutaway::Occluder, bool)>,
    last: Option<(f32, f32, bool, Option<i64>)>,
}

/// Buildings between the camera and you turn to glass; enterable buildings peel completely off.
fn cut_away(
    eye: Single<&Eye>,
    cutaway: Option<Res<Cutaway>>,
    cache: Option<ResMut<TownCuts>>,
    play: Option<Res<play::PlayState>>,
    player: Single<&Player>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut parts: Query<(&mut Cut, &mut MeshMaterial3d<StandardMaterial>, &mut Mesh3d, &mut Visibility)>,
) {
    let (Some(cutaway), Some(mut cache)) = (cutaway, cache) else { return };
    let peel_bid = play
        .as_deref()
        .and_then(|p| p.sim.cutaway_interior.and_then(|i| p.sim.interiors.get(i)).map(|it| it.building_id));
    // A long stride can put the toe in front of the standing silhouette.
    // In a close view test its full reach as well, including the low snow plane.
    let key = (player.at.x, player.at.y, eye.zoom > 1.5, peel_bid);
    if cache.last == Some(key) {
        return;
    }
    let mut changed = cache.last.is_none_or(|last| last.3 != peel_bid);
    cache.last = Some(key);
    let toe = key.2.then(|| {
        let towards = P2::new(EYE_OFFSET.x, -EYE_OFFSET.z).norm();
        player.at.add(towards.mul(0.86))
    });
    for (occluder, hidden) in &mut cache.blocks {
        let hide = occluder.hides(player.at, &cutaway.view, 2.5)
            || toe.is_some_and(|p| occluder.hides(p, &cutaway.view, 2.5));
        changed |= *hidden != hide;
        *hidden = hide;
    }
    if !changed {
        return;
    }
    for (mut cut, mut material, mut mesh, mut visibility) in &mut parts {
        let hide = cache.blocks[cut.block].1;
        let peel = peel_bid == Some(cut.building_id);
        if hide == cut.hidden && peel == cut.peeled {
            continue;
        }
        cut.hidden = hide;
        cut.peeled = peel;
        if peel {
            *visibility = Visibility::Hidden;
        } else {
            match cut.part {
                Part::Solid => {
                    *visibility = Visibility::Inherited;
                    if hide && cut.glass_mesh.is_none() {
                        let white = meshes.get(&mesh.0).map(|m| {
                            let mut w = m.clone();
                            if let Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) = w.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
                                // Keep the pale outline but let the player read through overlapping roofs.
                                c.iter_mut().for_each(|v| *v = [0.59, 0.70, 0.83, 0.55]);
                            }
                            w
                        });
                        if let Some(w) = white {
                            cut.own_mesh = Some(mesh.0.clone());
                            cut.glass_mesh = Some(meshes.add(w));
                        }
                    }
                    let shape = if hide { &cut.glass_mesh } else { &cut.own_mesh };
                    if let Some(h) = shape {
                        mesh.0 = h.clone();
                    }
                    material.0 = if hide { cutaway.ghost.clone() } else { cutaway.solid.clone() };
                }
                Part::Window => {
                    *visibility = if hide { Visibility::Hidden } else { Visibility::Inherited };
                }
            }
        }
    }
}

pub const VIEW_METRES: f32 = 46.0;
/// The camera stands south-east of you and looks north-west, so the river is up and to the right.
/// It is orthographic, so its distance changes nothing on screen (see sim::cutaway::EYE_OFFSET).
const EYE_OFFSET: Vec3 = Vec3::from_array(sim::cutaway::EYE_OFFSET);

pub fn to_mesh(soup: &Soup) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, soup.pos.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, soup.nor.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, soup.uv.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, soup.col.clone())
        .with_inserted_indices(Indices::U32(soup.idx.clone()))
}

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

fn main() {
    let (city, palette) = match sim::load_heihe() {
        Ok(found) => found,
        Err(why) => {
            eprintln!("Heihe would not load: {why}");
            std::process::exit(1);
        }
    };
    let interiors = sim::interior::build_interiors(&city);
    let ground = Ground::new_with_interiors(&city, &interiors);
    let assets = sim::data_dir().parent().map(|p| p.join("assets")).unwrap_or_else(|| "assets".into());
    let film_dir = arg("--winter-film");
    let shots_dir = arg("--shots");
    let bench_dir = arg("--bench");
    let combat_dir = arg("--combat-shots");
    let menu_dir = arg("--menu-shots");
    let interior_dir = arg("--interior-shots");
    // Taking pictures or timing: no window on anyone's screen, and no waiting for the
    // screen's refresh, which would put a floor of one refresh (16.7 ms at 60 Hz) under every frame.
    let unattended = film_dir.is_some()
        || shots_dir.is_some()
        || bench_dir.is_some()
        || combat_dir.is_some()
        || menu_dir.is_some()
        || interior_dir.is_some();
    let interactive = !unattended;
    let default_hour = if interactive || menu_dir.is_some() { sim::survival::START_HOUR } else { 13.0 };
    let hour = arg("--hour").and_then(|h| h.parse::<f32>().ok()).unwrap_or(default_hour);

    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "东北：俄罗斯入侵 — 黑河".into(),
                    resolution: if film_dir.is_some() {
                        bevy::window::WindowResolution::new(1440, 810).with_scale_factor_override(1.0)
                    } else { (1600, 900).into() },
                    visible: !unattended,
                    present_mode: if unattended { bevy::window::PresentMode::AutoNoVsync } else { bevy::window::PresentMode::Fifo },
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin { file_path: assets.to_string_lossy().into_owned(), ..default() }),
    )
    .insert_resource(Heihe { city, palette, ground })
    .insert_resource(graphics::Graphics::from_env())
    .insert_resource(Clock { hour, speed: 1.0, running: interactive && arg("--hour").is_none(), blackout: false, fog: 0.0, overcast: 0.0, flashlight_on: false })
    .insert_resource(ClearColor(Color::srgb(0.62, 0.70, 0.80)))
    .add_systems(Startup, (setup, sky::setup))
    .add_systems(Update, (zoom, follow, tick, sky::apply, sky::follow_zoom.after(zoom), hud, cut_away, season_town));
    if unattended {
        app.add_systems(Update, walk);
        // A hidden window may count as unfocused, which would hold it to 60 updates a second.
        app.insert_resource(bevy::winit::WinitSettings::continuous());
    }
    audio::install(&mut app, interactive);
    play::install(&mut app, interactive, combat_dir.is_some() || interior_dir.is_some());
    map_ui::install(&mut app, interactive || combat_dir.is_some() || interior_dir.is_some(), interactive);
    menu_ui::install(&mut app, interactive || menu_dir.is_some(), interactive || menu_dir.is_some());
    if let Some(dir) = film_dir {
        film::install(&mut app, dir);
    } else if let Some(dir) = shots_dir {
        shots::install(&mut app, dir);
    } else if let Some(dir) = bench_dir {
        bench::install(&mut app, dir);
    } else if let Some(dir) = combat_dir {
        shots::install_combat(&mut app, dir);
    } else if let Some(dir) = menu_dir {
        shots::install_menu(&mut app, dir);
    } else if let Some(dir) = interior_dir {
        shots::install_interior(&mut app, dir);
    }
    app.run();
}

pub fn setup(
    mut commands: Commands,
    heihe: Res<Heihe>,
    gfx: Res<graphics::Graphics>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    assets: Res<AssetServer>,
    clock: Res<Clock>,
) {
    let season = sim::look::Season::at(clock.hour);
    let scene = sim::scene::build(&heihe.city, &heihe.palette.seasonal(&season));

    let matte = materials.add(StandardMaterial { perceptual_roughness: 0.92, reflectance: 0.18, ..default() });
    let crust = images.add(patina::crust(0.83));
    let masonry = materials.add(StandardMaterial { base_color_texture: Some(images.add(patina::crust(0.42))), perceptual_roughness: 0.9, reflectance: 0.20, ..default() });
    let snowy = materials.add(StandardMaterial { base_color_texture: Some(crust), perceptual_roughness: 0.77, reflectance: 0.3, ..default() });
    let glass = materials.add(StandardMaterial { perceptual_roughness: 0.18, reflectance: 0.6, ..default() });
    // Their light is in real units, so the camera's exposure must apply to it:
    // a lit window is invisible at noon and bright at night, as it is.
    // A lit room behind glass and a curtain: a few tens of candelas per square metre.
    let window_glow = materials.add(StandardMaterial {
        perceptual_roughness: 0.4,
        emissive: LinearRgba::new(22.0, 14.5, 6.6, 1.0),
        emissive_exposure_weight: 1.0,
        ..default()
    });
    let lamp_glow = materials.add(StandardMaterial { perceptual_roughness: 0.5, emissive_exposure_weight: 1.0, ..default() });

    let ghost = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 1.0, 1.0, 0.16),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.9,
        unlit: !gfx.ghost_lit,
        ..default()
    });
    let view = sim::cutaway::View::from_offset(EYE_OFFSET.to_array());
    let town = TownMaterials {
        masonry: masonry.clone(),
        matte: matte.clone(),
        snowy,
        glass: glass.clone(),
        window_glow: window_glow.clone(),
        lamp_glow: lamp_glow.clone(),
    };
    spawn_town(&mut commands, &scene, &season, &mut meshes, &town);
    commands.insert_resource(town);
    commands.insert_resource(SeasonShown(season));
    // A speck of the cut-away material that is always on screen, so its shader is built at the
    // start. Otherwise the first time a building is cut away the whole frame comes out empty.
    // Made by to_mesh like every building, so it has the same vertex layout and the
    // pipeline built for it is the one a cut-away building uses.
    let mut dot = Soup::default();
    dot.boxed(P2::new(0.0, 0.0), 0.0, [0.02, 0.02, 0.02], 0.0, sim::look::Rgb { r: 1.0, g: 1.0, b: 1.0 });
    let speck = commands.spawn((Mesh3d(meshes.add(to_mesh(&dot))), MeshMaterial3d(ghost.clone()), Transform::from_xyz(0.0, 0.01, 0.0), Speck)).id();
    commands.insert_resource(Cutaway { view, solid: masonry, ghost });
    commands.insert_resource(Mats { matte: matte.clone(), glass: glass.clone(), glow: window_glow.clone() });
    commands.insert_resource(sky::GlowMaterials { lamps: lamp_glow, windows: window_glow.clone() });

    let sodium = heihe.palette.get("lamp_sodium");
    // One light per lamp head, or one per post as bright as its heads together.
    let lights: Vec<([f32; 3], f32)> = if gfx.lamp_per_head {
        scene.lamp_heads.iter().map(|h| (*h, 1.0)).collect()
    } else {
        scene.lamp_posts.iter().map(|(at, heads)| (*at, *heads as f32)).collect()
    };
    for (head, heads) in &lights {
        commands.spawn((
            // A 250 W sodium lamp gives about 28,000 lumens. sky::apply shows the lights after dark.
            PointLight {
                color: Color::srgb(sodium.r, sodium.g, sodium.b),
                intensity: 62_000.0 * heads,
                range: 22.0,
                radius: graphics::lamp_radius(&gfx),
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_xyz(head[0], head[1], head[2]),
            Visibility::Hidden,
            sky::StreetLamp,
        ));
    }

    boards::spawn(&mut commands, &scene.boards, &mut meshes, &mut materials, &mut images);

    // The articulated figure is replaced in play::setup_play, starting with a seed mesh here.
    let me = sim::figure::build_figure(&sim::figure::FigureOpts::default(), &sim::figure::pose(sim::figure::AnimState::Idle, 0.0, 0.0, 0.0));
    let spawn = heihe.city.spawn;
    commands.spawn((
        Mesh3d(meshes.add(to_mesh(&me))),
        MeshMaterial3d(matte),
        Transform::from_xyz(spawn.x, 0.0, -spawn.y),
        Player { at: spawn },
    )).add_child(speck);

    let eye = commands.spawn((
        Camera3d::default(),
        Projection::from(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical { viewport_height: VIEW_METRES },
            near: graphics::near_plane(1.0),
            far: 2200.0,
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_translation(Vec3::new(spawn.x, 0.0, -spawn.y) + EYE_OFFSET).looking_at(Vec3::new(spawn.x, 1.0, -spawn.y), Vec3::Y),
        gfx.msaa,
        gfx.shadows,
        bevy::camera::Exposure { ev100: 12.0 },
        bevy::pbr::DistanceFog {
            color: Color::NONE,
            falloff: bevy::pbr::FogFalloff::Linear { start: 900.0, end: 1200.0 },
            ..default()
        },
        Eye { zoom: 1.0, cam_pan: P2::default() },
    )).id();
    if gfx.prepass {
        commands.entity(eye).insert(bevy::core_pipeline::prepass::DepthPrepass);
    }

    let font: Handle<Font> = assets.load("fonts/NotoSansSC-VF.ttf");
    commands.spawn((
        Text::new(""),
        TextFont { font: font.clone().into(), font_size: bevy::text::FontSize::Px(22.0), ..default() },
        TextColor(Color::WHITE),
        TextShadow::default(),
        Node { position_type: PositionType::Absolute, top: Val::Px(20.0), left: Val::Px(26.0), ..default() },
        ClockText,
    ));
    commands.spawn((
        Text::new("地图数据 © OpenStreetMap 贡献者（ODbL）· 建筑轮廓 CMAB（CC BY 4.0）   WASD 走 · Shift 跑 · 滚轮 缩放 · Tab / +- / [] 调速(1x-16x)"),
        TextFont { font: font.into(), font_size: bevy::text::FontSize::Px(13.0), ..default() },
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        TextShadow::default(),
        Node { position_type: PositionType::Absolute, bottom: Val::Px(10.0), left: Val::Px(16.0), ..default() },
    ));
}

/// The town's meshes: the ground, the far bank, the Chinese bank one building at a
/// time (so the one in front of you can be cut away), the street furniture, the
/// windows and the lamp heads. The lamps' lights and the signboards stand where they
/// stand whatever the season, so they are not here.
fn spawn_town(commands: &mut Commands, scene: &sim::scene::Scene, season: &sim::look::Season, meshes: &mut Assets<Mesh>, m: &TownMaterials) {
    commands.insert_resource(play::snow::Surface::bake(&scene.ground));
    // Snow is a little glossier than earth and grass.
    if season.snow == sim::look::SnowCover::None {
        commands.spawn((Mesh3d(meshes.add(patina::plain(&scene.ground))), MeshMaterial3d(m.matte.clone()), TownMesh));
    } else {
        for tile in patina::tiles(&scene.ground) {
            commands.spawn((Mesh3d(meshes.add(patina::surface(&tile))), MeshMaterial3d(m.snowy.clone()), TownMesh));
        }
    }
    commands.spawn((Mesh3d(meshes.add(patina::plain(&scene.buildings))), MeshMaterial3d(m.matte.clone()), TownMesh));
    let view = sim::cutaway::View::from_offset(EYE_OFFSET.to_array());
    let mut cuts = TownCuts::default();
    for (index, block) in scene.blocks.iter().enumerate() {
        // The same occluder the sim's tests check.
        cuts.blocks.push((sim::cutaway::Occluder::of_block(block, &view), false));
        commands.spawn((
            Mesh3d(meshes.add(patina::surface(&block.solid))),
            MeshMaterial3d(m.masonry.clone()),
            Cut { block: index, building_id: block.id, part: Part::Solid, hidden: false, peeled: false, own_mesh: None, glass_mesh: None },
            TownMesh,
        ));
        if block.glass.triangles() > 0 {
            commands.spawn((
                Mesh3d(meshes.add(patina::plain(&block.glass))),
                MeshMaterial3d(m.glass.clone()),
                Cut { block: index, building_id: block.id, part: Part::Window, hidden: false, peeled: false, own_mesh: None, glass_mesh: None },
                TownMesh,
            ));
        }
        if block.lit.triangles() > 0 {
            commands.spawn((
                Mesh3d(meshes.add(patina::plain(&block.lit))),
                MeshMaterial3d(m.window_glow.clone()),
                Cut { block: index, building_id: block.id, part: Part::Window, hidden: false, peeled: false, own_mesh: None, glass_mesh: None },
                TownMesh,
            ));
        }
    }
    for chunk in scene.props.chunks(54.0) {
        commands.spawn((Mesh3d(meshes.add(patina::plain(&chunk))), MeshMaterial3d(m.matte.clone()), TownMesh));
    }
    if scene.glass.triangles() > 0 {
        commands.spawn((Mesh3d(meshes.add(patina::plain(&scene.glass))), MeshMaterial3d(m.glass.clone()), TownMesh));
    }
    if scene.lit.triangles() > 0 {
        commands.spawn((Mesh3d(meshes.add(patina::plain(&scene.lit))), MeshMaterial3d(m.window_glow.clone()), TownMesh));
    }
    for chunk in scene.lamp_glow.chunks(120.0) {
        commands.spawn((Mesh3d(meshes.add(patina::plain(&chunk))), MeshMaterial3d(m.lamp_glow.clone()), TownMesh));
    }
    commands.insert_resource(cuts);
}

/// When the season turns (the snow goes or comes, the river opens or freezes, the
/// leaves come out or turn or fall), the town is drawn again in the new season's
/// colours. That is a handful of times a year.
fn season_town(
    mut commands: Commands,
    clock: Res<Clock>,
    heihe: Res<Heihe>,
    town: Option<Res<TownMaterials>>,
    mut shown: Option<ResMut<SeasonShown>>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<TownMesh>>,
) {
    let (Some(town), Some(shown)) = (town, shown.as_deref_mut()) else { return };
    let season = sim::look::Season::at(clock.hour);
    if season == shown.0 {
        return;
    }
    let t0 = std::time::Instant::now();
    for e in &old {
        commands.entity(e).despawn();
    }
    let scene = sim::scene::build(&heihe.city, &heihe.palette.seasonal(&season));
    spawn_town(&mut commands, &scene, &season, &mut meshes, &town);
    info!("the town drawn again for {:?} in {:?}", season, t0.elapsed());
    shown.0 = season;
}

fn walk(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, heihe: Res<Heihe>, mut player: Single<(&mut Player, &mut Transform)>) {
    // Screen up is north-west on the map, screen right is north-east.
    let up = P2::new(-0.7071, 0.7071);
    let right = P2::new(0.7071, 0.7071);
    let mut wish = P2::new(0.0, 0.0);
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        wish = wish.add(up);
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        wish = wish.sub(up);
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        wish = wish.add(right);
    }
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        wish = wish.sub(right);
    }
    if wish.len() < 0.1 {
        return;
    }
    let speed = if keys.pressed(KeyCode::ShiftLeft) { 6.0 } else { 3.4 };
    let (who, transform) = &mut *player;
    let to = who.at.add(wish.norm().mul(speed * time.delta_secs()));
    who.at = heihe.ground.step(who.at, to, 0.35);
    transform.translation = Vec3::new(who.at.x, 0.0, -who.at.y);
    let face = wish.norm();
    // The figure is built facing map south, which is +z in the world.
    transform.rotation = Quat::from_rotation_y(face.x.atan2(-face.y));
}

fn zoom(
    mut wheel: MessageReader<MouseWheel>,
    mut eye: Single<(&mut Eye, &mut Projection)>,
    menu: Option<Res<menu_ui::MenuScreen>>,
    map: Option<Res<map_ui::TacticalMap>>,
) {
    if menu.is_some_and(|m| *m != menu_ui::MenuScreen::Playing) || map.is_some_and(|m| m.open) {
        wheel.clear();
        return;
    }
    let mut turn = 0.0;
    for m in wheel.read() {
        turn += m.y;
    }
    if turn == 0.0 {
        return;
    }
    let (eye, projection) = &mut *eye;
    eye.zoom = (eye.zoom * 1.1f32.powf(turn)).clamp(0.12, 6.5);
    set_zoom(projection, eye.zoom);
}

pub fn set_zoom(projection: &mut Projection, zoom: f32) {
    if let Projection::Orthographic(ortho) = projection {
        ortho.scaling_mode = ScalingMode::FixedVertical { viewport_height: VIEW_METRES / zoom };
        ortho.near = graphics::near_plane(zoom);
    }
}

fn follow(game:Option<Res<play::PlayState>>,tape:Res<play::take::Tape>, player: Single<&Transform, (With<Player>, Without<Eye>)>, mut eye: Single<(&Eye, &mut Transform)>) {
    let (eye_c, eye_tf) = &mut *eye;
    let mut offset=eye_c.cam_pan.add(tape.lead);
     if let Some(play)=game.filter(|p|p.started&&!tape.active()&&p.sim.active_interior.is_some()){
         if let Some(job)=&play.sim.errands().job {
             let t=(job.elapsed/job.plan.task.seconds()).clamp(0.,1.);
             let ease=(t*std::f32::consts::PI).sin().powi(2);
             offset=offset.add(job.focus.sub(job.from).mul(0.28*ease));
         }
     }
    let target = player.translation + Vec3::new(offset.x, 1.0, -offset.y);
    let next = Transform::from_translation(target + EYE_OFFSET).looking_at(target, Vec3::Y);
    if eye_tf.translation != next.translation || eye_tf.rotation != next.rotation {
        eye_tf.translation = next.translation;
        eye_tf.rotation = next.rotation;
    }
}

fn tick(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut clock: ResMut<Clock>,
    play: Option<Res<play::PlayState>>,
    menu: Option<Res<menu_ui::MenuScreen>>,
) {
    if menu.is_some_and(|m| *m != menu_ui::MenuScreen::Playing) {
        return;
    }
    if play.is_some() {
        return;
    }
    if clock.running {
        clock.hour += time.delta_secs() * clock.speed * 15.0 / 3600.0;
    }
    // [ and ] turn the clock by hand, to look at the city in any light.
    if keys.pressed(KeyCode::BracketRight) {
        clock.hour += time.delta_secs() * 2.0;
    }
    if keys.pressed(KeyCode::BracketLeft) {
        clock.hour = (clock.hour - time.delta_secs() * 2.0).max(0.0);
    }
}

fn hud(clock: Res<Clock>, player: Single<&Player>, heihe: Res<Heihe>, mut text: Single<&mut Text, With<ClockText>>, mut address: Local<Option<(f32, f32, String)>>) {
    // The nearest named street, so you know where in Heihe you are.
    if heihe.is_changed() || address.as_ref().is_none_or(|(x, y, _)| (*x, *y) != (player.at.x, player.at.y)) {
        let mut street = "";
        let mut best = 40.0;
        for road in heihe.city.roads.iter().filter(|r| !r.name.is_empty()) {
            let d = sim::geom::dist_to_polyline(player.at, &road.line);
            if d < best {
                best = d;
                street = &road.name;
            }
        }
        let ice = if heihe.ground.on_ice(player.at) { "黑龙江冰面" } else { street };
        *address = Some((player.at.x, player.at.y, ice.to_owned()));
    }
    let ice = &address.as_ref().unwrap().2;
    let spd = if clock.speed > 1.05 { format!("  [{}x加速]", clock.speed as u32) } else { String::new() };
    let (date, time) = {
        let full = sim::clock::label(clock.hour);
        let mut parts = full.splitn(2, ' ');
        (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string())
    };
    let day_n = sim::clock::day_index(clock.hour) + 1;
    let line = format!("2031年{date}  第{day_n}天  黑河\n{time}{spd}  {ice}    北 ↗");
    // Only when it changes: setting the text lays it out again.
    if text.0 != line {
        text.0 = line;
    }
}

#[cfg(test)]
mod frame_tests;
