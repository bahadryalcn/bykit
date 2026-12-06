//! Inspect, compare and crop PNG screenshots without writing a script.
use crate::{failed, files, input, Result};
use std::{cmp::Reverse, collections::HashMap, fs, io::Write, path::Path};

/// The most pixels of an image, as many as the largest `--size` has. They take 1 GiB of
/// memory, and half as much again while a grayscale file is read.
pub(crate) const MAX_PIXELS: u64 = 1 << 28;

/// Changes at most this many pixels apart, across and down, count as one change: there
/// are fewer unchanged pixels than this between them.
const GAP: u32 = 16;

/// The most boxes of separate changes that are listed.
const MAX_BOXES: usize = 8;

fn memory(path: &Path) -> crate::Error {
    failed(format!(
        "{}: cannot allocate memory for PNG",
        files::display(path)
    ))
}

fn buffer<T>(length: usize, path: &Path) -> Result<Vec<T>> {
    let mut data = Vec::new();
    data.try_reserve_exact(length).map_err(|_| memory(path))?;
    Ok(data)
}

fn push<T>(data: &mut Vec<T>, value: T, path: &Path) -> Result<()> {
    data.try_reserve(1).map_err(|_| memory(path))?;
    data.push(value);
    Ok(())
}

fn color_entry<'a, V>(
    counts: &'a mut HashMap<[u8; 3], V>,
    color: [u8; 3],
    path: &Path,
) -> Result<std::collections::hash_map::Entry<'a, [u8; 3], V>> {
    if counts.len() == counts.capacity() {
        counts.try_reserve(1).map_err(|_| memory(path))?;
    }
    Ok(counts.entry(color))
}

#[derive(Default)]
struct PngBytes(Vec<u8>);

impl Write for PngBytes {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0
            .try_reserve(bytes.len())
            .map_err(|_| std::io::Error::other("cannot allocate memory for PNG"))?;
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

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
        decoder.set_transformations(png::Transformations::ALPHA | png::Transformations::STRIP_16);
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
        let length = reader
            .output_buffer_size()
            .ok_or_else(|| input(format!("{}: PNG too large", files::display(path))))?;
        let mut decoded = buffer(length, path)?;
        decoded.resize(length, 0);
        let frame = reader
            .next_frame(&mut decoded)
            .map_err(|e| input(format!("{}: {e}", files::display(path))))?;
        decoded.truncate(frame.buffer_size());
        // `ALPHA` adds the alpha channel and expands palettes, so nothing else is left.
        let pixels = match frame.color_type {
            png::ColorType::Rgba => decoded,
            png::ColorType::GrayscaleAlpha => {
                let mut pixels = buffer(decoded.len() * 2, path)?;
                for &[gray, alpha] in decoded.as_chunks::<2>().0 {
                    pixels.extend_from_slice(&[gray, gray, gray, alpha]);
                }
                pixels
            }
            _ => return Err(input("PNG was not expanded")),
        };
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
        let mut bytes = PngBytes::default();
        let encode_error = |e: png::EncodingError| failed(format!("{}: {e}", files::display(path)));
        {
            let mut encoder = png::Encoder::new(&mut bytes, self.width as u32, self.height as u32);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().map_err(encode_error)?;
            let mut stream = writer.stream_writer().map_err(encode_error)?;
            stream
                .write_all(&self.pixels)
                .map_err(|e| failed(format!("{}: {e}", files::display(path))))?;
            stream.finish().map_err(encode_error)?;
            writer.finish().map_err(encode_error)?;
        }
        files::atomic_shared(path, &bytes.0)?
            .persist(path)
            .map_err(|e| failed(format!("{}: {}", files::display(path), e.error)))?;
        Ok(())
    }
}

/// One PNG from rows of PNGs that touch each other. Only one row is decoded at a time, and
/// each PNG is dropped once it is decoded.
pub(crate) fn join(rows: Vec<Vec<Vec<u8>>>) -> Result<Vec<u8>> {
    let size = |piece: &[u8]| crate::capture::png_size(piece);
    let mismatch = || failed("the parts of the screenshot do not fit together");
    let first = rows.first().ok_or_else(mismatch)?;
    let width: u64 = first.iter().map(|piece| u64::from(size(piece).0)).sum();
    let heights = rows.iter().map(|row| row.first().map_or(0, |p| size(p).1));
    let height: u64 = heights.map(u64::from).sum();
    let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height)) else {
        return Err(mismatch());
    };
    let mut bytes = PngBytes::default();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let broken = |e: &dyn std::fmt::Display| failed(format!("cannot join the screenshot: {e}"));
    let mut writer = encoder.write_header().map_err(|e| broken(&e))?;
    let mut stream = writer.stream_writer().map_err(|e| broken(&e))?;
    for row in rows {
        let images = row
            .into_iter()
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
    Ok(bytes.0)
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
fn inspect(image: &Image, path: &Path) -> Result<String> {
    let total = image.width * image.height;
    // Bucket by 4 levels per channel so antialiasing does not split one color; each bucket
    // is shown by the first exact color seen in it.
    let mut counts: HashMap<[u8; 3], (usize, [u8; 3])> = HashMap::new();
    for pixel in image.pixels.as_chunks::<4>().0 {
        let exact = [pixel[0], pixel[1], pixel[2]];
        color_entry(
            &mut counts,
            [pixel[0] & !3, pixel[1] & !3, pixel[2] & !3],
            path,
        )?
        .or_insert((0, exact))
        .0 += 1;
    }
    let mut ranked = buffer(counts.len(), path)?;
    ranked.extend(counts.into_values());
    ranked.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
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
    Ok(lines.join("\n"))
}

/// The box around some pixels. `right` and `bottom` are its last column and row.
#[derive(Clone, Copy)]
struct Bounds {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

impl Bounds {
    /// Around no pixels. It is never near another box.
    const EMPTY: Self = Self {
        left: u32::MAX,
        top: u32::MAX,
        right: 0,
        bottom: 0,
    };

    fn is_empty(&self) -> bool {
        self.left > self.right
    }

    fn include(&mut self, other: Self) {
        self.left = self.left.min(other.left);
        self.top = self.top.min(other.top);
        self.right = self.right.max(other.right);
        self.bottom = self.bottom.max(other.bottom);
    }

    /// Whether the boxes are at most `GAP` pixels apart. The sides of an image are far
    /// shorter than the largest `u32`, so the sums fit.
    fn near(&self, other: &Self) -> bool {
        self.left <= other.right + GAP
            && other.left <= self.right + GAP
            && self.top <= other.bottom + GAP
            && other.top <= self.bottom + GAP
    }

    fn size(&self) -> (u32, u32) {
        (self.right - self.left + 1, self.bottom - self.top + 1)
    }

    /// Sorts large boxes first, and equally large ones from the top left.
    fn rank(&self) -> (Reverse<u64>, u32, u32, u32) {
        let (width, height) = self.size();
        let area = u64::from(width) * u64::from(height);
        (Reverse(area), self.top, self.left, width)
    }
}

impl std::fmt::Display for Bounds {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (width, height) = self.size();
        write!(f, "x {}, y {}, {width}×{height} px", self.left, self.top)
    }
}

/// The changed pixels, as a box for each cell of `GAP`×`GAP` px. Pixels at most `GAP`
/// apart are in the same cell or in neighbors, so only neighbors need to be compared.
struct Changes {
    all: Bounds,
    columns: usize,
    cells: Vec<Bounds>,
}

impl Changes {
    fn new(width: usize, height: usize, path: &Path) -> Result<Self> {
        let columns = width.div_ceil(GAP as usize);
        let length = columns * height.div_ceil(GAP as usize);
        let mut cells = buffer(length, path)?;
        cells.resize(length, Bounds::EMPTY);
        Ok(Self {
            all: Bounds::EMPTY,
            columns,
            cells,
        })
    }

    fn add(&mut self, x: usize, y: usize) {
        let pixel = Bounds {
            left: x as u32,
            top: y as u32,
            right: x as u32,
            bottom: y as u32,
        };
        self.all.include(pixel);
        self.cells[y / GAP as usize * self.columns + x / GAP as usize].include(pixel);
    }

    /// The boxes of changes that are not near each other. Each cell is taken out once.
    fn separate(mut self, path: &Path) -> Result<Vec<Bounds>> {
        let mut boxes = Vec::new();
        let mut waiting = Vec::new();
        for start in 0..self.cells.len() {
            let mut change = std::mem::replace(&mut self.cells[start], Bounds::EMPTY);
            if change.is_empty() {
                continue;
            }
            push(&mut waiting, (start, change), path)?;
            while let Some((at, cell)) = waiting.pop() {
                let (row, column) = (at / self.columns, at % self.columns);
                for y in row.saturating_sub(1)..=row + 1 {
                    for x in column.saturating_sub(1)..=(column + 1).min(self.columns - 1) {
                        let next = y * self.columns + x;
                        if self.cells.get(next).is_some_and(|other| other.near(&cell)) {
                            let found = std::mem::replace(&mut self.cells[next], Bounds::EMPTY);
                            change.include(found);
                            push(&mut waiting, (next, found), path)?;
                        }
                    }
                }
            }
            push(&mut boxes, change, path)?;
        }
        Ok(boxes)
    }
}

/// A part of an image, as it was requested. It can be empty or outside the image.
struct Area<'a> {
    spec: &'a str,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
}

impl<'a> Area<'a> {
    /// The value of one `--ignore`.
    fn parse(spec: &'a str) -> Result<Self> {
        let number = |text: &str| {
            let text = text.trim();
            let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
            // A number that is too large for `usize` is outside every image, too.
            digits.then(|| text.parse().unwrap_or(usize::MAX))
        };
        let numbers: Option<Vec<usize>> = spec.split(',').map(number).collect();
        let Some(&[x, y, width, height]) = numbers.as_deref() else {
            return Err(input(format!(
                "--ignore expects X,Y,W,H in whole pixels, got `{spec}`"
            )));
        };
        if width == 0 || height == 0 {
            return Err(input(format!("--ignore {spec} is an empty area")));
        }
        Ok(Self {
            spec,
            x,
            y,
            width,
            height,
        })
    }

    /// Whether it is not empty and completely inside `image`.
    fn fits(&self, image: &Image) -> bool {
        let fits = |start: usize, length: usize, limit: usize| {
            length > 0 && start.checked_add(length).is_some_and(|end| end <= limit)
        };
        fits(self.x, self.width, image.width) && fits(self.y, self.height, image.height)
    }
}

fn compare(
    before: &Image,
    after: &Image,
    ignore: &[Area],
    tolerance: u8,
    out: Option<&Path>,
    path: &Path,
) -> Result<String> {
    let same_size = (before.width, before.height) == (after.width, after.height);
    let outside = |area: &&Area| !area.fits(before) && !area.fits(after);
    if let Some(area) = ignore.iter().find(outside) {
        let images = if same_size {
            format!("the {}×{} px image", before.width, before.height)
        } else {
            format!(
                "both images ({}×{} and {}×{} px)",
                before.width, before.height, after.width, after.height
            )
        };
        let spec = area.spec;
        return Err(input(format!("--ignore {spec} falls outside {images}")));
    }
    if !same_size {
        let mut text = format!(
            "sizes differ: {}×{} vs {}×{} px",
            before.width, before.height, after.width, after.height
        );
        if !ignore.is_empty() {
            text.push_str("\nignored: 0 pixels (images of different sizes are not compared)");
        }
        return Ok(text);
    }
    // The corners of the areas, sorted by row. From its row on, a corner changes how many
    // areas cover the pixels from its column on. So many areas that overlap take no more
    // time than others.
    let mut corners = Vec::with_capacity(ignore.len() * 4);
    for area in ignore {
        let (right, bottom) = (area.x + area.width, area.y + area.height);
        corners.extend([
            (area.y, area.x, 1),
            (area.y, right, -1),
            (bottom, area.x, -1),
            (bottom, right, 1),
        ]);
    }
    corners.sort_unstable();
    let mut corners = corners.into_iter().peekable();
    let mut steps = buffer(before.width + 1, path)?;
    steps.resize(before.width + 1, 0_i64);
    let (mut changed, mut ignored) = (0, 0);
    let mut changes = Changes::new(before.width, before.height, path)?;
    let (mut was, mut now): (HashMap<[u8; 3], usize>, HashMap<[u8; 3], usize>) =
        (HashMap::new(), HashMap::new());
    let mut diff = if let Some(out) = out {
        let image = Image {
            width: before.width,
            height: before.height,
            pixels: buffer(before.pixels.len(), out)?,
        };
        Some((out, image))
    } else {
        None
    };
    for y in 0..before.height {
        while let Some((_, x, step)) = corners.next_if(|(row, _, _)| *row == y) {
            steps[x] += step;
        }
        let mut covering = 0_i64;
        for (x, step) in steps[..before.width].iter().enumerate() {
            covering += step;
            let skip = covering > 0;
            let (a, b) = (before.pixel(x, y), after.pixel(x, y));
            let differs = !skip && a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > tolerance);
            if skip {
                ignored += 1;
            }
            if differs {
                changed += 1;
                changes.add(x, y);
                *color_entry(&mut was, [a[0], a[1], a[2]], path)?.or_default() += 1;
                *color_entry(&mut now, [b[0], b[1], b[2]], path)?.or_default() += 1;
            }
            if let Some((_, diff)) = &mut diff {
                // Unchanged pixels are dimmed so the red changes stand out. Ignored ones
                // are dimmed and bluish.
                let gray = ((a[0] as u16 + a[1] as u16 + a[2] as u16) / 3 / 3 + 170) as u8;
                let color: [u8; 4] = if differs {
                    [255, 0, 64, 255]
                } else if skip {
                    [gray - 50, gray - 50, gray, 255]
                } else {
                    [gray, gray, gray, 255]
                };
                diff.pixels.extend_from_slice(&color);
            }
        }
    }
    let total = before.width * before.height;
    let mut lines = vec![if changed > 0 {
        format!(
            "{} ({}), tolerance {tolerance}",
            if changed == 1 {
                "1 pixel differs".into()
            } else {
                format!("{changed} pixels differ")
            },
            percent(changed, total)
        )
    } else {
        let part = if ignore.is_empty() {
            ""
        } else {
            " outside the ignored area"
        };
        format!(
            "identical{part} ({}×{} px, tolerance {tolerance})",
            before.width, before.height
        )
    }];
    if !ignore.is_empty() {
        lines.push(format!(
            "ignored: {} ({})",
            crate::search::plural(ignored, "pixel"),
            percent(ignored, total)
        ));
    }
    if changed == 0 {
        return Ok(lines.join("\n"));
    }
    lines.push(format!("changed region: {}", changes.all));
    let mut boxes = changes.separate(path)?;
    let count = boxes.len();
    if count > 1 {
        lines.push(format!("separate changes: {count}, largest first"));
        if count > MAX_BOXES {
            // Only the listed boxes need to be sorted.
            boxes.select_nth_unstable_by_key(MAX_BOXES, Bounds::rank);
            boxes.truncate(MAX_BOXES);
        }
        boxes.sort_unstable_by_key(Bounds::rank);
        lines.extend(boxes.iter().map(|bounds| format!("  {bounds}")));
        if count > MAX_BOXES {
            lines.push(format!("  (+{} more)", count - MAX_BOXES));
        }
    }
    lines.push(format!(
        "changed pixels: before {} → after {}",
        main_colors(was, changed, path)?,
        main_colors(now, changed, path)?
    ));
    if let Some((out, diff)) = diff {
        diff.save(out)?;
        lines.push(format!("diff image: {}", files::display(out)));
    }
    Ok(lines.join("\n"))
}

/// The two most common exact colors with their share, e.g. `#2563eb 100%`.
fn main_colors(counts: HashMap<[u8; 3], usize>, total: usize, path: &Path) -> Result<String> {
    let mut ranked = buffer(counts.len(), path)?;
    ranked.extend(counts);
    ranked.sort_unstable_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    Ok(ranked
        .iter()
        .take(2)
        .map(|(color, count)| format!("{} {}", hex(color), percent(*count, total)))
        .collect::<Vec<_>>()
        .join(" · "))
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
    let area = Area {
        spec,
        x,
        y,
        width,
        height,
    };
    if !area.fits(image) {
        return Err(input(format!(
            "crop {x},{y},{width},{height} falls outside the {}×{} px image",
            image.width, image.height
        )));
    }
    let mut pixels = buffer(width * height * 4, out)?;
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
    ignore: &[String],
    crop_spec: Option<&str>,
    out: Option<&Path>,
    tolerance: u8,
) -> Result<String> {
    let ignore = ignore
        .iter()
        .map(|spec| Area::parse(spec))
        .collect::<Result<Vec<_>>>()?;
    let image = Image::load(path)?;
    if let Some(other) = compare_with {
        return compare(&image, &Image::load(other)?, &ignore, tolerance, out, path);
    }
    if let Some(spec) = crop_spec {
        let out = out.ok_or_else(|| input("--crop needs --out <file.png>"))?;
        return crop(&image, spec, out);
    }
    inspect(&image, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::{self, tests::fake_tab, OnDialog};
    use png::{BitDepth, ColorType};
    use serde_json::json;
    use std::time::Duration;

    fn encode(width: u32, height: u32, kind: ColorType, depth: BitDepth, data: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(kind);
        encoder.set_depth(depth);
        if kind == ColorType::Indexed {
            encoder.set_palette(vec![1, 2, 3, 4, 5, 6]);
        }
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        bytes
    }

    fn decode(bytes: Vec<u8>) -> Image {
        Image::read(std::io::Cursor::new(bytes), Path::new("a.png")).unwrap()
    }

    #[test]
    fn impossible_buffer_reservation_names_the_png() {
        let error = buffer::<u8>(usize::MAX, Path::new("large.png"))
            .err()
            .unwrap();
        assert_eq!(error.message, "large.png: cannot allocate memory for PNG");
    }

    #[test]
    fn every_kind_of_png_becomes_rgba() {
        use {BitDepth::*, ColorType::*};
        let opaque = [7, 7, 7, 255, 8, 8, 8, 255];
        let palette = [1, 2, 3, 255, 4, 5, 6, 255];
        let cases: [(ColorType, BitDepth, &[u8], [u8; 8]); 8] = [
            (Grayscale, One, &[0x80], [255, 255, 255, 255, 0, 0, 0, 255]),
            (Grayscale, Eight, &[7, 8], opaque),
            (Grayscale, Sixteen, &[7, 0, 8, 0], opaque),
            (
                GrayscaleAlpha,
                Eight,
                &[7, 9, 8, 0],
                [7, 7, 7, 9, 8, 8, 8, 0],
            ),
            (Indexed, One, &[0x40], palette),
            (Indexed, Eight, &[0, 1], palette),
            (Rgb, Eight, &[1, 2, 3, 4, 5, 6], palette),
            (Rgba, Eight, &opaque, opaque),
        ];
        for (kind, depth, data, pixels) in cases {
            let image = decode(encode(2, 1, kind, depth, data));
            assert_eq!((image.width, image.height), (2, 1), "{kind:?} {depth:?}");
            assert_eq!(image.pixels, pixels, "{kind:?} {depth:?}");
        }
    }

    #[test]
    fn join_puts_the_parts_in_their_places() {
        let part = |width: u32, height: u32, gray: u8| {
            let data = vec![gray; (width * height) as usize];
            encode(width, height, ColorType::Grayscale, BitDepth::Eight, &data)
        };
        let rows = vec![
            vec![part(2, 1, 10), part(1, 1, 20)],
            vec![part(2, 2, 30), part(1, 2, 40)],
        ];
        let image = decode(join(rows).unwrap());
        assert_eq!((image.width, image.height), (3, 3));
        let grays: Vec<u8> = image.pixels.iter().step_by(4).copied().collect();
        assert_eq!(grays, [10, 10, 20, 30, 30, 40, 30, 30, 40]);

        let error = join(vec![vec![part(2, 1, 10)], vec![part(1, 1, 20)]]).unwrap_err();
        assert_eq!(
            error.message,
            "the parts of the screenshot do not fit together"
        );
        assert!(join(Vec::new()).is_err());
    }

    /// The error of a capture of `a-400.png`, `a-300.png` and `a-200.png` into `dir`. The
    /// browser refuses the screenshot with number `refused`, counted from 0.
    fn capture_error(dir: &Path, refused: usize) -> String {
        let mut shots = 0;
        let (mut tab, calls) = fake_tab(Duration::from_secs(60), OnDialog::Dismiss, move |call| {
            if call["method"] == "Page.captureScreenshot" {
                shots += 1;
                if shots > refused {
                    return vec![json!({"id": call["id"], "error": {"message": "no"}})];
                }
            }
            vec![json!({"id": call["id"], "result": {"data": "AAAA"}})]
        });
        let options = capture::Options {
            url: None,
            out: &dir.join("a.png"),
            sizes: vec![(400, 300), (300, 200), (200, 100)],
            themes: Vec::new(),
            selector: None,
            wait_ms: 0,
            wait_for: None,
            full_page: false,
            reduced_motion: false,
            timeout: Duration::from_secs(60),
        };
        let error = capture::capture(&mut tab, &options, true).unwrap_err();
        assert_eq!(error.code, 1, "{}", error.message);
        drop(tab);
        calls.join().unwrap();
        error.message
    }

    #[test]
    fn a_failed_capture_names_the_files_it_already_wrote() {
        let dir = tempfile::tempdir().unwrap();
        let path = |name: &str| files::display(&dir.path().join(name));
        let refused = "Page.captureScreenshot: no";
        assert_eq!(capture_error(dir.path(), 0), refused);
        assert!(!dir.path().join("a-400.png").exists());
        assert_eq!(
            capture_error(dir.path(), 2),
            format!(
                "{refused}\nwritten before the error: {}, {}",
                path("a-400.png"),
                path("a-300.png")
            )
        );

        // A folder cannot be replaced by a file.
        fs::create_dir(dir.path().join("a-200.png")).unwrap();
        let message = capture_error(dir.path(), 3);
        let (first, rest) = message.split_once('\n').unwrap();
        assert!(
            first.starts_with(&format!("{}: ", path("a-200.png"))),
            "{message}"
        );
        assert_eq!(
            rest,
            format!(
                "written before the error: {}, {}",
                path("a-400.png"),
                path("a-300.png")
            )
        );
    }
}
