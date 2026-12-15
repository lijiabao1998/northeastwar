//! Furnish the cutaway mesh. No extra obstacles or random draws. Shelves
//! use the same records as the quick action and the neighbourhood sheet.
use crate::{
    geom::P2,
    interior::{Interior, InteriorKind as Kind, LocalBox},
    look::Rgb,
    soup::Soup,
};
const fn c(r: f32, g: f32, b: f32) -> Rgb {
    Rgb { r, g, b }
}
const TEAL: Rgb = c(0.14, 0.38, 0.38);
const IRON: Rgb = c(0.19, 0.18, 0.20);
const CREAM: Rgb = c(0.93, 0.85, 0.69);
const BIRCH: Rgb = c(0.65, 0.44, 0.26);
const VERMILION: Rgb = c(0.77, 0.16, 0.10);
const AMBER: Rgb = c(0.92, 0.56, 0.19);
const GREEN: Rgb = c(0.22, 0.43, 0.26);
const PALE: Rgb = c(0.74, 0.83, 0.83);
const DARK: Rgb = c(0.32, 0.19, 0.13);

struct Piece<'a> {
    s: &'a mut Soup,
    r: &'a Interior,
    p: P2,
    y: f32,
    yaw: f32,
}
impl Piece<'_> {
    fn at(&self, u: f32, v: f32) -> P2 {
        self.p.add(self.r.u.mul(u)).add(self.r.v.mul(v))
    }
    fn b(&mut self, u: f32, v: f32, h: f32, size: [f32; 3], col: Rgb) {
        self.s.boxed(self.at(u, v), self.y + h, size, self.yaw, col)
    }
}

pub fn dress(s: &mut Soup, r: &Interior, i: usize, b: &LocalBox, y: f32, yaw: f32) {
    let (w, d, h) = (b.hw, b.hd, b.h);
    let sign = if b.cx < 0. { 1. } else { -1. };
    let mut q = Piece {
        s,
        r,
        p: r.to_world(b.cx, b.cy),
        y,
        yaw,
    };
    q.b(0., 0., h, [w * 2. + 0.045, 0.045, d * 2. + 0.05], BIRCH);
    let ledge = sign * (w + 0.021);
    let domestic = matches!(
        r.kind,
        Kind::PlayerHome | Kind::NeighbourHome | Kind::Residential | Kind::Hotel
    );
    if domestic && i == 0 {
        quilt(&mut q, w, d, h + 0.045)
    } else if matches!(
        r.kind,
        Kind::Food | Kind::Drink | Kind::Shop | Kind::Pharmacy
    ) && i == 1
    {
        // Painted enamel, two insulated doors and a rubber seal.
        q.b(
            0.,
            0.,
            0.03,
            [w * 2. + 0.026, h - 0.02, d * 2. + 0.03],
            PALE,
        );
        for (z, span) in [(0.035, 0.60), (0.66, 0.31)] {
            q.b(ledge, 0., z * h, [0.044, span * h, d * 1.92], TEAL);
            q.b(
                ledge * 1.03,
                0.,
                z * h + 0.03,
                [0.05, span * h - 0.06, d * 1.78],
                c(0.35, 0.59, 0.63),
            );
            q.b(
                ledge + sign * 0.041,
                -d * 0.74,
                (z + 0.06) * h,
                [0.056, span * h * 0.59, 0.055],
                CREAM,
            );
        }
        q.b(
            ledge + sign * 0.044,
            d * 0.52,
            h * 0.84,
            [0.02, 0.11, 0.15],
            VERMILION,
        );
    } else if i == 0 && !domestic {
        let full = r.loots.first().is_some_and(|l| !l.searched);
        counter(&mut q, w, d, h, sign, full);
        q.b(ledge, 0., 0.08, [0.045, h - 0.12, 2. * d], DARK);
        for row in 0..3 {
            let z = 0.12 + row as f32 * (h - 0.06) / 3.;
            q.b(ledge + sign * 0.035, 0., z, [0.17, 0.045, 2. * d], BIRCH);
            q.b(ledge + sign * 0.12, d * 0.54, z, [0.02, 0.052, 0.15], CREAM);
            if full {
                let n = (d * 10.).clamp(2., 9.) as usize;
                for j in 0..n {
                    let a = (j as f32 + 0.5) * d * 2. / n as f32 - d;
                    let col = match r.kind {
                        Kind::Pharmacy => [CREAM, PALE, GREEN],
                        Kind::Clothes => [TEAL, VERMILION, AMBER],
                        _ => [AMBER, GREEN, VERMILION],
                    }[(j + row) % 3];
                    let hh = if j % 3 == 0 { 0.16 } else { 0.21 };
                    q.b(ledge + 0.054 * sign, a, z + 0.045, [0.115, hh, 0.123], col);
                    q.b(
                        ledge + 0.054 * sign,
                        a,
                        z + 0.13,
                        [0.12, 0.045, 0.124],
                        CREAM,
                    );
                }
            }
        }
        if r.kind == Kind::Pharmacy {
            q.b(0., 0., h + 0.045, [0.30, 0.015, 0.09], GREEN);
            q.b(0., 0., h + 0.047, [0.09, 0.016, 0.30], GREEN);
        }
    } else {
        for off in [-0.5, 0.5] {
            q.b(
                ledge,
                d * off,
                0.06,
                [0.05, h - 0.09, d * 0.94],
                if domestic { DARK } else { BIRCH },
            );
            q.b(
                ledge + 0.04 * sign,
                d * off * 0.33,
                h * 0.61,
                [0.057, 0.12, 0.052],
                AMBER,
            );
        }
        // Red vacuum flask and an enamel tea cup.
        if w > 0.18 && d > 0.17 {
            let a = q.at(-w * 0.32, d * 0.32);
            q.s.cone(a, y + h + 0.045, 0.10, 0.31, 8, VERMILION);
            q.s.cone(a, y + h + 0.355, 0.062, 0.062, 8, CREAM);
            q.b(-w * 0.32, d * 0.32, h + 0.155, [0.215, 0.04, 0.19], AMBER);
            q.b(w * 0.35, -d * 0.42, h + 0.045, [0.11, 0.12, 0.11], PALE);
            q.b(w * 0.35, -d * 0.42, h + 0.165, [0.095, 0.006, 0.095], IRON);
        }
    }
}
fn quilt(q: &mut Piece, w: f32, d: f32, b: f32) {
    q.b(0., d * 0.68, b, [w * 1.71, 0.11, d * 0.48], CREAM);
    q.b(0., -d * 0.28, b, [w * 1.94, 0.08, d * 1.39], VERMILION);
    q.b(0., d * 0.33, b + 0.08, [w * 1.97, 0.027, d * 0.18], CREAM);
    for i in -2..=2 {
        q.b(
            i as f32 * w * 0.36,
            -d * 0.31,
            b + 0.081,
            [0.023, 0.008, d * 1.19],
            AMBER,
        )
    }
}
pub fn bedroom(s: &mut Soup, r: &Interior, x: f32, y: f32, yaw: f32) {
    let mut q = Piece {
        s,
        r,
        p: r.to_world(x, r.depth * 0.36),
        y,
        yaw,
    };
    quilt(&mut q, 0.475, 0.875, 0.52);
    q.b(0., 0.845, 0.31, [1., 0.51, 0.064], DARK);
    // Faded runner with woven borders next to the bed.
    let side = -x.signum();
    q.y += 0.044;
    for (w, h, col) in [
        (1.03, 0.005, TEAL),
        (0.90, 0.008, CREAM),
        (0.83, 0.011, c(0.47, 0.20, 0.17)),
    ] {
        q.b(side * 1.07, 0., h, [w, 0.006, w * 1.74], col)
    }
    for k in -2..=2 {
        q.b(
            side * 1.07,
            k as f32 * 0.30,
            0.018,
            [0.27, 0.005, 0.09],
            AMBER,
        )
    }
}
pub fn finish(s: &mut Soup, r: &Interior, y: f32, yaw: f32) {
    if let Some(p) = r.locker_at {
        let mut q = Piece { s, r, p, y, yaw };
        for i in [-1., 1.] {
            q.b(i * 0.235, -0.31, 0.09, [0.44, 1.36, 0.049], TEAL);
            q.b(i * 0.08, -0.35, 0.61, [0.037, 0.21, 0.05], AMBER);
            for j in 0..3 {
                q.b(
                    i * 0.245,
                    -0.341,
                    1.16 + j as f32 * 0.07,
                    [0.28, 0.026, 0.02],
                    IRON,
                )
            }
        }
        q.b(0., 0., 1.55, [1.01, 0.052, 0.64], DARK);
        q.b(-0.23, 0., 1.602, [0.36, 0.16, 0.28], BIRCH);
        q.b(-0.23, 0., 1.602, [0.062, 0.164, 0.29], CREAM);
    }
    if let Some(p) = r.stove_at {
        let mut q = Piece { s, r, p, y, yaw };
        q.b(0., 0., 0.806, [0.76, 0.047, 0.76], IRON);
        q.b(-0.218, -0.122, 0.854, [0.21, 0.18, 0.21], TEAL);
        q.b(-0.218, -0.122, 1.034, [0.23, 0.035, 0.23], CREAM);
        q.b(-0.218, -0.122, 1.069, [0.066, 0.047, 0.066], IRON);
        for i in -2..=2 {
            q.b(i as f32 * 0.081, 0., 0.16, [0.022, 0.305, 0.748], IRON)
        }
    }
    let y = y + 0.044;
    let p = r.to_world(0., 0.57);
    let mut q = Piece { s, r, p, y, yaw };
    q.b(0., 0., 0.006, [1.03, 0.008, 0.54], DARK);
    for j in -2..=2 {
        q.b(0., j as f32 * 0.088, 0.015, [0.96, 0.008, 0.026], BIRCH)
    }
}

// Keep the stock legible from either side of the shop counter. The tins
// disappear when the actual front stock was searched, leaving its tray.
fn counter(q: &mut Piece, w: f32, d: f32, h: f32, side: f32, full: bool) {
    let deck = h + 0.049;
    let width = 2. * w - 0.082;
    q.b(0., 0., deck, [width, 0.022, d * 1.84], DARK);
    for face in [-1., 1.] {
        q.b(w * face, 0., deck, [0.033, 0.081, 1.94 * d], OAK_TRIM);
        for rail in [0.06, h * 0.48, h - 0.063] {
            q.b(
                face * (w + 0.016),
                0.,
                rail,
                [0.044, 0.061, 2. * d],
                OAK_TRIM,
            )
        }
        for j in [-0.97, 0., 0.97] {
            q.b(
                -side * (w + 0.015),
                d * j,
                0.064,
                [0.036, h - 0.048, 0.036],
                DARK,
            );
        }
    }
    if full {
        let n = (d * 8.).clamp(2., 7.) as usize;
        for row in 0..n {
            let z = (row as f32 + 0.5) * 1.75 * d / n as f32 - d * 0.875;
            let col = [VERMILION, AMBER, TEAL, GREEN][row % 4];
            if row % 3 == 0 {
                let p = q.at(0., z);
                q.s.cone(p, q.y + deck + 0.022, 0.093, 0.225, 8, col);
                q.s.cone(p, q.y + deck + 0.247, 0.085, 0.016, 8, CREAM);
                q.s.cone(p, q.y + deck + 0.105, 0.094, 0.053, 8, CREAM);
            } else {
                for k in [-0.42, 0.42] {
                    let hh = if k < 0. { 0.22 } else { 0.17 };
                    q.b(w * k, z, deck + 0.022, [w * 0.68, hh, 0.154], col);
                    q.b(w * k, z, deck + 0.097, [w * 0.695, 0.047, 0.156], CREAM);
                }
            }
        }
    }
}
const OAK_TRIM: Rgb = c(0.50, 0.315, 0.19);

// Woodgrain strips, tile joints, baseboards and a striped stair nosing.
// Clip to each surviving slab, including in damaged multi-storey homes.
pub fn floor(s: &mut Soup, r: &Interior, storey: usize, y: f32, yaw: f32) {
    let Some(f) = r.floors.get(storey) else {
        return;
    };
    let wood = storey > 0
        || matches!(
            r.kind,
            Kind::PlayerHome | Kind::Hotel | Kind::NeighbourHome | Kind::Residential
        );
    let w = r.half_w * 2. / 3.;
    let d = r.depth * 0.5;
    let seams = if wood { 11 } else { 6 };
    let tint = if wood {
        c(0.45, 0.316, 0.223)
    } else {
        c(0.49, 0.50, 0.49)
    };
    for row in 0..2 {
        for col in 0..3 {
            if !f.slabs[row][col].intact {
                continue;
            }
            let a = (col as f32 - 1.) * w;
            let z = (row as f32 + 0.5) * d;
            let mut q = Piece {
                s,
                r,
                p: r.to_world(a, z),
                y: y + 0.041,
                yaw,
            };
            for j in 1..seams {
                let dx = w * (j as f32 / seams as f32 - 0.5);
                q.b(dx, 0., 0., [0.013, 0.002, d - 0.04], tint);
                if wood {
                    q.b(
                        dx + w * 0.5 / seams as f32,
                        ((j * 31) % 7) as f32 * d * 0.113 - d * 0.38,
                        0.0007,
                        [w / seams as f32, 0.002, 0.013],
                        tint,
                    )
                }
            }
            if !wood {
                for j in 1..10 {
                    q.b(
                        0.,
                        d * (j as f32 * 0.10 - 0.5),
                        0.001,
                        [w - 0.04, 0.002, 0.014],
                        tint,
                    )
                }
            }
        }
    }
    if r.half_w > 2.55 && r.depth > 4.7 {
        // Small public notice and a tear-off calendar inside the back wall.
        let p = r.to_world(
            if r.stairwell_u < 0. {
                r.half_w * 0.5
            } else {
                -r.half_w * 0.5
            },
            r.depth - 0.155,
        );
        if !r.is_slab_intact(storey as u8, p) {
            return;
        }
        let mut q = Piece { s, r, p, y, yaw };
        q.b(0., 0., 0.67, [0.71, 0.74, 0.038], DARK);
        q.b(0., -0.026, 0.72, [0.62, 0.65, 0.022], CREAM);
        q.b(0., -0.044, 1.2, [0.61, 0.17, 0.022], VERMILION);
        for j in 0..3 {
            for x in -2..=2 {
                q.b(
                    x as f32 * 0.106,
                    -0.048,
                    0.81 + j as f32 * 0.139,
                    [0.048, 0.063, 0.015],
                    if x == 2 { VERMILION } else { IRON },
                );
            }
        }
        for k in 0..7 {
            q.b(
                -0.46 + k as f32 * 0.147,
                -0.034,
                0.1,
                [0.091, 0.46, 0.109],
                PALE,
            );
        }
        for h in [0.17, 0.46] {
            q.b(0., -0.05, h, [1.124, 0.04, 0.068], IRON);
        }
    }
}
