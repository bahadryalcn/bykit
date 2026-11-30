//! Inspect, compare and crop PNG screenshots without writing a script.
use crate::{failed, files, input, Result};
use std::{collections::HashMap, fs, io::Write, path::Path};

/// The most pixels of an image, as many as the largest `--size` has. They take 1 GiB of
/// memory, and up to twice as much while a file is read.
pub(crate) const MAX_PIXELS: u64 = 1 << 28;

struct Image {
    width: usize,
    height: usize,
    /// RGBA, 8 bits per channel, row-major.
    pixels: Vec<u8>,
}

impl Image {
    fn load(path: &Path) -> Result<Self> {
        let file =
            fs::File::open(path).map_err(|e| input(format!("{}: {e}", files::display(path))))?;
        Self::read(std::io::BufReader::new(file), path)
    }

    /// Decode a PNG; `path` names it in errors.
    fn read(source: impl std::io::BufRead + std::io::Seek, path: &Path) -> Result<Self> {
        let mut decoder = png::Decoder::new(source);
        decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut reader = decoder.read_info().map_err(|e| {
            input(format!(
                "{}: not a readable PNG ({e})",
                files::display(path)
            ))
        })?;
        // The size is only what the file says, so it is checked before memory is used.
        let (width, height) = reader.info().size();
        if u64::from(width) * u64::from(height) > MAX_PIXELS {
            return Err(input(format!(
                "{}: PNG too large: {width}×{height} px, at most {MAX_PIXELS} pixels",
                files::display(path)
            )));
        }
        let mut buffer = vec![
            0;
            reader
                .output_buffer_size()
                .ok_or_else(|| input("PNG too large"))?
        ];
        let frame = reader
            .next_frame(&mut buffer)
            .map_err(|e| input(format!("{}: {e}", files::display(path))))?;
        let data = &buffer[..frame.buffer_size()];
        let channels = match frame.color_type {
            png::ColorType::Grayscale => 1,
            png::ColorType::GrayscaleAlpha => 2,
            png::ColorType::Rgb => 3,
            png::ColorType::Rgba => 4,
            png::ColorType::Indexed => return Err(input("indexed PNG was not expanded")),
        };
        let pixels = data
            .chunks_exact(channels)
            .flat_map(|p| match channels {
                1 => [p[0], p[0], p[0], 255],
                2 => [p[0], p[0], p[0], p[1]],
                3 => [p[0], p[1], p[2], 255],
                _ => [p[0], p[1], p[2], p[3]],
            })
            .collect();
        Ok(Self {
            width: frame.width as usize,
            height: frame.height as usize,
            pixels,
        })
    }

    fn pixel(&self, x: usize, y: usize) -> &[u8] {
        let at = (y * self.width + x) * 4;
        &self.pixels[at..at + 4]
    }

    fn save(&self, path: &Path) -> Result<()> {
        let mut bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut bytes, self.width as u32, self.height as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(|e| failed(e.to_string()))?;
            writer
                .write_image_data(&self.pixels)
                .map_err(|e| failed(e.to_string()))?;
        }
        files::atomic(path, &bytes)?
            .persist(path)
            .map_err(|e| failed(format!("{}: {}", files::display(path), e.error)))?;
        Ok(())
    }
}

/// One PNG from rows of PNGs that touch each other. Only one row is decoded at a time.
pub(crate) fn join(rows: &[Vec<Vec<u8>>]) -> Result<Vec<u8>> {
    let size = |piece: &[u8]| crate::capture::png_size(piece);
    let mismatch = || failed("the parts of the screenshot do not fit together");
    let first = rows.first().ok_or_else(mismatch)?;
    let width: u64 = first.iter().map(|piece| u64::from(size(piece).0)).sum();
    let heights = rows.iter().map(|row| row.first().map_or(0, |p| size(p).1));
    let height: u64 = heights.map(u64::from).sum();
    let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
        return Err(mismatch());
    };
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let broken = |e: &dyn std::fmt::Display| failed(format!("cannot join the screenshot: {e}"));
    let mut writer = encoder.write_header().map_err(|e| broken(&e))?;
    let mut stream = writer.stream_writer().map_err(|e| broken(&e))?;
    for row in rows {
        let images = row
            .iter()
            .map(|piece| {
                Image::read(std::io::Cursor::new(piece), Path::new("screenshot"))
                    .map_err(|e| failed(e.message))
            })
            .collect::<Result<Vec<_>>>()?;
        let height = images.first().map_or(0, |image| image.height);
        if images.iter().any(|image| image.height != height)
            || images.iter().map(|image| image.width).sum::<usize>() != width as usize
        {
            return Err(mismatch());
        }
        for y in 0..height {
            for image in &images {
                let line = image.width * 4;
                stream
                    .write_all(&image.pixels[y * line..(y + 1) * line])
                    .map_err(|e| broken(&e))?;
            }
        }
    }
    stream.finish().map_err(|e| broken(&e))?;
    writer.finish().map_err(|e| broken(&e))?;
    Ok(bytes)
}

fn hex(pixel: &[u8]) -> String {
    format!("#{:02x}{:02x}{:02x}", pixel[0], pixel[1], pixel[2])
}

fn percent(part: usize, whole: usize) -> String {
    let value = part as f64 * 100.0 / whole.max(1) as f64;
    if value > 0.0 && value < 0.1 {
        "<0.1%".into()
    } else {
        format!("{value:.1}%")
    }
}

/// Size and dominant colors; flags a picture that is almost one color (blank capture).
fn inspect(image: &Image) -> String {
    let total = image.width * image.height;
    // Bucket by 4 levels per channel so antialiasing does not split one color; each bucket
    // is shown by the first exact color seen in it.
    let mut counts: HashMap<[u8; 3], (usize, [u8; 3])> = HashMap::new();
    for pixel in image.pixels.as_chunks::<4>().0 {
        let exact = [pixel[0], pixel[1], pixel[2]];
        counts
            .entry([pixel[0] & !3, pixel[1] & !3, pixel[2] & !3])
            .or_insert((0, exact))
            .0 += 1;
    }
    let mut ranked: Vec<_> = counts.into_values().collect();
    ranked.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let top: Vec<String> = ranked
        .iter()
        .take(4)
        .map(|(count, color)| format!("{} {}", hex(color), percent(*count, total)))
        .collect();
    let transparent = image
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[3] == 0)
        .count();
    let mut lines = vec![
        format!("{}×{} px", image.width, image.height),
        format!("colors: {}", top.join(" · ")),
    ];
    if transparent > 0 {
        lines.push(format!("transparent: {}", percent(transparent, total)));
    }
    // Only a screen-sized capture that is one color suggests a failed capture; a small
    // crop of a solid control is expected to be one color.
    if image.width * image.height >= 200 * 200
        && ranked
            .first()
            .is_some_and(|(count, _)| count * 100 >= total * 98)
    {
        lines.push("note: almost one color, likely a blank or unloaded capture".into());
    }
    lines.join("\n")
}

fn compare(before: &Image, after: &Image, tolerance: u8, out: Option<&Path>) -> Result<String> {
    if (before.width, before.height) != (after.width, after.height) {
        return Ok(format!(
            "sizes differ: {}×{} vs {}×{} px",
            before.width, before.height, after.width, after.height
        ));
    }
    let mut changed = 0;
    let (mut left, mut top, mut right, mut bottom) = (usize::MAX, usize::MAX, 0, 0);
    let (mut was, mut now): (HashMap<[u8; 3], usize>, HashMap<[u8; 3], usize>) =
        (HashMap::new(), HashMap::new());
    let mut diff = Image {
        width: before.width,
        height: before.height,
        pixels: Vec::with_capacity(before.pixels.len()),
    };
    for y in 0..before.height {
        for x in 0..before.width {
            let (a, b) = (before.pixel(x, y), after.pixel(x, y));
            let differs = a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > tolerance);
            if differs {
                changed += 1;
                (left, top, right, bottom) = (left.min(x), top.min(y), right.max(x), bottom.max(y));
                *was.entry([a[0], a[1], a[2]]).or_default() += 1;
                *now.entry([b[0], b[1], b[2]]).or_default() += 1;
                diff.pixels.extend_from_slice(&[255, 0, 64, 255]);
            } else {
                // Unchanged pixels are dimmed so the red changes stand out.
                let gray = ((a[0] as u16 + a[1] as u16 + a[2] as u16) / 3 / 3 + 170) as u8;
                diff.pixels.extend_from_slice(&[gray, gray, gray, 255]);
            }
        }
    }
    let total = before.width * before.height;
    if changed == 0 {
        return Ok(format!(
            "identical ({}×{} px, tolerance {tolerance})",
            before.width, before.height
        ));
    }
    let mut lines = vec![
        format!(
            "{changed} pixels differ ({}), tolerance {tolerance}",
            percent(changed, total)
        ),
        format!(
            "changed region: x {left}, y {top}, {}×{} px",
            right - left + 1,
            bottom - top + 1
        ),
        format!(
            "changed pixels: before {} → after {}",
            main_colors(was, changed),
            main_colors(now, changed)
        ),
    ];
    if let Some(out) = out {
        diff.save(out)?;
        lines.push(format!("diff image: {}", files::display(out)));
    }
    Ok(lines.join("\n"))
}

/// The two most common exact colors with their share, e.g. `#2563eb 100%`.
fn main_colors(counts: HashMap<[u8; 3], usize>, total: usize) -> String {
    let mut ranked: Vec<_> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    ranked
        .iter()
        .take(2)
        .map(|(color, count)| format!("{} {}", hex(color), percent(*count, total)))
        .collect::<Vec<_>>()
        .join(" · ")
}

fn crop(image: &Image, spec: &str, out: &Path) -> Result<String> {
    let numbers: Vec<usize> = spec
        .split([',', ' ', 'x'])
        .filter(|s| !s.is_empty())
        .map(|s| s.trim().parse())
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| input("--crop expects x,y,width,height in pixels"))?;
    let [x, y, width, height] = numbers[..] else {
        return Err(input("--crop expects x,y,width,height in pixels"));
    };
    let fits = |start: usize, length: usize, limit: usize| {
        length > 0 && start.checked_add(length).is_some_and(|end| end <= limit)
    };
    if !fits(x, width, image.width) || !fits(y, height, image.height) {
        return Err(input(format!(
            "crop {x},{y},{width},{height} falls outside the {}×{} px image",
            image.width, image.height
        )));
    }
    let mut pixels = Vec::with_capacity(width * height * 4);
    for row in y..y + height {
        let start = (row * image.width + x) * 4;
        pixels.extend_from_slice(&image.pixels[start..start + width * 4]);
    }
    Image {
        width,
        height,
        pixels,
    }
    .save(out)?;
    Ok(format!(
        "{}: {width}×{height} px from x {x}, y {y} (to x {}, y {})",
        files::display(out),
        x + width,
        y + height
    ))
}

pub fn run(
    path: &Path,
    compare_with: Option<&Path>,
    crop_spec: Option<&str>,
    out: Option<&Path>,
    tolerance: u8,
) -> Result<String> {
    let image = Image::load(path)?;
    if let Some(other) = compare_with {
        return compare(&image, &Image::load(other)?, tolerance, out);
    }
    if let Some(spec) = crop_spec {
        let out = out.ok_or_else(|| input("--crop needs --out <file.png>"))?;
        return crop(&image, spec, out);
    }
    Ok(inspect(&image))
}
