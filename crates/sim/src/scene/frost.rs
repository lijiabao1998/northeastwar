//! Winter surfaces, built once per season. Dimensions are metres. All randomness
//! is keyed to the site; no draws from the survival or network simulation.
use super::{hash01, nearest_on_segment, world, Palette, Rgb, Soup, P2};
use crate::{city::Road, geom::point_in_ring, soup::linear};
use std::f32::consts::TAU;

fn vertex(g: &mut Soup, p: P2, h: f32, color: Rgb) {
    g.pos.push(world(p, h));
    g.col.push(linear(color));
    g.uv.push([p.x * 0.1, p.y * 0.1]);
    g.nor.push([0., 1., 0.]);
}

// Cross-sections from left to right, joined without duplicating edge vertices.
fn band<const N: usize>(
    g: &mut Soup,
    p: P2,
    right: P2,
    first: bool,
    profile: [(f32, f32, Rgb); N],
) {
    let base = g.pos.len() as u32;
    for (x, y, c) in profile {
        vertex(g, p.add(right.mul(x)), y, c);
    }
    if !first {
        for j in 0..N as u32 - 1 {
            let b = base + j;
            let a = b - N as u32;
            g.idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
}

pub(super) fn street(g: &mut Soup, road: &Road, id: i64, lift: f32, pal: &Palette) {
    let snow = pal.get("snow");
    let dirty = pal.get("snow_dirty");
    let tar = pal.get("asphalt");
    let roadbed = tar.mix(pal.get("asphalt_snow_film"), 0.65);
    let walk = road.pedestrian();
    let half = if walk { road.width.max(3.) } else { road.width } * 0.5;
    let base = if walk {
        pal.get("granite_paving").mix(snow, 0.35)
    } else {
        roadbed
    };
    let y = lift + if walk { 0.033 } else { 0.044 };
    g.ribbon(&road.line, half * 2., y - 0.003, base);
    // Leave a gap at intersections. The paired ruts weave together, retaining
    // the track width as they stray across the lane.
    let mut dist = 0.;
    for (seg, pair) in road.line.windows(2).enumerate() {
        let len = pair[0].dist(pair[1]);
        if len < 0.2 {
            continue;
        }
        let dir = pair[1].sub(pair[0]).norm();
        let right = dir.right();
        let steps = (len / 1.75).ceil() as u32;
        let key = id * 4096 + seg as i64;
        for sign in [-1., 1.] {
            let offset = hash01(key, 73) * TAU + sign;
            for wheel in [-1., 1.] {
                if walk || (half < 3.1 && sign < 0.) {
                    continue;
                }
                for k in 0..=steps {
                    let t = k as f32 / steps as f32;
                    let s = dist + len * t;
                    let grit = hash01(key, 177 + k);
                    let drift = 0.23 * (s * 0.18 + offset).sin() + 0.09 * (s * 0.53 + offset).sin();
                    let x = if half < 3.1 { 0. } else { half * 0.49 * sign };
                    let p = pair[0]
                        .lerp(pair[1], t)
                        .add(right.mul(x + wheel * 0.79 + drift));
                    let wear =
                        (0.59 + 0.29 * (s * 0.26 + offset).cos() + 0.21 * grit).clamp(0., 1.);
                    let w = 0.17 + 0.07 * grit;
                    let rim = base.mix(dirty, 0.34 * grit);
                    band(
                        g,
                        p,
                        right,
                        k == 0,
                        [
                            (-w * 2.1, y, base),
                            (-w, y, rim),
                            (-w * 0.54, y, base.mix(tar, wear * 0.85)),
                            (w * 0.45, y, base.mix(tar, wear)),
                            (w * 1.8, y, base),
                        ],
                    );
                }
            }
            if len < 5. {
                continue;
            }
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                let d = len * t;
                let q = hash01(key, 901 + k + if sign > 0. { 0 } else { 400 });
                let fade = ((d.min(len - d) - 2.2) / 4.).clamp(0., 1.);
                let wave = ((dist + d) * 0.45 + offset).sin();
                let depth = fade * (0.42 + 0.39 * q + 0.18 * wave);
                let edge = pair[0]
                    .lerp(pair[1], t)
                    .add(right.mul((half - 0.04) * sign));
                let high = y + depth * 0.23;
                let mut profile = [
                    (-(0.42 + 0.73 * q + 0.29 * wave) * fade, y, base),
                    (-0.39 * depth, y + 0.005, dirty.mix(base, 0.38)),
                    (0.04 * depth, high, dirty.mix(snow, 0.75)),
                    (0.52 * depth, high - 0.04 * depth, snow),
                    ((0.82 + q) * depth, y - 0.022, dirty.mix(base, 0.35)),
                ];
                if sign < 0. {
                    profile.reverse();
                    for v in &mut profile {
                        v.0 *= sign;
                    }
                }
                // Give the two sides of the drift different normals in the sun.
                let n = g.pos.len();
                band(g, edge, right, k == 0, profile);
                for (i, tilt) in [0., -0.32, -0.07, 0.23, 0.].into_iter().enumerate() {
                    let slope = tilt * depth;
                    g.nor[n + i] = [
                        right.x * slope,
                        (1. - slope * slope).sqrt(),
                        -right.y * slope,
                    ];
                }
            }
        }
        dist += len;
    }
}

// A buried base and a shaded lip. Alternating radii keep the outline ragged.
fn drift(s: &mut Soup, at: P2, base: f32, h: f32, r: f32, id: i64, snow: Rgb, shade: Rgb) {
    let n = s.pos.len() as u32;
    vertex(s, at, base + h, snow);
    for i in 0..10 {
        let a = i as f32 * TAU / 10.;
        let v = P2::new(a.cos(), a.sin() * 0.73).mul(r * (0.73 + 0.56 * hash01(id, i + 141)));
        vertex(
            s,
            at.add(v.mul(0.55)),
            base + h * (0.5 + 0.35 * hash01(id, i + 412)),
            snow.mix(shade, 0.16),
        );
        vertex(s, at.add(v), base, shade);
        let a = n + 1 + 2 * i;
        let b = n + 1 + 2 * ((i + 1) % 10);
        s.idx
            .extend_from_slice(&[n, a, b, a, a + 1, b, a + 1, b + 1, b]);
    }
}

// Four-sided taper with a snowy upper ridge. A branch always shares its
// endpoints with the rest of its tree, even when seen almost from above.
fn shoot(s: &mut Soup, a: P2, b: P2, h: f32, top: f32, width: f32, bark: Rgb, rime: Rgb) {
    let d = b.sub(a).norm();
    let side = d.right();
    let along = b.dist(a);
    let length = along.hypot(top - h);
    let face = |at: P2, y: f32, r: f32| {
        let up = d.mul(r * (h - top) / length);
        let lift = r * along / length;
        [
            world(at.add(side.mul(r)), y),
            world(at.add(up), y + lift),
            world(at.sub(side.mul(r)), y),
            world(at.sub(up), y - lift),
        ]
    };
    let start = face(a, h, width);
    let end = face(b, top, width * 0.46);
    for i in 0..4 {
        let j = (i + 1) % 4;
        let hi = if i < 2 { 1. } else { -1. };
        let n = side
            .mul(if i == 0 || i == 3 { 0.707 } else { -0.707 })
            .add(d.mul(0.707 * hi * (h - top) / length));
        s.quad(
            [start[i], end[i], end[j], start[j]],
            [n.x, 0.707 * hi * along / length, -n.y],
            if hi > 0. { rime } else { bark },
        );
    }
}

pub(super) fn tree(s: &mut Soup, at: P2, scale: f32, id: i64, pal: &Palette) {
    let snow = pal.get("snow");
    let dark = pal.get("tree_bark");
    let shade = pal.get("snow_dirty").mix(dark, 0.25);
    let h = 2.6 * scale;
    drift(s, at, -0.04, 0.35, 1.34 * scale, id, snow, shade);
    let start = hash01(id, 61) * TAU;
    for i in 0..5 {
        let angle = start + i as f32 * 2.4;
        let d = P2::new(angle.cos(), angle.sin());
        let tip = at.add(d.mul((0.58 + hash01(id, 370 + i)) * scale));
        let end = h + (0.64 + 1.12 * hash01(id, 23 + i)) * scale;
        let rime = dark.mix(snow, 0.4 + 0.45 * hash01(id, 42 + i));
        shoot(s, at, tip, h - 0.46, end, 0.156 * scale, dark, rime);
        for j in 0..3 {
            let v = tip
                .add(d.mul(0.26 + 0.56 * hash01(id, 512 + i * 3 + j)))
                .add(d.right().mul(0.74 * (j as f32 - 1.)));
            let y = end + 0.56 + 1.29 * hash01(id, 420 + i * 3 + j);
            shoot(s, tip, v, end, y, 0.061 * scale, dark, rime);
            let twig = v
                .add(d.right().mul(if j == 0 { -0.34 } else { 0.4 }))
                .add(d.mul(0.19));
            shoot(
                s,
                tip.lerp(v, 0.61),
                twig,
                end + (y - end) * 0.61,
                y + 0.44,
                0.031,
                dark,
                rime,
            );
        }
    }
    // Dormant seed heads by the tree grate, in leaning clumps.
    for k in 0..9 {
        let angle = start + hash01(id, 850 + k) * 1.36;
        let v = P2::new(angle.cos(), angle.sin());
        let root = at.add(v.mul(0.52 + 0.31 * hash01(id, 444 + k)));
        let straw = pal.get("tree_stake").mix(pal.get("tactile_yellow"), 0.34);
        shoot(
            s,
            root,
            root.add(v.mul(0.16)),
            0.08,
            0.32 + 0.32 * hash01(id, 900 + k),
            0.027,
            straw,
            straw,
        );
    }
}

pub(super) fn roof(s: &mut Soup, ring: &[P2], top: f32, id: i64, pal: &Palette) {
    let snow = pal.get("snow");
    if snow.is_none() || ring.len() < 3 {
        return;
    }
    let metal = pal.get("asphalt");
    let dirty = pal.get("snow_dirty");
    let margin = |p: P2| {
        (0..ring.len())
            .all(|j| p.dist(nearest_on_segment(p, ring[j], ring[(j + 1) % ring.len()])) > 2.65)
    };
    let mut vents: Vec<P2> = Vec::new();
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let edge = b.sub(a);
        if edge.len() < 10. {
            continue;
        }
        let dir = edge.norm();
        let out = dir.right();
        let key = id.wrapping_add(i as i64);
        // Thinner snow under the parapet. Vary the band with the lee side.
        let width = 0.46 + 0.56 * hash01(key, 172);
        let inner = out.mul(-width);
        let aa = a.add(dir.mul(width));
        let bb = b.sub(dir.mul(width));
        if [aa, bb].iter().all(|p| point_in_ring(p.add(inner), ring)) {
            for (j, p) in [aa, bb].into_iter().enumerate() {
                band(
                    s,
                    p,
                    out,
                    j == 0,
                    [
                        (-width, top + 0.014, snow),
                        (-0.12, top + 0.014, dirty.mix(metal, 0.28)),
                        (0., top + 0.014, metal),
                    ],
                );
            }
        }
        // Low capped exhausts sit below the parapet. Reject concave cutouts.
        for k in 0..(edge.len() / 14.).ceil().min(5.) as u32 {
            let site = a
                .lerp(b, (k as f32 + 0.5) / (edge.len() / 14.).ceil())
                .sub(out.mul(3.6 + 1.8 * hash01(key, k + 52)));
            if !point_in_ring(site, ring) || !margin(site) {
                continue;
            }
            let yaw = dir.y.atan2(dir.x);
            let t = hash01(key, 231 + k);
            if t <= 0.29 || vents.iter().any(|p| p.dist(site) < 5.4) {
                continue;
            }
            vents.push(site);
            drift(
                s,
                site,
                top + 0.012,
                0.018,
                1.45 + t * 0.48,
                key.wrapping_add(k as i64),
                dirty.mix(metal, 0.38),
                snow,
            );
            {
                s.boxed(
                    site,
                    top,
                    [1.18, 0.42, 0.76],
                    yaw,
                    pal.get("parapet").mix(metal, 0.36),
                );
                s.boxed(site, top + 0.42, [1.31, 0.12, 0.85], yaw, metal);
                s.boxed(site, top + 0.54, [1.25, 0.09, 0.8], yaw, snow);
            }
        }
    }
}
