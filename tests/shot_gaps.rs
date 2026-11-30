use assert_cmd::cargo::cargo_bin_cmd;
use std::path::Path;
use tempfile::tempdir;

const WHITE: [u8; 4] = [255, 255, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];

fn write_png(path: &Path, width: u32, height: u32, paint: impl Fn(u32, u32) -> [u8; 4]) {
    let mut pixels = Vec::new();
    for y in 0..height {
        for x in 0..width {
            pixels.extend_from_slice(&paint(x, y));
        }
    }
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&pixels).unwrap();
}

/// The color at (x, y) of an RGBA image that bykit wrote.
fn pixel(path: &Path, x: usize, y: usize) -> [u8; 4] {
    let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut data = vec![0; reader.output_buffer_size().unwrap()];
    let frame = reader.next_frame(&mut data).unwrap();
    let at = (y * frame.width as usize + x) * 4;
    [data[at], data[at + 1], data[at + 2], data[at + 3]]
}

fn bykit(dir: &Path, args: &[&str]) -> (i32, String) {
    let output = cargo_bin_cmd!("bykit")
        .env("BYKIT_STATS", "off")
        .env("LOCALAPPDATA", dir.join("state"))
        .env("XDG_STATE_HOME", dir.join("state"))
        .env("APPDATA", dir.join("config"))
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .current_dir(dir)
        .args(args)
        .timeout(std::time::Duration::from_secs(120))
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (output.status.code().unwrap_or(-1), text)
}

/// The output of `shot a.png --compare b.png` with more arguments, which must succeed.
fn compare(dir: &Path, more: &[&str]) -> String {
    let args = ["shot", "a.png", "--compare", "b.png"];
    let (code, text) = bykit(dir, &[&args[..], more].concat());
    assert_eq!(code, 0, "{more:?}: {text}");
    text.trim_end().to_owned()
}

#[test]
fn ignored_pixels_do_not_count() {
    let dir = tempdir().unwrap();
    write_png(&dir.path().join("a.png"), 100, 50, |_, _| WHITE);
    // 2 changed pixels at the top left, and 3 at the bottom right.
    write_png(&dir.path().join("b.png"), 100, 50, |x, y| {
        if (x < 2 && y == 0) || (x >= 97 && y == 49) {
            RED
        } else {
            WHITE
        }
    });

    // The areas share 25 pixels, which count once.
    assert_eq!(
        compare(
            dir.path(),
            &[
                "--ignore",
                "0,0,10,10",
                "--ignore",
                "5, 5, 10, 10",
                "--out",
                "diff.png"
            ]
        ),
        "3 pixels differ (<0.1%), tolerance 8\n\
         ignored: 175 pixels (3.5%)\n\
         changed region: x 97, y 49, 3×1 px\n\
         changed pixels: before #ffffff 100.0% → after #ff0000 100.0%\n\
         diff image: diff.png"
    );
    let diff = dir.path().join("diff.png");
    assert_eq!(pixel(&diff, 98, 49), [255, 0, 64, 255]);
    assert_eq!(pixel(&diff, 50, 20), [255, 255, 255, 255]);
    assert_eq!(pixel(&diff, 0, 0), [205, 205, 255, 255]);
    assert_eq!(pixel(&diff, 14, 14), [205, 205, 255, 255]);
    assert_eq!(pixel(&diff, 15, 14), [255, 255, 255, 255]);

    assert_eq!(
        compare(
            dir.path(),
            &["--ignore", "0,0,2,1", "--ignore", "97,49,3,1"]
        ),
        "identical outside the ignored area (100×50 px, tolerance 8)\n\
         ignored: 5 pixels (0.1%)"
    );
    // The same area twice, up to every edge.
    assert_eq!(
        compare(
            dir.path(),
            &["--ignore", "0,0,100,50", "--ignore", "0,0,100,50"]
        ),
        "identical outside the ignored area (100×50 px, tolerance 8)\n\
         ignored: 5000 pixels (100.0%)"
    );

    // Also when the files are equal.
    let (code, text) = bykit(
        dir.path(),
        &["shot", "a.png", "--compare", "a.png", "--ignore", "1,1,1,1"],
    );
    assert_eq!(code, 0, "{text}");
    assert_eq!(
        text.trim_end(),
        "identical outside the ignored area (100×50 px, tolerance 8)\n\
         ignored: 1 pixels (<0.1%)"
    );
}

#[test]
fn wrong_ignored_areas_are_refused() {
    let dir = tempdir().unwrap();
    write_png(&dir.path().join("a.png"), 40, 30, |_, _| WHITE);
    write_png(&dir.path().join("b.png"), 40, 30, |_, _| WHITE);
    write_png(&dir.path().join("small.png"), 4, 60, |_, _| WHITE);

    for area in [
        "",
        "1,2,3",
        "1,2,3,4,5",
        "1,2,3,x",
        "1,2,,4",
        "1.5,2,3,4",
        "1,+2,3,4",
        "1,-2,3,4",
        "1x2x3x4",
    ] {
        let (code, text) = bykit(
            dir.path(),
            &["shot", "a.png", "--compare", "b.png", "--ignore", area],
        );
        assert_eq!(code, 2, "{area}: {text}");
        let message = format!("--ignore expects X,Y,W,H in whole pixels, got `{area}`");
        assert!(text.contains(&message), "{text}");
    }
    for area in ["1,2,0,4", "1,2,3,0"] {
        let (code, text) = bykit(
            dir.path(),
            &["shot", "a.png", "--compare", "b.png", "--ignore", area],
        );
        assert_eq!(code, 2, "{area}: {text}");
        let message = format!("--ignore {area} is an empty area");
        assert!(text.contains(&message), "{text}");
    }
    for area in [
        "40,0,1,1",
        "0,30,1,1",
        "35,0,6,1",
        "0,0,40,31",
        "1,0,18446744073709551615,1",
        "0,18446744073709551615,1,1",
        "0,0,1,99999999999999999999999999",
    ] {
        // A correct area before it does not hide it.
        let args = [
            "shot",
            "a.png",
            "--compare",
            "b.png",
            "--ignore",
            "0,0,40,30",
            "--ignore",
            area,
        ];
        let (code, text) = bykit(dir.path(), &args);
        assert_eq!(code, 2, "{area}: {text}");
        let message = format!("--ignore {area} falls outside the 40×30 px image");
        assert!(text.contains(&message), "{text}");
    }

    for args in [
        &["shot", "a.png", "--ignore", "0,0,1,1"][..],
        &[
            "shot", "a.png", "--crop", "0,0,1,1", "--out", "x.png", "--ignore", "0,0,1,1",
        ],
        &[
            "shot",
            "http://x.test/",
            "--out",
            "x.png",
            "--ignore",
            "0,0,1,1",
        ],
    ] {
        let (code, text) = bykit(dir.path(), args);
        assert_eq!(code, 2, "{args:?}: {text}");
    }
    assert!(!dir.path().join("x.png").exists());

    // Images of different sizes: an area has to fit into one of them.
    let args = ["shot", "a.png", "--compare", "small.png", "--ignore"];
    for area in ["30,0,10,10", "0,50,4,10"] {
        let (code, text) = bykit(dir.path(), &[&args[..], &[area]].concat());
        assert_eq!(code, 0, "{text}");
        assert_eq!(
            text.trim_end(),
            "sizes differ: 40×30 vs 4×60 px\n\
             ignored: 0 pixels (images of different sizes are not compared)"
        );
    }
    let (code, text) = bykit(dir.path(), &[&args[..], &["30,50,1,1"]].concat());
    assert_eq!(code, 2, "{text}");
    let message = "--ignore 30,50,1,1 falls outside both images (40×30 and 4×60 px)";
    assert!(text.contains(message), "{text}");
}

#[test]
fn separate_changes_have_their_own_boxes() {
    let dir = tempdir().unwrap();
    let a = dir.path().join("a.png");
    let b = dir.path().join("b.png");
    write_png(&a, 200, 100, |_, _| WHITE);
    let change = |areas: &[[u32; 4]]| {
        write_png(&b, 200, 100, |x, y| {
            let inside = |[left, top, width, height]: &[u32; 4]| {
                (*left..left + width).contains(&x) && (*top..top + height).contains(&y)
            };
            if areas.iter().any(inside) {
                RED
            } else {
                WHITE
            }
        });
    };
    let colors = "changed pixels: before #ffffff 100.0% → after #ff0000 100.0%";

    // One area, across many cells, has no list.
    change(&[[10, 5, 150, 2], [158, 5, 2, 90]]);
    assert_eq!(
        compare(dir.path(), &[]),
        format!(
            "476 pixels differ (2.4%), tolerance 8\n\
             changed region: x 10, y 5, 150×90 px\n{colors}"
        )
    );

    // 15 unchanged pixels between the first two, wherever they are; 16 to the third.
    for left in [0, 7, 15, 16, 20] {
        change(&[
            [left, 10, 1, 1],
            [left + 16, 26, 1, 1],
            [left + 33, 26, 2, 1],
        ]);
        assert_eq!(
            compare(dir.path(), &[]),
            format!(
                "4 pixels differ (<0.1%), tolerance 8\n\
                 changed region: x {left}, y 10, 35×17 px\n\
                 separate changes: 2, largest first\n  \
                 x {left}, y 10, 17×17 px\n  \
                 x {}, y 26, 2×1 px\n{colors}",
                left + 33
            )
        );
    }

    // An ignored change has no box.
    assert_eq!(
        compare(dir.path(), &["--ignore", "53,26,2,1"]),
        format!(
            "2 pixels differ (<0.1%), tolerance 8\n\
             ignored: 2 pixels (<0.1%)\n\
             changed region: x 20, y 10, 17×17 px\n{colors}"
        )
    );

    // 10 changes: a large one at the end, and nine of the same size.
    let mut areas: Vec<[u32; 4]> = (0..9).map(|n| [n % 5 * 40, n / 5 * 40, 1, 1]).collect();
    areas.push([190, 90, 5, 4]);
    change(&areas);
    assert_eq!(
        compare(dir.path(), &[]),
        format!(
            "29 pixels differ (0.1%), tolerance 8\n\
             changed region: x 0, y 0, 195×94 px\n\
             separate changes: 10, largest first\n  \
             x 190, y 90, 5×4 px\n  \
             x 0, y 0, 1×1 px\n  \
             x 40, y 0, 1×1 px\n  \
             x 80, y 0, 1×1 px\n  \
             x 120, y 0, 1×1 px\n  \
             x 160, y 0, 1×1 px\n  \
             x 0, y 40, 1×1 px\n  \
             x 40, y 40, 1×1 px\n  \
             (+2 more)\n{colors}"
        )
    );
}
