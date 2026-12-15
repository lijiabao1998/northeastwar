//! Deterministic checks on the same Heihe data and meshes used for play.
use super::*;

#[test]
fn winter_batches_keep_the_geometry_and_reduce_the_payload() {
    let (city, palette) = sim::load_heihe().unwrap();
    let winter = sim::look::Season::at(18.);
    let scene = sim::scene::build(&city, &palette.seasonal(&winter));
    let (mut before, mut after, mut triangles) = (0usize, 0usize, 0usize);
    let mut measure = |s: &Soup, textured: bool, formerly_expanded: bool| {
        let mesh = if textured {
            patina::surface(s)
        } else {
            patina::plain(s)
        };
        let indices = mesh.indices().unwrap();
        assert_eq!(mesh.count_vertices(), s.pos.len());
        assert_eq!(indices.len(), s.idx.len());
        assert!(indices.iter().eq(s.idx.iter().map(|&i| i as usize)));
        assert_eq!(mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0), textured);
        let old_count = if formerly_expanded {
            s.idx.len()
        } else {
            s.pos.len()
        };
        before += 48 * old_count + 4 * s.idx.len();
        after += (if textured { 48 } else { 40 }) * mesh.count_vertices()
            + (if matches!(indices, Indices::U16(_)) {
                2
            } else {
                4
            }) * indices.len();
        triangles += s.triangles();
    };
    for tile in patina::tiles(&scene.ground) {
        measure(&tile, true, false);
    }
    for b in &scene.blocks {
        measure(&b.solid, true, false);
        measure(&b.glass, false, false);
        measure(&b.lit, false, false);
    }
    for s in [&scene.buildings, &scene.glass, &scene.lit] {
        measure(s, false, false);
    }
    for s in [&scene.props, &scene.lamp_glow] {
        let chunks = s.chunks(120.);
        assert_eq!(
            chunks.iter().map(Soup::triangles).sum::<usize>(),
            s.triangles()
        );
        for chunk in chunks {
            measure(&chunk, false, true);
        }
    }
    println!("winter triangles={triangles} vertex+index bytes before={before} after={after}");
    assert!(after < before);
}

#[test]
fn cutaway_matches_the_direct_test_across_motion_zoom_and_town_rebuilds() {
    let (city, palette) = sim::load_heihe().unwrap();
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .insert_resource(Cutaway {
            view: sim::cutaway::View::from_offset(EYE_OFFSET.to_array()),
            solid: default(),
            ghost: default(),
        })
        .add_systems(Update, cut_away);
    let player = app.world_mut().spawn(Player { at: city.spawn }).id();
    let camera = app
        .world_mut()
        .spawn(Eye {
            zoom: 1.,
            cam_pan: default(),
        })
        .id();
    let view = sim::cutaway::View::from_offset(EYE_OFFSET.to_array());
    let mut parts = Vec::new();
    let mut hits = 0;
    for hour in [18., 24. * 180.] {
        for e in parts.drain(..) {
            app.world_mut().despawn(e);
        }
        let season = sim::look::Season::at(hour);
        let scene = sim::scene::build(&city, &palette.seasonal(&season));
        let mut cache = TownCuts::default();
        for (block, b) in scene.blocks.iter().enumerate() {
            cache
                .blocks
                .push((sim::cutaway::Occluder::of_block(b, &view), false));
            for part in [Part::Solid, Part::Window] {
                let id = app
                    .world_mut()
                    .spawn((
                        Cut {
                            block,
                            building_id: b.id,
                            part,
                            hidden: false,
                            peeled: false,
                            own_mesh: None,
                            glass_mesh: None,
                        },
                        MeshMaterial3d::<StandardMaterial>::default(),
                        Mesh3d::default(),
                        Visibility::Inherited,
                    ))
                    .id();
                parts.push(id);
            }
        }
        app.insert_resource(cache);
        let towards = P2::new(EYE_OFFSET.x, -EYE_OFFSET.z).norm();
        for step in [0, 0, 1, 2, 9, 25, -17, 0] {
            let at = city.spawn.add(P2::new(step as f32 * 2., step as f32));
            for zoom in [1., 1., 2., 1.] {
                app.world_mut().get_mut::<Player>(player).unwrap().at = at;
                app.world_mut().get_mut::<Eye>(camera).unwrap().zoom = zoom;
                app.update();
                let cache = app.world().resource::<TownCuts>();
                for (i, (mask, _)) in cache.blocks.iter().enumerate() {
                    let hidden = mask.hides(at, &view, 2.5)
                        || (zoom > 1.5 && mask.hides(at.add(towards.mul(0.86)), &view, 2.5));
                    hits += usize::from(hidden);
                    for &e in &parts[2 * i..2 * i + 2] {
                        assert_eq!(app.world().get::<Cut>(e).unwrap().hidden, hidden);
                    }
                }
            }
        }
    }
    assert!(hits > 0);
}
