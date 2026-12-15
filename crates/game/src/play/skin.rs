//! One immutable mesh per outfit. Only the joint transforms change per frame.
//! Street crowds still batch identical frames and don't spawn extra entities.
use super::{
    actor_mesh,
    driver::{Driver, Input},
    motion::Actor,
    PlayState,
};
use bevy::{
    camera::visibility::DynamicSkinnedMeshBounds,
    mesh::{
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
        VertexAttributeValues,
    },
    prelude::*,
};
use sim::{
    figure::{rig, FigureOpts, HeldItem, Role},
    look::Rgb,
};

#[derive(Component, Default)]
pub(crate) struct Live {
    driver: Driver,
    gesture: super::living::Gesture,
    pub(super) trail: super::snow::Trail,
}

#[derive(Resource)]
pub(super) struct Skins([(FigureOpts, Handle<Mesh>); 8]);

fn outfit(v: usize) -> FigureOpts {
    FigureOpts {
        role: Role::Civilian,
        coat: Rgb {
            r: 0.08,
            g: 0.09,
            b: 0.11,
        },
        pants: Rgb {
            r: 0.12,
            g: 0.14,
            b: 0.18,
        },
        item: [
            HeldItem::None,
            HeldItem::Rifle,
            HeldItem::Radio,
            HeldItem::Molotov,
        ][v / 2],
        coat_upgrade: v & 1 != 0,
        ..default()
    }
}

fn skin(opts: &FigureOpts) -> Mesh {
    let (soup, ids) = rig::bind(opts);
    let count = ids.len();
    actor_mesh(soup)
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(ids.into_iter().map(|i| [i, 0, 0, 0]).collect()),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_WEIGHT,
            vec![[1.0, 0.0, 0.0, 0.0]; count],
        )
        .with_generated_skinned_mesh_bounds()
        .expect("joint index and weight for each vertex")
}

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut inverse: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut actors: Query<(Entity, &mut Mesh3d), With<Live>>,
) {
    let poses = inverse.add(vec![Mat4::IDENTITY; rig::BONES]);
    let skins = Skins(std::array::from_fn(|v| {
        let opts = outfit(v);
        (opts, meshes.add(skin(&opts)))
    }));
    for (entity, mut mesh) in &mut actors {
        let joints: Vec<_> = (0..rig::BONES)
            .map(|_| commands.spawn(Transform::IDENTITY).id())
            .collect();
        mesh.0 = skins.0[0].1.clone();
        commands.entity(entity).add_children(&joints).insert((
            SkinnedMesh {
                joints,
                inverse_bindposes: poses.clone(),
            },
            DynamicSkinnedMeshBounds,
        ));
    }
    commands.insert_resource(skins);
}

pub(super) fn apply(
    play: Res<PlayState>,
    town: Res<crate::Heihe>,
    streets: Res<super::living::Streets>,
    mut tape: ResMut<super::take::Tape>,
    mut parcels:ResMut<super::errands::Hands>,
    skins: Res<Skins>,
    mut actors: Query<(Entity, &mut Live, &SkinnedMesh, &mut Mesh3d, &Visibility)>,
    batch: Res<super::snow::Batch>,
    mut visible: Single<&mut Visibility, (With<super::snow::Marks>, Without<Live>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    surface: Res<super::snow::Surface>,
    season: Res<crate::SeasonShown>,
    mut transforms: Query<&mut Transform>,
    mut audio: ResMut<crate::audio::AudioQueue>,
) {
    let sim = &play.sim;
    parcels.0 = [None;4];
    let mut marks = sim::soup::Soup::default();
    let winter = season.0.snow != sim::look::SnowCover::None;
    for (entity, mut view, rig, mut mesh, vis) in &mut actors {
        let outside = sim.active_interior.is_none();
        if *vis == Visibility::Hidden {
            view.driver = Driver::default();
            view.trail = Default::default();
            continue;
        }
        let input = {
            Input {
                id: 0,
                at: sim.player_at,
                facing: sim.player_facing,
                floor: sim.player_floor,
                time: sim.sim_time,
                actor: Actor {
                    state: sim.player_anim,
                    speed: sim.player_speed,
                    phase: sim.player_phase,
                    low: sim.player_in_cover,
                    vault: sim.player_vault_t,
                },
                body: &sim.body,
                inv: &sim.inv,
                search: sim.search_hold,
                cooldown: sim.player_shoot_cd,
            }
        };
        let (id, at, t, speed, vault) = (
            input.id,
            input.at,
            input.time,
            input.actor.speed,
            input.actor.vault,
        );
        let alive = input.actor.state != sim::figure::AnimState::Dead;
        let state = input.actor.state;
        let (mut variant, mut pose) = view.driver.sample(input);
        let local = true;
        let playback = if local { tape.sample().copied() } else { None };
        if let Some(frame) = playback {
            variant = frame.outfit;
        }
        let seat = if local {sim.life_seat()}else{id as usize};
         let errand = &sim.district.players[seat.min(3)];
         let busy = alive && playback.is_none() && (errand.bike.riding || errand.job.is_some());
         if busy {variant &= 1;}
         let yaw = if busy && errand.bike.riding {errand.bike.yaw}else{view.driver.heading};
        view.gesture.shape(
            sim,
            &town.ground,
            &surface,
            &mut pose,
            id,
            at,
            yaw,
            state,
            speed,
            variant < 2,
            outside,
        );
        if play.started && !busy && view.driver.landed {
            audio.footstep = Some(sim.player_speed > 4.2);
        }
        let (opts, handle) = &skins.0[variant as usize];
        if mesh.0 != *handle {
            mesh.0 = handle.clone();
        }
        if busy {super::errands::pose(errand,&mut pose);}
         let mut joints = rig::joints(opts, &pose);
         let parcel = if busy {super::errands::hold(errand,&mut joints)}
         else {view.gesture.touch(&mut joints);None};
        // Diagnostic stills can place the camera actor away from the simulation.
        // In live play both local and replicated seats use the same surface and yaw.
        let mut root = transforms.get_mut(entity).expect("actor transform");
        if let Some(frame) = playback {
            joints = frame.joints;
            root.set_if_neq(frame.root);
        } else if play.started
            && (root.translation.x - at.x).abs() < 0.001
            && (root.translation.z + at.y).abs() < 0.001
        {
            let facing = yaw;
            let contact = view.driver.strike;
            root.rotation = Quat::from_rotation_y(facing + std::f32::consts::FRAC_PI_2);
            if outside {
                root.translation.y = surface.at(at) + super::vault_hop_y(vault);
            }
            if local && outside && alive && !play.paused {
                tape.record(super::take::Sample {
                    time: t,
                    root: *root,
                    joints,
                    outfit: variant,
                });
            } else if local && !outside {
                *tape = default();
            }
            if let Some(at) = parcel {
                 parcels.0[seat.min(3)]=Some(Transform::from_translation(root.transform_point(at)).with_rotation(root.rotation));
             }
             let head = &joints[5];
            let rot = Mat3::from_cols_array_2d(&head.rot).transpose();
            let mouth = root
                .transform_point(Vec3::from_array(head.pos) + rot * Vec3::new(0., 0.056, 0.097));
            view.trail.draw(
                &mut marks,
                &surface,
                super::snow::Sample {
                    id,
                    at,
                    t,
                    mouth,
                    contact,
                    speed,
                    alive,
                    winter,
                    outdoors: outside,
                    on_ground: pose.grounded && !busy,
                    dir: sim::geom::P2::new(facing.cos(), facing.sin()),
                },
            );
        } else {
            view.trail = Default::default();
        }
        for (&joint, frame) in rig.joints.iter().zip(joints) {
            let mut t = transforms
                .get_mut(joint)
                .expect("joint lives with its actor");
            let basis = Mat3::from_cols_array_2d(&frame.rot).transpose();
            t.set_if_neq(
                Transform::from_translation(Vec3::from_array(frame.pos))
                    .with_rotation(Quat::from_mat3(&basis).normalize()),
            );
        }
    }
    if play.started {
        streets.air(&mut marks, sim, &surface);
    }
    if marks.pos.is_empty() {
        visible.set_if_neq(Visibility::Hidden);
    } else if !play.paused || **visible == Visibility::Hidden {
        meshes
            .insert(batch.0.id(), crate::to_mesh(&marks))
            .expect("the batch owns its mesh id");
        visible.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_outfit_has_valid_joint_weights_and_bounds() {
        for v in 0..8 {
            let mut mesh = skin(&outfit(v));
            let gpu = mesh.take_gpu_data().unwrap();
            let Some(VertexAttributeValues::Uint16x4(j)) =
                gpu.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)
            else {
                panic!("missing joints")
            };
            assert!(j.iter().all(|i| (i[0] as usize) < rig::BONES));
            assert_eq!(j.len(), gpu.count_vertices());
        }
    }
}
