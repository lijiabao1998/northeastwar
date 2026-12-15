//! Each household gets a stable window treatment. Attachments belong to the
//! building, so the existing occlusion, season and demolition rules apply.
use super::*;

impl Edge<'_> {
    fn slab(&mut self, left: f32, right: f32, bottom: f32, top: f32, depth: f32, colour: Rgb) {
        box_on(
            self.soup, self.a, self.dir, self.out, left, right, bottom, top, 0., depth, colour,
        );
    }
    pub(super) fn service(&mut self, pal: &Palette, top: f32, seed: i64) {
        if self.len < 6. || top < 3. {
            return;
        }
        let iron = pal.get("rail_iron");
        let rust = iron.mix(pal.get("brick_red"), 0.48);
        let old = pal
            .get("granite_dark")
            .mix(pal.get("asphalt"), hash01(seed, 33));
        // Two colours of salt-stained render. Stop before the first door.
        let end = (self.len * 0.15).min(1.12);
        self.piece(0.01, end, 0.02, 0.82, 0.113, old);
        self.piece(0.01, end, 0.65, 0.75, 0.121, rust);
        if hash01(seed, 73) < 0.72 {
            let x = 0.32;
            self.slab(x - 0.093, x + 0.093, 0.14, top - 0.13, 0.245, rust);
            self.piece(
                x - 0.056,
                x - 0.012,
                0.2,
                top - 0.18,
                0.252,
                pal.get("tile_tan"),
            );
            for y in [0.49, 2.4, top - 0.46] {
                self.piece(x - 0.14, x + 0.14, y, y + 0.125, 0.263, iron);
            }
            self.slab(x - 0.14, x + 0.55, 0.19, 0.39, 0.28, rust);
            self.slab(x - 0.14, x + 0.55, 0.39, 0.45, 0.28, pal.get("snow"));
        }
        // Faded blue enamel unit number plate and layers of paper notices.
        let x = self.len - 0.51;
        let blue = pal.get("awning_teal").mix(iron, 0.32);
        self.piece(x - 0.29, x + 0.29, 1.78, 2.14, 0.15, blue);
        self.piece(x - 0.19, x + 0.19, 1.91, 1.97, 0.162, pal.get("tile_white"));
        for j in 0..3 {
            let left = x - 0.31 + 0.19 * j as f32;
            let y = 1.29 - 0.43 * hash01(seed, 91 + j);
            self.piece(
                left,
                left + 0.23,
                y,
                y + 0.33,
                0.148 + 0.008 * j as f32,
                if j == 1 {
                    pal.get("medallion_red")
                } else {
                    pal.get("tile_cream")
                },
            );
        }
    }

    pub(super) fn stall(&mut self, pal: &Palette, cx: f32, half: f32, seed: i64, door: bool) {
        let red = pal.get("medallion_red");
        let cream = pal.get("central_cream");
        let shade = pal.get("granite_dark");
        let ice = pal.get("snow");
        let l = cx - half + 0.16;
        let r = cx + half - 0.16;
        let sign = if hash01(seed, 501) < 0.49 {
            red
        } else {
            pal.get("awning_teal")
        };
        if !door {
            // Shelves remain visible even where glass switches to warm light.
            self.piece(l, r, 0.43, 0.97, 0.094, shade);
            self.piece(l, r, 1.35, 1.41, 0.097, cream);
            self.piece(l, r, 0.9, 0.97, 0.102, sign);
            let step = (r - l) / 5.;
            for j in 0..5 {
                let x = l + j as f32 * step;
                let col = [cream, sign, pal.get("tile_tan"), red, shade][j];
                let h = 0.13 + 0.23 * hash01(seed, 191 + j as u32);
                self.piece(x + 0.04, x + step - 0.04, 0.97, 0.97 + h, 0.101, col);
            }
            self.piece(cx - 0.048, cx + 0.048, 0.43, 2.62, 0.11, shade);
            self.piece(l, r, 2.13, 2.22, 0.103, shade);
            self.piece(l, l + 0.52, 1.57, 2.04, 0.114, cream);
            self.piece(l + 0.06, l + 0.44, 1.87, 1.96, 0.123, red);
        } else {
            self.piece(l, l + 0.28, 0.47, 1.26, 0.105, sign);
            self.piece(r - 0.27, r, 1.36, 1.87, 0.105, cream);
            self.piece(
                cx - 0.32,
                cx - 0.255,
                0.86,
                1.27,
                0.129,
                pal.get("tile_tan"),
            );
        }
        // Half lowered blinds and a corrugated valance with a loaded edge.
        if !door && hash01(seed, 297) > 0.29 {
            let y = 2.02 + 0.45 * hash01(seed, 823);
            self.piece(l, r, y, 2.61, 0.12, sign);
            self.piece(l, r, y, y + 0.056, 0.13, cream);
        }
        if hash01(seed, 983) < 0.36 {
            let tip = 0.66;
            let v = [
                self.at(l, 2.65, tip),
                self.at(r, 2.65, tip),
                self.at(r, 2.94, 0.11),
                self.at(l, 2.94, 0.11),
            ];
            let n = world_dir(self.out.mul(0.466));
            self.soup.quad(v, [n[0], 0.885, n[2]], sign.mix(ice, 0.62));
            self.piece(l, r, 2.49, 2.66, tip, sign);
            self.piece(l, r, 2.51, 2.56, tip + 0.01, cream);
            if !ice.is_none() {
                for j in 0..4 {
                    let x = l + 0.06 + hash01(seed, 88 + j) * (r - l - 0.12);
                    self.soup.tri(
                        [
                            self.at(x, 2.22 + 0.24 * hash01(seed, 56 + j), tip),
                            self.at(x + 0.054, 2.5, tip),
                            self.at(x - 0.054, 2.5, tip),
                        ],
                        world_dir(self.out),
                        ice,
                    );
                }
            }
        }
    }

    pub(super) fn home(
        &mut self,
        pal: &Palette,
        cx: f32,
        half: f32,
        sill: f32,
        head: f32,
        seed: i64,
    ) {
        let cream = pal.get("tile_cream");
        let blue = pal.get("awning_teal");
        let dark = pal.get("rail_iron");
        let cloth = [
            pal.get("curtain_maroon"),
            cream,
            pal.get("curtain_green"),
            blue,
        ][seed.rem_euclid(4) as usize];
        let l = cx - half;
        let r = cx + half;
        let y = sill + 0.36;
        if hash01(seed, 83) < 0.61 {
            let dx = half * (0.12 + hash01(seed, 9) * 0.65);
            self.piece(l, l + dx, sill, head, 0.167, cloth.mix(cream, 0.34));
            self.piece(r - dx * 0.72, r, sill, head, 0.167, cloth);
            return;
        }
        // Shallow enclosed balcony, snow on its cap, an airing quilt.
        let base = sill - 0.74;
        self.slab(l - 0.12, r + 0.12, base, base + 0.17, 0.63, dark);
        self.piece(l - 0.05, r + 0.05, base + 0.15, sill, 0.56, cream);
        for x in [l, cx, r] {
            self.piece(x - 0.05, x + 0.05, base + 0.15, y, 0.589, dark);
        }
        self.piece(l - 0.08, r + 0.08, y - 0.08, y, 0.61, dark);
        self.piece(l - 0.08, r + 0.08, y, y + 0.064, 0.61, pal.get("snow"));
        if hash01(seed, 153) > 0.37 {
            self.piece(l + 0.15, cx + 0.31, y - 0.78, y + 0.04, 0.642, cloth);
            self.piece(l + 0.15, cx + 0.31, y - 0.66, y - 0.54, 0.65, cream);
        }
    }
}
