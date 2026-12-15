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
    crate::to_mesh(s)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
}

#[cfg(test)]
mod tests {
    use super::*;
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
