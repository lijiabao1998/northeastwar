//! Changes are derived from calendar and saved household history. Snow and
//! puddles lie on the sampled street surface, never over the sill or in a room.
use super::{
    living::{COAL, CYAN, FROST, OAK, PAPER, RED, WOOD},
    snow::Surface,
};
use sim::{
    geom::{hash01, P2},
    look::Rgb,
    soup::Soup,
    street::Front,
};
const PINE: Rgb = Rgb {
    r: 0.24,
    g: 0.39,
    b: 0.21,
};
const SLUSH: Rgb = Rgb {
    r: 0.405,
    g: 0.432,
    b: 0.441,
};
const ICE: Rgb = Rgb {
    r: 0.514,
    g: 0.629,
    b: 0.705,
};
const RUST: Rgb = Rgb {
    r: 0.691,
    g: 0.323,
    b: 0.133,
};

pub fn verge(g: &mut Soup, surface: &Surface, at: P2, dir: P2, f: Front, i: usize, snow: bool) {
    let pt = |x: f32, z: f32| at.add(dir.mul(x)).add(dir.right().mul(z));
    let yaw = dir.y.atan2(dir.x);
    let noise = |offset| hash01(i as i64, offset);
    let height = surface.at(at);
    // Drain grates and the treaded patch along the street edge.
    let p = pt(0.86, 1.02);
    let floor = surface.at(p);
    if (floor - height).abs() < 0.21 {
        g.boxed(p, floor + 0.009, [0.49, 0.01, 0.292], yaw, SLUSH);
        for j in -2..=2 {
            g.boxed(
                p.add(dir.mul(j as f32 * 0.083)),
                floor + 0.02,
                [0.036, 0.009, 0.235],
                yaw,
                COAL,
            );
        }
    }
    for k in 0..9 {
        let u = noise(920 + k);
        let v = noise(970 + k);
        let p = pt(-0.83 + k as f32 * 0.323, 0.54 + v * 0.4);
        let b = surface.at(p);
        if (b - height).abs() > 0.19 {
            continue;
        }
        let alpha = yaw + u * 0.27;
        if snow {
            let tint = if f.cared || k % 3 == 0 { SLUSH } else { ICE };
            g.boxed(
                p,
                b + 0.009 + u * 0.006,
                [0.38, 0.009, 0.126 + v * 0.21],
                alpha,
                tint,
            );
            // Irregular crust with a bevelled lip over the darker roadside ice.
            let ridge = p.add(dir.right().mul(0.229 + u * 0.126));
            let depth = (if f.cared { 0.023 } else { 0.054 }) + u * 0.085;
            let ring = |scale: f32| {
                std::array::from_fn::<_, 8, _>(|n| {
                    let a = n as f32 * std::f32::consts::FRAC_PI_4 + alpha;
                    let r = scale * (0.84 + 0.22 * noise(1360 + 8 * k + n as u32));
                    ridge
                        .add(dir.mul(a.cos() * 0.37 * r))
                        .add(dir.right().mul(a.sin() * (0.20 + v * 0.14) * r))
                })
            };
            let bottom = ring(1.);
            let top = ring(0.59);
            g.flat(&top, b + depth, FROST);
            for j in 0..8 {
                let n = (j + 1) % 8;
                let vertex = sim::soup::world;
                g.quad(
                    [
                        vertex(bottom[n], b + 0.006),
                        vertex(bottom[j], b + 0.006),
                        vertex(top[j], b + depth),
                        vertex(top[n], b + depth),
                    ],
                    [0., 1., 0.],
                    if (j + 3) % 5 == 0 { ICE } else { FROST },
                );
            }
            let salt = p.sub(dir.right().mul(0.07 + v * 0.08));
            g.flat(
                &[
                    salt,
                    salt.add(dir.mul(0.045)),
                    salt.add(dir.right().mul(0.041)),
                ],
                b + 0.027,
                if k % 3 == 0 { FROST } else { OAK },
            );
        } else if f.quarter == 1 {
            g.boxed(
                p,
                b + 0.009 + v * 0.005,
                [0.39, 0.009, 0.187 + u * 0.16],
                alpha,
                SLUSH,
            );
            if k % 2 == 1 {
                g.boxed(p, b + 0.024, [0.21, 0.005, 0.031], yaw, ICE)
            }
        } else if f.quarter == 3 {
            for z in [0., 0.113] {
                g.boxed(
                    p.add(dir.mul(z)),
                    b + 0.014 + z * 0.055,
                    [0.123, 0.008, 0.067],
                    yaw + v * 5.,
                    if k % 2 == 0 { RUST } else { OAK },
                )
            }
        } else {
            for n in 0..2 {
                g.boxed(
                    p.add(dir.mul(n as f32 * 0.051)),
                    b + 0.006,
                    [0.026, 0.053 + u * 0.104, 0.037],
                    yaw + v,
                    if k % 2 == 0 { PINE } else { OAK },
                )
            }
        }
    }
    if f.cared {
        // A kept doorstep, repaired boards and a planter, with a winter sack.
        let p = pt(-0.71, 0.18);
        let b = surface.at(p);
        g.boxed(p, b, [0.47, 0.34, 0.34], yaw, CYAN);
        g.boxed(p, b + 0.324, [0.514, 0.055, 0.371], yaw, OAK);
        if snow {
            g.boxed(p, b + 0.379, [0.39, 0.213, 0.27], yaw, PAPER);
        } else {
            for j in 0..4 {
                let p = p.add(dir.mul(-0.167 + j as f32 * 0.11));
                let h = 0.18 + noise(770 + j) * 0.24;
                g.boxed(p, b + 0.37, [0.077, h, 0.115], yaw, PINE);
                if f.quarter == 2 {
                    g.boxed(p, b + 0.37 + h, [0.089, 0.075, 0.089], yaw, RED)
                }
            }
        }
    } else if f.year > 0 {
        if f.year >= 2 {
            let pole = pt(-0.54, -0.10);
            let sign = pt(-0.10, -0.10);
            g.boxed(pole, height, [0.057, 1.58, 0.058], yaw, WOOD);
            g.boxed(sign, height + 1.33, [1.02, 0.309, 0.068], yaw, RUST);
            for k in 0..4 {
                g.boxed(
                    pt(-0.48 + 0.18 * k as f32, -0.10),
                    height + 1.394,
                    [0.108, 0.17, 0.074],
                    yaw,
                    PAPER,
                );
            }
            if f.year >= 3 {
                for k in 0..3 {
                    g.boxed(
                        pt(0.63 + 0.18 * k as f32, 0.32),
                        height + 0.04,
                        [0.152, 0.646, 0.045],
                        yaw - 0.05 * k as f32,
                        WOOD,
                    );
                }
            }
        }
        // An unwatched site gradually fades, slats split, paper blows loose.
        for k in 0..f.year {
            let x = 0.13 + 0.245 * k as f32;
            let p = pt(x, 0.331);
            g.boxed(
                p,
                height + 0.19,
                [0.128, 0.223, 0.052],
                yaw + 0.25 * noise(24 + k),
                WOOD,
            );
            let t = pt(x, 0.64 + noise(35 + k) * 0.32);
            g.boxed(
                t,
                surface.at(t) + 0.035,
                [0.215, 0.014, 0.118],
                yaw + 0.6 * k as f32,
                if f.searched { SLUSH } else { PAPER },
            );
        }
    }
}
