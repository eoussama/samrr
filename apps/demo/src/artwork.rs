//! Pictures that are made up, as the games are.

use std::path::Path;
use std::{fs, io};

use image::{Rgb, RgbImage};

/// The colors a picture is made of: the sky above, the sky below, and what stands before it.
const PALETTES: [[[f32; 3]; 3]; 8] = [
    [[24.0, 34.0, 66.0], [214.0, 122.0, 74.0], [18.0, 20.0, 38.0]],
    [
        [18.0, 74.0, 88.0],
        [142.0, 196.0, 176.0],
        [10.0, 38.0, 50.0],
    ],
    [
        [74.0, 30.0, 62.0],
        [232.0, 150.0, 120.0],
        [40.0, 14.0, 38.0],
    ],
    [
        [36.0, 58.0, 40.0],
        [190.0, 192.0, 110.0],
        [18.0, 32.0, 24.0],
    ],
    [
        [30.0, 38.0, 96.0],
        [116.0, 160.0, 226.0],
        [16.0, 20.0, 56.0],
    ],
    [[98.0, 40.0, 26.0], [240.0, 186.0, 92.0], [52.0, 20.0, 16.0]],
    [
        [42.0, 46.0, 54.0],
        [178.0, 186.0, 196.0],
        [22.0, 24.0, 30.0],
    ],
    [
        [64.0, 34.0, 100.0],
        [204.0, 140.0, 214.0],
        [32.0, 16.0, 56.0],
    ],
];

/// Draw hills before a sky with a sun, which `seed` places and colors, and save it.
///
/// A faded picture has no color, as the icon of an achievement that is locked.
// Every number here is a place or a color in a small picture.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
pub(crate) fn draw(path: &Path, width: u32, height: u32, seed: u32, faded: bool) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)?;

    let mut chance = Chance(u64::from(seed) + 1);
    let [above, below, ground] = PALETTES[chance.next(PALETTES.len() as f32) as usize];
    let sun = (
        0.2 + chance.next(0.6),
        0.25 + chance.next(0.25),
        0.09 + chance.next(0.12),
    );
    let hills: Vec<[f32; 4]> = (0..3)
        .map(|_| {
            [
                chance.next(6.3),
                3.0 + chance.next(5.0),
                chance.next(6.3),
                9.0 + chance.next(8.0),
            ]
        })
        .collect();

    let shape = width as f32 / height as f32;
    let picture = RgbImage::from_fn(width, height, |x, y| {
        let (across, down) = (x as f32 / width as f32, y as f32 / height as f32);
        let mut color = mix(above, below, down);

        let distance = ((across - sun.0) * shape).hypot(down - sun.1);
        color = mix(
            [255.0, 240.0, 214.0],
            color,
            ((distance - sun.2) * height as f32).clamp(0.0, 1.0),
        );

        for (nearness, [start, pace, ripple, quick]) in (1_u8..).zip(&hills) {
            let nearness = f32::from(nearness) / 3.0;
            let ridge = 0.5
                + nearness * 0.25
                + (start + across * pace).sin() * 0.09
                + (ripple + across * quick).sin() * 0.03;
            let cover = ((down - ridge) * height as f32).clamp(0.0, 1.0);

            color = mix(color, mix(below, ground, 0.35 + nearness * 0.65), cover);
        }

        if faded {
            let gray = (color[0] * 0.3 + color[1] * 0.6 + color[2] * 0.1) * 0.55;
            color = [gray; 3];
        }

        Rgb(color.map(|part| part as u8))
    });

    picture.save(path).map_err(io::Error::other)
}

/// A color between two others.
fn mix(from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
    std::array::from_fn(|part| from[part] + (to[part] - from[part]) * share)
}

/// Numbers that look like chance, and are the same every time.
struct Chance(u64);

impl Chance {
    /// The next number, from zero up to `limit`.
    // The number that is kept is below 1024, which a float holds exactly.
    #[allow(clippy::cast_precision_loss)]
    fn next(&mut self, limit: f32) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        (self.0 >> 54) as f32 / 1024.0 * limit
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::draw;

    /// The colors of a small picture at places all over it, a line of them for each height.
    fn colors(seed: u32, faded: bool) -> Vec<[u8; 3]> {
        let folder = tempdir().unwrap();
        let path = folder.path().join("made/up.png");
        draw(&path, 64, 32, seed, faded).unwrap();
        let picture = image::open(path).unwrap().into_rgb8();

        (0..48)
            .map(|place| picture.get_pixel(place % 8 * 8 + 3, place / 8 * 4 + 6).0)
            .collect()
    }

    /// Whether two pictures look the same. How a wave is worked out differs a little between
    /// systems.
    fn look_the_same(one: &[[u8; 3]], other: &[[u8; 3]]) -> bool {
        one.len() == other.len()
            && one
                .as_flattened()
                .iter()
                .zip(other.as_flattened())
                .all(|(one, other)| one.abs_diff(*other) <= 3)
    }

    #[test]
    fn draws_hills_before_a_sky_with_a_sun() {
        let drawn = colors(3, false);
        let expected: Vec<[u8; 3]> = "\
            405335 405335 405335 405335 405335 405335 405335 405335 \
            54633d 54633d 54633d 54633d 54633d 9ea080 54633d 54633d \
            677446 677446 677446 677446 677446 fff0d6 677446 677446 \
            7a854f 7a854f 7a854f 7a854f 7a854f e7ddbe 707a49 5c653d \
            414b2f 8d9658 7d864f 5c653d 5c653d 233020 37422a 37422a \
            2d3925 37422a 1d2a1d 122018 122018 122018 122018 37422a"
            .split(' ')
            .map(|color| {
                let color = u32::from_str_radix(color, 16).unwrap();
                let [_, red, green, blue] = color.to_be_bytes();

                [red, green, blue]
            })
            .collect();

        assert!(look_the_same(&drawn, &expected), "{drawn:?}");
        assert!(!look_the_same(&drawn, &colors(4, false)));
    }

    #[test]
    fn a_faded_picture_has_no_color() {
        let drawn = colors(10, true);
        let expected = [
            39, 39, 39, 39, 133, 39, 39, 39, 48, 48, 48, 48, 133, 48, 48, 48, 58, 58, 58, 58, 58,
            58, 58, 58, 68, 68, 68, 68, 68, 51, 51, 68, 47, 32, 32, 32, 30, 13, 27, 51, 29, 32, 32,
            13, 13, 13, 13, 13,
        ]
        .map(|gray: u8| [gray; 3]);

        assert!(look_the_same(&drawn, &expected), "{drawn:?}");
    }
}
