use anyhow::{Result, anyhow};
use tray_icon::Icon;

use crate::power::Tier;

pub const SIZE: u32 = 32;

const SUPERSAMPLE: u32 = 8;
const CENTER: f32 = SIZE as f32 / 2.0;
const DISC_RADIUS: f32 = 14.5;
const WHITE: f32 = 255.0;

const SAVER_COLOR: [u8; 3] = [0x16, 0xA3, 0x4A];
const BALANCED_COLOR: [u8; 3] = [0x25, 0x63, 0xEB];
const PERFORMANCE_COLOR: [u8; 3] = [0xEA, 0x58, 0x0C];
const OTHER_COLOR: [u8; 3] = [0x64, 0x74, 0x8B];

const LEAF_HALF_LENGTH: f32 = 9.6;
const LEAF_HALF_WIDTH: f32 = 4.9;

const BOLT: [(f32, f32); 6] = [
    (19.1, 5.9),
    (9.6, 17.6),
    (15.1, 17.8),
    (13.3, 26.3),
    (23.3, 13.9),
    (17.6, 13.7),
];

pub struct Icons {
    saver: Icon,
    balanced: Icon,
    performance: Icon,
    other: Icon,
}

impl Icons {
    pub fn load() -> Result<Self> {
        Ok(Self {
            saver: make_icon(Some(Tier::Saver))?,
            balanced: make_icon(Some(Tier::Balanced))?,
            performance: make_icon(Some(Tier::Performance))?,
            other: make_icon(None)?,
        })
    }

    pub fn for_tier(&self, tier: Option<Tier>) -> &Icon {
        match tier {
            Some(Tier::Saver) => &self.saver,
            Some(Tier::Balanced) => &self.balanced,
            Some(Tier::Performance) => &self.performance,
            None => &self.other,
        }
    }
}

fn make_icon(tier: Option<Tier>) -> Result<Icon> {
    Icon::from_rgba(render_rgba(tier), SIZE, SIZE)
        .map_err(|error| anyhow!("create tray icon: {error}"))
}

pub fn render_rgba(tier: Option<Tier>) -> Vec<u8> {
    render_at(SIZE, tier)
}

pub fn render_at(size: u32, tier: Option<Tier>) -> Vec<u8> {
    let disc = disc_color(tier);
    let total = (SUPERSAMPLE * SUPERSAMPLE) as f32;
    let step = 1.0 / SUPERSAMPLE as f32;
    let scale = SIZE as f32 / size as f32;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);

    for py in 0..size {
        for px in 0..size {
            let mut disc_hits = 0u32;
            let mut glyph_hits = 0u32;
            for sy in 0..SUPERSAMPLE {
                for sx in 0..SUPERSAMPLE {
                    let x = (px as f32 + (sx as f32 + 0.5) * step) * scale;
                    let y = (py as f32 + (sy as f32 + 0.5) * step) * scale;
                    if (x - CENTER).powi(2) + (y - CENTER).powi(2) <= DISC_RADIUS * DISC_RADIUS {
                        disc_hits += 1;
                    }
                    if glyph_hit(tier, x, y) {
                        glyph_hits += 1;
                    }
                }
            }
            let glyph = glyph_hits as f32 / total;
            let alpha = (disc_hits as f32 / total * WHITE).round() as u8;
            pixels.extend_from_slice(&[
                mix(disc[0], glyph),
                mix(disc[1], glyph),
                mix(disc[2], glyph),
                alpha,
            ]);
        }
    }

    pixels
}

fn disc_color(tier: Option<Tier>) -> [u8; 3] {
    match tier {
        Some(Tier::Saver) => SAVER_COLOR,
        Some(Tier::Balanced) => BALANCED_COLOR,
        Some(Tier::Performance) => PERFORMANCE_COLOR,
        None => OTHER_COLOR,
    }
}

fn mix(channel: u8, glyph: f32) -> u8 {
    (f32::from(channel) + (WHITE - f32::from(channel)) * glyph).round() as u8
}

fn glyph_hit(tier: Option<Tier>, x: f32, y: f32) -> bool {
    match tier {
        Some(Tier::Saver) => leaf(x, y),
        Some(Tier::Balanced) => balanced(x, y),
        Some(Tier::Performance) => polygon(x, y, &BOLT),
        None => ring(x, y),
    }
}

fn leaf(x: f32, y: f32) -> bool {
    const RADIUS: f32 = (LEAF_HALF_LENGTH * LEAF_HALF_LENGTH + LEAF_HALF_WIDTH * LEAF_HALF_WIDTH)
        / (2.0 * LEAF_HALF_WIDTH);
    const OFFSET: f32 = (RADIUS - LEAF_HALF_WIDTH) * std::f32::consts::FRAC_1_SQRT_2;

    let dx = x - CENTER;
    let dy = y - CENTER;
    let body = (dx - OFFSET).powi(2) + (dy - OFFSET).powi(2) <= RADIUS * RADIUS
        && (dx + OFFSET).powi(2) + (dy + OFFSET).powi(2) <= RADIUS * RADIUS;
    let stem = segment(x, y, 9.57, 22.43, 7.2, 24.8, 1.1);
    let vein = segment(x, y, 9.92, 22.08, 14.59, 17.41, 0.7);
    (body || stem) && !vein
}

fn balanced(x: f32, y: f32) -> bool {
    rounded_box(x, y, CENTER, 13.0, 5.75, 1.5, 1.5)
        || rounded_box(x, y, CENTER, 19.0, 5.75, 1.5, 1.5)
}

fn ring(x: f32, y: f32) -> bool {
    let distance_squared = (x - CENTER).powi(2) + (y - CENTER).powi(2);
    (2.6 * 2.6..=5.4 * 5.4).contains(&distance_squared)
}

fn rounded_box(
    px: f32,
    py: f32,
    cx: f32,
    cy: f32,
    half_width: f32,
    half_height: f32,
    radius: f32,
) -> bool {
    let qx = (px - cx).abs() - (half_width - radius);
    let qy = (py - cy).abs() - (half_height - radius);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) <= radius
}

fn segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32, half_width: f32) -> bool {
    let abx = bx - ax;
    let aby = by - ay;
    let apx = px - ax;
    let apy = py - ay;
    let t = ((apx * abx + apy * aby) / (abx * abx + aby * aby)).clamp(0.0, 1.0);
    let dx = apx - abx * t;
    let dy = apy - aby * t;
    dx * dx + dy * dy <= half_width * half_width
}

fn polygon(px: f32, py: f32, points: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut previous = points.len() - 1;
    for current in 0..points.len() {
        let (ax, ay) = points[current];
        let (bx, by) = points[previous];
        if (ay > py) != (by > py) && px < (bx - ax) * (py - ay) / (by - ay) + ax {
            inside = !inside;
        }
        previous = current;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(rgba: &[u8], x: u32, y: u32) -> [u8; 4] {
        let index = ((y * SIZE + x) * 4) as usize;
        rgba[index..index + 4].try_into().unwrap()
    }

    const ALL: [Option<Tier>; 4] = [
        Some(Tier::Saver),
        Some(Tier::Balanced),
        Some(Tier::Performance),
        None,
    ];

    #[test]
    fn renders_expected_buffer_size() {
        for tier in ALL {
            assert_eq!(render_rgba(tier).len(), (SIZE * SIZE * 4) as usize);
        }
    }

    #[test]
    fn disc_is_transparent_outside_and_opaque_inside() {
        for tier in ALL {
            let rgba = render_rgba(tier);
            assert_eq!(pixel(&rgba, 0, 0)[3], 0);
            assert_eq!(pixel(&rgba, SIZE - 1, SIZE - 1)[3], 0);
            assert_eq!(pixel(&rgba, 4, 16)[3], 255);
            let opaque = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| pixel[3] == 255)
                .count();
            assert!((560..=680).contains(&opaque), "opaque pixels: {opaque}");
        }
    }

    #[test]
    fn disc_edges_are_antialiased() {
        for tier in ALL {
            let rgba = render_rgba(tier);
            assert!(
                rgba.as_chunks::<4>()
                    .0
                    .iter()
                    .any(|pixel| pixel[3] > 0 && pixel[3] < 255)
            );
        }
    }

    #[test]
    fn glyphs_cover_their_centers_and_stay_inside_the_disc() {
        assert_eq!(
            pixel(&render_rgba(Some(Tier::Saver)), 15, 15),
            [255, 255, 255, 255]
        );
        assert_eq!(
            pixel(&render_rgba(Some(Tier::Performance)), 15, 15),
            [255, 255, 255, 255]
        );
        assert_eq!(
            pixel(&render_rgba(Some(Tier::Balanced)), 15, 15),
            [0x25, 0x63, 0xEB, 255]
        );
        assert_eq!(pixel(&render_rgba(None), 15, 15), [0x64, 0x74, 0x8B, 255]);

        for tier in ALL {
            let rgba = render_rgba(tier);
            let light = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| {
                    pixel[0] > 200 && pixel[1] > 200 && pixel[2] > 200 && pixel[3] == 255
                })
                .count();
            assert!(light > 20, "glyph pixels for {tier:?}: {light}");
        }
    }

    #[test]
    fn every_state_has_a_distinct_icon() {
        let rendered: Vec<Vec<u8>> = ALL.iter().map(|tier| render_rgba(*tier)).collect();
        for (index, first) in rendered.iter().enumerate() {
            for second in &rendered[index + 1..] {
                assert_ne!(first, second);
            }
        }
    }

    #[test]
    fn renders_icons_at_arbitrary_sizes() {
        for size in [16, 24, 32, 48, 64, 256] {
            let rgba = render_at(size, Some(Tier::Balanced));
            assert_eq!(rgba.len(), (size * size * 4) as usize);
            assert_eq!(pixel(&rgba, 0, 0)[3], 0);
            assert!(rgba.as_chunks::<4>().0.iter().any(|pixel| pixel[3] == 255));
        }
    }

    #[test]
    #[ignore = "writes assets/power-tray.ico"]
    fn export_app_icon() {
        use std::fs::{self, File};

        use ico::{IconDir, IconDirEntry, IconImage, ResourceType};

        let mut directory = IconDir::new(ResourceType::Icon);
        for size in [16, 24, 32, 48, 64, 256] {
            let image =
                IconImage::from_rgba_data(size, size, render_at(size, Some(Tier::Balanced)));
            let entry = if size >= 256 {
                IconDirEntry::encode_as_png(&image)
            } else {
                IconDirEntry::encode_as_bmp(&image)
            }
            .expect("encode icon entry");
            directory.add_entry(entry);
        }

        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("assets")
            .join("power-tray.ico");
        fs::create_dir_all(path.parent().expect("icon directory")).expect("create icon directory");
        let mut file = File::create(&path).expect("create icon file");
        directory.write(&mut file).expect("write icon file");
    }
}
