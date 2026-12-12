//! Paint compact reference labels into a copy of the viewport PNG.
use crate::{failed, Result};
use std::{collections::BTreeSet, io::Cursor};

// Five bits per row. The first glyph is '@', followed by digits 0 through 9.
const GLYPHS: [[u8; 7]; 11] = [
    [14, 17, 23, 21, 23, 16, 14],
    [14, 17, 19, 21, 25, 17, 14],
    [4, 12, 4, 4, 4, 4, 14],
    [14, 17, 1, 2, 4, 8, 31],
    [30, 1, 1, 14, 1, 1, 30],
    [2, 6, 10, 18, 31, 2, 2],
    [31, 16, 16, 30, 1, 1, 30],
    [14, 16, 16, 30, 17, 17, 14],
    [31, 1, 2, 4, 8, 8, 8],
    [14, 17, 17, 14, 17, 17, 14],
    [14, 17, 17, 15, 1, 1, 14],
];
const INK: [u8; 4] = [66, 34, 160, 255];
const WHITE: [u8; 4] = [255; 4];

#[derive(Clone, Copy)]
struct Rect {
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

impl Rect {
    fn overlaps(self, other: Self) -> bool {
        self.x < other.x + other.width
            && other.x < self.x + self.width
            && self.y < other.y + other.height
            && other.y < self.y + self.height
    }
}

pub(crate) fn paint(png: Vec<u8>, marks: &[(u64, [f64; 4])]) -> Result<(Vec<u8>, BTreeSet<u64>)> {
    let (width, height) = super::png_size(&png);
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") || width == 0 || height == 0 {
        return Err(failed("--annotate: browser returned an invalid PNG"));
    }
    if u64::from(width) * u64::from(height) > crate::shot::MAX_PIXELS {
        return Err(failed("--annotate: screenshot is too large"));
    }
    if marks.is_empty() {
        return Ok((png, BTreeSet::new()));
    }
    let decode_error = |error| {
        failed(format!(
            "--annotate: could not read screenshot PNG: {error}"
        ))
    };
    let mut decoder = png::Decoder::new(Cursor::new(png));
    decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(decode_error)?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| failed("--annotate: screenshot is too large"))?;
    let mut pixels = vec![0; size];
    let info = reader.next_frame(&mut pixels).map_err(decode_error)?;
    let (w, h) = (info.width as usize, info.height as usize);
    pixels.truncate(info.buffer_size());
    match info.color_type {
        png::ColorType::Rgba => {}
        png::ColorType::GrayscaleAlpha => {
            let (gray_alpha, _) = pixels.as_chunks::<2>();
            pixels = gray_alpha
                .iter()
                .flat_map(|&[gray, alpha]| [gray, gray, gray, alpha])
                .collect();
        }
        _ => return Err(failed("--annotate: unexpected screenshot color type")),
    }

    let mut badges: Vec<(Rect, Rect, u64, String)> = Vec::new();
    for &(number, [left, top, right, bottom]) in marks {
        let coord =
            |fraction: f64, size: usize| ((fraction * size as f64).round() as usize).min(size - 1);
        let (x, y) = (coord(left, w), coord(top, h));
        let (right, bottom) = (coord(right, w), coord(bottom, h));
        let label = format!("@{number}");
        let (width, height) = (4 + 12 * label.len(), 20);
        if width > w || height > h {
            continue;
        }
        let corners = [
            (x, y.saturating_sub(height)),
            (right.saturating_sub(width), y.saturating_sub(height)),
            (x, bottom),
            (right.saturating_sub(width), bottom),
            (x.saturating_sub(width), y),
            (right, y),
            (x, y),
            (right.saturating_sub(width), bottom.saturating_sub(height)),
        ];
        let badge = corners
            .into_iter()
            .map(|(x, y)| Rect {
                x: x.min(w - width),
                y: y.min(h - height),
                width,
                height,
            })
            .find(|area| badges.iter().all(|(other, ..)| !area.overlaps(*other)));
        let Some(badge) = badge else { continue };
        let outline = Rect {
            x,
            y,
            width: right - x + 1,
            height: bottom - y + 1,
        };
        badges.push((badge, outline, number, label));
    }

    for &(_, outline, ..) in &badges {
        border(&mut pixels, w, outline, INK);
    }
    let mut placed = BTreeSet::new();
    for (badge, _, number, label) in badges {
        fill(&mut pixels, w, badge, INK);
        border(&mut pixels, w, badge, WHITE);
        for (index, byte) in label.bytes().enumerate() {
            let glyph = if byte == b'@' {
                0
            } else {
                usize::from(byte - b'0') + 1
            };
            for (row, bits) in GLYPHS[glyph].into_iter().enumerate() {
                for column in 0..5 {
                    if bits & (1 << (4 - column)) != 0 {
                        let dot = Rect {
                            x: badge.x + 3 + 12 * index + 2 * column,
                            y: badge.y + 3 + 2 * row,
                            width: 2,
                            height: 2,
                        };
                        fill(&mut pixels, w, dot, WHITE);
                    }
                }
            }
        }
        placed.insert(number);
    }

    let encode_error = |error| {
        failed(format!(
            "--annotate: could not write screenshot PNG: {error}"
        ))
    };
    let mut output = Vec::new();
    let mut encoder = png::Encoder::new(&mut output, info.width, info.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(encode_error)?;
    writer.write_image_data(&pixels).map_err(encode_error)?;
    writer.finish().map_err(encode_error)?;
    Ok((output, placed))
}

fn fill(pixels: &mut [u8], stride: usize, area: Rect, color: [u8; 4]) {
    for y in area.y..area.y + area.height {
        let start = (y * stride + area.x) * 4;
        let (row, _) = pixels[start..start + area.width * 4].as_chunks_mut::<4>();
        for pixel in row {
            *pixel = color;
        }
    }
}

fn border(pixels: &mut [u8], stride: usize, area: Rect, color: [u8; 4]) {
    for y in [area.y, area.y + area.height - 1] {
        fill(
            pixels,
            stride,
            Rect {
                y,
                height: 1,
                ..area
            },
            color,
        );
    }
    for x in [area.x, area.x + area.width - 1] {
        fill(
            pixels,
            stride,
            Rect {
                x,
                width: 1,
                ..area
            },
            color,
        );
    }
}
