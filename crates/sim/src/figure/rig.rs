//! Rigid joint palette shared by the static crowds and live player skins.
//! All matrices are in figure space. The GPU adds the actor root exactly once.
use super::*;

pub const BONES: usize = 20;

fn leg_frames(origin: [f32; 3], target: [f32; 3], twist: f32, pitch_toe: f32) -> [Frame; 3] {
    let [x, y, z] = std::array::from_fn(|i| target[i] - origin[i]);
    let d = (x * x + y * y + z * z)
        .sqrt()
        .clamp(0.021, THIGH_LEN + SHIN_LEN - 0.0001);
    let knee = ((d * d - THIGH_LEN.powi(2) - SHIN_LEN.powi(2)) / (2.0 * THIGH_LEN * SHIN_LEN))
        .clamp(-1.0, 1.0)
        .acos();
    let bend = ((d * d + THIGH_LEN.powi(2) - SHIN_LEN.powi(2)) / (2.0 * THIGH_LEN * d))
        .clamp(-1.0, 1.0)
        .acos();
    let pitch = -z.atan2(x.hypot(y)) - bend;
    let thigh = Frame {
        pos: origin,
        rot: mul_m(mat_z(x.atan2(-y)), mat_x(pitch)),
    };
    let calf = thigh.child([0.0, -THIGH_LEN, 0.0], knee, 0.0, 0.0);
    let foot = Frame {
        pos: calf.point([0.0, -SHIN_LEN, 0.0]),
        rot: mul_m(mat_y(twist), mat_x(pitch_toe)),
    };
    [thigh, calf, foot]
}

pub fn joints(opts: &FigureOpts, p: &Pose) -> [Frame; BONES] {
    let k = if opts.female { 0.95 } else { 1.0 };
    let mut hip_y = p.hip_y;
    let mut hips = Frame::root()
        .child([p.drift[0], hip_y, p.drift[1]], p.body_x, 0.0, p.body_z)
        .child([0.0; 3], 0.0, p.hip_yaw, 0.0);
    let offsets = [[0.105 * k, 0.0, 0.0], [-0.105 * k, 0.0, 0.0]];
    if let Some(feet) = p.contacts {
        for (i, goal) in feet.iter().enumerate() {
            let root = hips.point(offsets[i]);
            let r2 = (root[0] - goal[0]).powi(2) + (root[2] - goal[2]).powi(2);
            let reach = ((THIGH_LEN + SHIN_LEN - 0.001).powi(2) - r2)
                .max(0.0)
                .sqrt();
            hip_y = hip_y.min(goal[1] + reach - (root[1] - p.hip_y));
        }
        hips.pos[1] = hip_y.max(0.45);
    }
    let hem = hips.child([0.0; 3], p.hem, 0.0, p.stride * 0.048);
    let spine = hips.child([0.0, 0.09, 0.0], p.sp_x, p.sp_y, 0.0);
    let chest = spine.child([0.0, 0.36, 0.0], p.ch_x, p.ch_y, 0.0);
    let neck = chest.child([0.0, 0.09, 0.0], p.hd_x * 0.36, p.hd_y * 0.36, 0.0);
    let head = neck.child([0.0, 0.09, 0.0], p.hd_x * 0.64, p.hd_y * 0.64, 0.0);
    let pack = chest.child(
        [0.0, 0.012 * p.stride.abs(), 0.0],
        -p.hem * 0.35,
        0.0,
        -0.048 * p.stride,
    );
    let leg = |i: usize, th, roll, sh, ft| {
        if let Some(goals) = p.contacts {
            return leg_frames(
                hips.point(offsets[i]),
                goals[i],
                if i == 0 { 0.052 } else { -0.052 },
                p.toe_pitch[i],
            );
        }
        let thigh = hips.child(offsets[i], th, 0.0, roll);
        let calf = thigh.child([0.0, -THIGH_LEN, 0.0], sh, 0.0, 0.0);
        let foot = calf.child([0.0, -SHIN_LEN, 0.0], ft, 0.0, 0.0);
        [thigh, calf, foot]
    };
    let [tl, sl, fl] = leg(0, p.th_l, p.th_lz, p.sh_l, p.ft_l);
    let [tr, sr, fr] = leg(1, p.th_r, p.th_rz, p.sh_r, p.ft_r);
    let [(ul, ll, hl), (ur, lr, hr)] = arms(chest, p, k, opts.item);
    let scarf = chest.child([-0.09, 0.084, -0.128], 0.29 + p.scarf[0], 0., p.scarf[1]);
    let mut frames = [
        hips, hem, spine, chest, neck, head, tl, sl, fl, tr, sr, fr, ul, ll, hl, ur, lr, hr, pack,
        scarf,
    ];
    if p.grounded && p.contacts.is_none() {
        // Support function of the actual boot box. No vertex traversal.
        let base = |f: Frame| {
            let r = f.rot[1];
            f.point([0.0, -0.035, 0.04])[1]
                - 0.0575 * r[0].abs()
                - 0.04 * r[1].abs()
                - 0.115 * r[2].abs()
        };
        let floor = base(fl).min(base(fr));
        for f in &mut frames {
            f.pos[1] -= floor;
        }
    }
    frames
}

/// One weight per vertex. Bind positions are in the owning joint's axes.
pub fn bind(opts: &FigureOpts) -> (Soup, Vec<u16>) {
    let mut owners = Vec::new();
    let geometry = emit(opts, &[Frame::root(); BONES], Some(&mut owners));
    (geometry, owners)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_vertices_reconstruct_the_authored_model_for_all_hands() {
        for item in [
            HeldItem::None,
            HeldItem::Radio,
            HeldItem::Molotov,
            HeldItem::Rifle,
        ] {
            let opts = FigureOpts {
                item,
                coat_upgrade: true,
                ..Default::default()
            };
            let (mesh, owners) = bind(&opts);
            assert_eq!(owners.len(), mesh.pos.len());
            for state in [
                AnimState::Crouch,
                AnimState::Walk,
                AnimState::Vault,
                AnimState::Dead,
            ] {
                let p = pose(state, 2.2, 1.6, 0.5);
                let bones = joints(&opts, &p);
                let model = build_figure(&opts, &p);
                assert_eq!(mesh.idx, model.idx);
                assert_eq!(mesh.col, model.col);
                for (i, id) in owners.iter().enumerate() {
                    let m = bones[*id as usize];
                    for (a, b) in m
                        .point(mesh.pos[i])
                        .into_iter()
                        .zip(model.pos[i])
                        .chain(m.dir(mesh.nor[i]).into_iter().zip(model.nor[i]))
                    {
                        assert!(
                            (a - b).abs() < 0.0001,
                            "{state:?} joint {id} vertex {i}: {a} {b}"
                        );
                    }
                }
            }
        }
    }
}

/// Reach with one free hand. Blend the wrist in chest coordinates before
/// solving, preserving both segment lengths during approach and release.
pub fn brace(frames: &mut [Frame; BONES], left: bool, target: [f32; 3], weight: f32) {
    if weight <= 0. {
        return;
    }
    let chest = frames[3];
    let start = if left { 12 } else { 15 };
    let mut wrist = frames[start + 2];
    let local = |world: [f32; 3]| {
        let v: [f32; 3] = std::array::from_fn(|i| world[i] - chest.pos[i]);
        std::array::from_fn(|i| (0..3).map(|j| v[j] * chest.rot[j][i]).sum::<f32>())
    };
    wrist.pos = local(std::array::from_fn(|i| {
        wrist.pos[i] + (target[i] - wrist.pos[i]) * weight.clamp(0., 1.)
    }));
    wrist.rot = Frame::root().rot;
    let (a, b, c) = arm_frames(chest, local(frames[start].pos), wrist);
    frames[start..start + 3].copy_from_slice(&[a, b, c]);
}

#[test]
fn touching_a_wall_does_not_stretch_the_arm_or_shift_the_feet() {
    let pose = super::pose(super::AnimState::Idle, 0., 0., 0.);
    let mut f = joints(&FigureOpts::default(), &pose);
    let feet = [f[8].pos, f[11].pos];
    for w in [0.2, 0.55, 1.] {
        brace(&mut f, true, [1.2, 1.2, 0.3], w);
        for (j, len) in [(12, 0.27), (13, 0.26)] {
            let d = (0..3)
                .map(|i| (f[j].pos[i] - f[j + 1].pos[i]).powi(2))
                .sum::<f32>()
                .sqrt();
            assert!((d - len).abs() < 0.001);
        }
        assert_eq!(feet, [f[8].pos, f[11].pos]);
    }
}
