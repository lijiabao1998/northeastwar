//! Seamless world-space snow crust and weathered plaster. One linear texture
//! shared by every block, no per-building materials or runtime noise shader.
use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use sim::{geom::hash01, soup::Soup};

const RES: usize = 512;
fn noise(u: f32, v: f32, n: i32, m: i32) -> f32 {
    let (x, y) = (u * n as f32, v * m as f32);
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let grid = |a: i32, b: i32| {
        hash01(
            (a.rem_euclid(n) + b.rem_euclid(m) * n) as i64,
            364 + n as u32,
        )
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t * t * (3. - 2. * t);
    let row = |k| mix(grid(i, k), grid(i + 1, k), x - i as f32);
    mix(row(j), row(j + 1), y - j as f32)
}

pub fn crust(strength: f32) -> Image {
    let mut pixels = Vec::with_capacity(RES * RES * 6);
    for j in 0..RES {
        for i in 0..RES {
            let (u, v) = (i as f32 / RES as f32, j as f32 / RES as f32);
            let bend = (noise(u, v, 7, 8) - 0.5) * 0.061;
            let drift = noise(u, v + bend, 6, 15);
            let ridge = noise(u + bend, v, 27, 70);
            let grit = noise(u, v, 135, 171);
            let fleck = hash01((i + j * RES) as i64, 123);
            let worn = (1.28 - drift * 1.1 - ridge * 0.75 - grit * 0.42).clamp(0., 1.);
            let l = 0.90 + 0.088 * (grit - 0.5) + 0.18 * (fleck - 0.5) + 0.18 * (ridge - 0.5)
                - 0.39 * worn;
            let channel = |c: f32| {
                ((0.84 + (c - 0.84) * strength) * 255.)
                    .round()
                    .clamp(0., 255.) as u8
            };
            pixels.extend_from_slice(&[
                channel(l - worn * 0.04),
                channel(l),
                channel(l + worn * 0.041),
                255,
            ]);
        }
    }
    // Box-filter in linear space; the wide view must not sparkle as the camera moves.
    let mut size = RES;
    while size > 1 {
        let first = pixels.len() - size * size * 4;
        for y in (0..size).step_by(2) {
            for x in (0..size).step_by(2) {
                for c in 0..4 {
                    let k = first + (y * size + x) * 4 + c;
                    let a = |i| u16::from(pixels[i]);
                    pixels.push(
                        ((a(k) + a(k + 4) + a(k + 4 * size) + a(k + 4 * size + 4) + 2) / 4) as u8,
                    );
                }
            }
        }
        size /= 2;
    }
    let mut image = Image::new_uninit(
        Extent3d {
            width: RES as u32,
            height: RES as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = RES.ilog2() + 1;
    image.data = Some(pixels);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

// Keep the full vertex precision. Small batches can address all their
// vertices with 16 bits. Textured surfaces supply their projected UVs once.
fn town_indices(s: &Soup) -> bevy::mesh::Indices {
    use bevy::mesh::Indices;
    if s.pos.len() <= usize::from(u16::MAX) + 1 {
        Indices::U16(s.idx.iter().map(|&i| i as u16).collect())
    } else {
        Indices::U32(s.idx.clone())
    }
}

fn town_mesh(s: &Soup, colours: Vec<[f32; 4]>) -> Mesh {
    Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, s.pos.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, s.nor.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(town_indices(s))
}

pub fn plain(s: &Soup) -> Mesh {
    town_mesh(s, s.col.clone())
}

pub fn surface(s: &Soup) -> Mesh {
    // Anchor the projection to the world, including the two sides of every
    // seam between road pieces. Wall streaks run vertically.
    let uv: Vec<_> = s
        .pos
        .iter()
        .zip(&s.nor)
        .map(|(&[x, y, z], n)| {
            if n[1].abs() > 0.6 {
                [(x + 0.29 * z + y) / 21., (z - 0.29 * x - y) / 21.]
            } else {
                [(x * n[2] - z * n[0]) / 8., y / 36.]
            }
        })
        .collect();
    let colours: Vec<_> = s
        .col
        .iter()
        .zip(&s.pos)
        .zip(&s.nor)
        .map(|((&c, p), n)| {
            let k = if n[1].abs() > 0.6 {
                1.23
            } else {
                0.88 + 0.29 * (p[1] / 4.).clamp(0., 1.)
            };
            [c[0] * k, c[1] * k, c[2] * k, c[3]]
        })
        .collect();
    town_mesh(s, colours).with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
}

/// Split only the detailed winter pavement. Putting the river, snow field
/// and long avenues in the local buckets would make their bounds span town.
/// Each short triangle retains its exact positions, normals and colours;
/// shared vertices are copied only at tile boundaries.
pub fn tiles(s: &Soup) -> Vec<Soup> {
    use std::collections::BTreeMap;
    let mut buckets = BTreeMap::<(i32, i32), Soup>::new();
    let mut last = vec![None; s.pos.len()];
    let cell = |p: [f32; 3]| ((p[0] / 96.).floor() as i32, (p[2] / 96.).floor() as i32);
    for tri in s.idx.chunks_exact(3) {
        let a = s.pos[tri[0] as usize];
        let b = s.pos[tri[1] as usize];
        let c = s.pos[tri[2] as usize];
        let wide = [0, 2]
            .iter()
            .any(|&i| a[i].max(b[i]).max(c[i]) - a[i].min(b[i]).min(c[i]) > 24.);
        let key = if wide { (i32::MIN, i32::MIN) } else { cell(a) };
        let g = buckets.entry(key).or_default();
        for &index in tri {
            let i = index as usize;
            let id = match last[i] {
                Some((k, id)) if k == key => id,
                _ => {
                    let id = g.pos.len() as u32;
                    g.pos.push(s.pos[i]);
                    g.nor.push(s.nor[i]);
                    g.col.push(s.col[i]);
                    g.uv.push(s.uv[i]);
                    last[i] = Some((key, id));
                    id
                }
            };
            g.idx.push(id);
        }
    }
    buckets.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn town_index_boundary_keeps_the_high_bit() {
        let mut s = Soup::default();
        for count in [65536usize, 65537] {
            s.pos.resize(count, [0.; 3]);
            s.idx = vec![0, 42, (count - 1) as u32];
            let indices = town_indices(&s);
            assert_eq!(matches!(indices, bevy::mesh::Indices::U16(_)), count == 65536);
            assert_eq!(indices.iter().collect::<Vec<_>>(), vec![0, 42, count - 1]);
        }
    }

    #[test]
    fn local_tiles_retain_each_street_triangle_and_reuse_vertices() {
        use sim::{geom::P2, look::Rgb};
        let mut s = Soup::default();
        let color = Rgb {
            r: 0.37,
            g: 0.46,
            b: 0.61,
        };
        for x in [-10., 5., 95., 206.] {
            s.ribbon(
                &[P2::new(x, 1.), P2::new(x + 3., 1.), P2::new(x + 6., 1.)],
                1.,
                0.04,
                color,
            );
        }
        s.ribbon(&[P2::new(-200., 4.), P2::new(300., 4.)], 5., 0., color);
        let parts = tiles(&s);
        assert!(parts.len() >= 5);
        assert!(parts.iter().map(|p| p.pos.len()).sum::<usize>() < s.idx.len());
        let mut actual: Vec<_> = parts.iter().flat_map(Soup::triangle_list).collect();
        let mut expected = s.triangle_list();
        for v in [&mut actual, &mut expected] {
            v.sort_by_key(|t| t.map(|p| p.map(f32::to_bits)));
        }
        assert_eq!(actual, expected);
    }
    #[test]
    fn tile_wraps_and_full_mip_chain_ends_at_one_texel() {
        for i in -4..14 {
            let v = i as f32 * 0.125;
            assert_eq!(noise(0., v, 6, 15), noise(1., v, 6, 15));
            assert_eq!(noise(v, 0., 27, 70), noise(v, 1., 27, 70));
        }
        let data = crust(1.).data.unwrap();
        assert_eq!(data.len(), 4 * (4 * RES * RES - 1) / 3);
        assert!((185..236).contains(&data[data.len() - 4]));
    }
}
