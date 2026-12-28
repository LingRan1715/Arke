// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Generates Limen's icons (legacy filenames keep references in existing builds working).
//!
//!   cargo run -p genicon -- --windows
//!
//! Reads `crates/app/assets/brand/arke.svg` (large sizes) and `arke-small.svg` (40 px
//! and below: solid, no gradients or shadows, aligned to a 32 px grid so the taskbar and
//! notification area stay crisp), and writes
//! - `crates/app/assets/brand/arke.ico`: the exe icon (taskbar, title bar, Explorer), multi-size
//! - `crates/app/assets/brand/arke-32.png`: the sidebar mark (16 px at 2x, small design)
//! - `crates/app/assets/brand/arke-96.png`: the About page mark (48 px at 2x)
//! - `installer/wizard-*.bmp`: the installer's images (`installer/arke.iss`) at 100%-200% scaling,
//!   32-bit with transparency so the wizard's light and dark backgrounds show through
//! - Without `--windows`, also writes the Linux tarball's and packages' icons
//!
//! The outputs are committed; rerun only after changing the SVGs.

#![expect(
    clippy::print_stdout,
    clippy::expect_used,
    reason = "command-line tool: prints progress and stops on errors"
)]

use std::path::Path;

use resvg::{tiny_skia, usvg};

/// Sizes Windows uses (16/24/32/48 at 100%-300% scaling, plus large icons).
const ICO_SIZES: [u32; 10] = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256];
/// Below this size the small variant is used.
const SMALL_MAX: u32 = 40;

fn render(tree: &usvg::Tree, size: u32) -> tiny_skia::Pixmap {
    let mut pixmap = tiny_skia::Pixmap::new(size, size).expect("pixmap");
    let scale = size as f32 / tree.size().width().max(tree.size().height());
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap
}

/// tiny-skia uses premultiplied alpha; ico and PNG want straight RGBA.
fn straight_rgba(pixmap: &tiny_skia::Pixmap) -> Vec<u8> {
    pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

fn main() {
    // Preview: `cargo run -p genicon -- preview <svg> <out dir>` writes PNGs at a few taskbar
    // sizes for comparing designs.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("preview") && args.len() == 3 {
        let svg = std::fs::read(&args[1]).expect("read SVG");
        let tree = usvg::Tree::from_data(&svg, &usvg::Options::default()).expect("parse SVG");
        let out = Path::new(&args[2]);
        for size in [16, 24, 32, 48, 256] {
            let pixmap = render(&tree, size);
            let image = ico::IconImage::from_rgba_data(size, size, straight_rgba(&pixmap));
            let file = std::fs::File::create(out.join(format!("{size}.png"))).expect("write PNG");
            image.write_png(file).expect("write PNG");
        }
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/app/assets/brand");
    let load = |name: &str| {
        let svg = std::fs::read(root.join(name)).expect("read SVG");
        usvg::Tree::from_data(&svg, &usvg::Options::default()).expect("parse SVG")
    };
    let tree = load("arke.svg");
    let small = load("arke-small.svg");

    let mut dir = ico::IconDir::new(ico::ResourceType::Icon);
    for size in ICO_SIZES {
        let pixmap = render(if size <= SMALL_MAX { &small } else { &tree }, size);
        let image = ico::IconImage::from_rgba_data(size, size, straight_rgba(&pixmap));
        dir.add_entry(ico::IconDirEntry::encode(&image).expect("encode icon"));
    }
    let file = std::fs::File::create(root.join("arke.ico")).expect("write arke.ico");
    dir.write(file).expect("write arke.ico");

    // In-app marks at 2x: the sidebar's 16 px mark uses the small design, the About page's 48 px
    // mark the detailed one.
    for (name, source, size) in [("arke-32.png", &small, 32), ("arke-96.png", &tree, 96)] {
        let png = render(source, size);
        let image = ico::IconImage::from_rgba_data(size, size, straight_rgba(&png));
        let file = std::fs::File::create(root.join(name)).expect("write PNG");
        image.write_png(file).expect("write PNG");
    }
    installer_images(&tree);
    if !args.iter().any(|arg| arg == "--windows") {
        linux_icons(&tree);
    }
    println!("generated {}", root.display());
}

/// The icon theme sizes of the Linux tarball and packages (`packaging/linux/bundle.sh`), next to
/// the scalable `arke.svg`; the same sizes Arke's own menu entry writes
/// (`arke_platform::linux::desktop_entry::ICON_SIZES`).
const LINUX_ICON_SIZES: [u32; 3] = [48, 128, 256];

/// `packaging/linux/icons/arke-<size>.png`.
fn linux_icons(tree: &usvg::Tree) {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/linux/icons");
    std::fs::create_dir_all(&out).expect("create packaging/linux/icons/");
    for size in LINUX_ICON_SIZES {
        let png = render(tree, size);
        let image = ico::IconImage::from_rgba_data(size, size, straight_rgba(&png));
        let file = std::fs::File::create(out.join(format!("arke-{size}.png"))).expect("write PNG");
        image.write_png(file).expect("write PNG");
    }
}

/// Inno Setup's scaling steps; its images come in one file per step.
const SCALES: [(u32, &str); 5] = [
    (100, "100"),
    (125, "125"),
    (150, "150"),
    (175, "175"),
    (200, "200"),
];

/// The wizard's images: the mark in the corner of inner pages (55 px at 100%) and the side panel of
/// the first and last page (164x314 at 100%) with the mark near the top.
fn installer_images(tree: &usvg::Tree) {
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../installer");
    std::fs::create_dir_all(&out).expect("create installer/");
    for (scale, tag) in SCALES {
        let px = |n: u32| n * scale / 100;
        let small = render(tree, px(55));
        write_bmp(&out.join(format!("wizard-small-{tag}.bmp")), &small);
        let mut panel = tiny_skia::Pixmap::new(px(164), px(314)).expect("pixmap");
        let mark = render(tree, px(112));
        panel.draw_pixmap(
            i32::try_from(px(26)).expect("fits"),
            i32::try_from(px(56)).expect("fits"),
            mark.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
        write_bmp(&out.join(format!("wizard-{tag}.bmp")), &panel);
    }
}

/// A 32-bit bottom-up BMP with straight alpha (`WizardImageAlphaFormat=defined`).
fn write_bmp(path: &Path, pixmap: &tiny_skia::Pixmap) {
    let (w, h) = (pixmap.width(), pixmap.height());
    let rgba = straight_rgba(pixmap);
    let row = (w * 4) as usize;
    let data_len = row * h as usize;
    let mut bytes = Vec::with_capacity(54 + data_len);
    let file_len = u32::try_from(54 + data_len).expect("fits");
    let w32 = i32::try_from(w).expect("fits");
    let h32 = i32::try_from(h).expect("fits");
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&file_len.to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&54u32.to_le_bytes());
    bytes.extend_from_slice(&40u32.to_le_bytes());
    bytes.extend_from_slice(&w32.to_le_bytes());
    bytes.extend_from_slice(&h32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&32u16.to_le_bytes());
    bytes.extend_from_slice(&[0; 4]); // BI_RGB
    bytes.extend_from_slice(&u32::try_from(data_len).expect("fits").to_le_bytes());
    bytes.extend_from_slice(&[0; 16]);
    for y in (0..h as usize).rev() {
        for px in rgba[y * row..(y + 1) * row].as_chunks::<4>().0 {
            bytes.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
    }
    std::fs::write(path, bytes).expect("write BMP");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_limen_bends_keep_the_straight_stroke_width() {
        // Work on a 4x grid so edge smoothing costs at most a pixel on either side.
        for (source, center_y) in [
            (
                include_str!("../../../crates/app/assets/brand/arke.svg"),
                92,
            ),
            (
                include_str!("../../../crates/app/assets/brand/arke-small.svg"),
                90,
            ),
        ] {
            let tree =
                usvg::Tree::from_str(source, &usvg::Options::default()).expect("parse logo SVG");
            let pixels = render(&tree, 512);
            let white = |x: usize, y: usize| pixels.pixels()[y * 512 + x].red() >= 128;
            for flip in [false, true] {
                let mark = |x, y| {
                    if flip {
                        white(511 - x, 511 - y)
                    } else {
                        white(x, y)
                    }
                };
                let width = (0..256).filter(|&x| mark(x, 256)).count();
                assert_eq!(width, 64);
                // Sample both tangents and three radial cross sections through the elbow.
                for angle in [0_f32, 22.5, 45., 67.5, 90.] {
                    let (sin, cos) = angle.to_radians().sin_cos();
                    let thickness = (0..112)
                        .filter(|&r| {
                            let x = 46 * 4 - (r as f32 * cos).round() as usize;
                            let y = center_y * 4 + (r as f32 * sin).round() as usize;
                            mark(x, y)
                        })
                        .count();
                    assert!(width.abs_diff(thickness) <= 2, "{angle}°: {thickness} px");
                }
            }
        }
    }

    #[test]
    fn windows_icons_have_rounded_backplates_and_two_white_stems() {
        let data = include_bytes!("../../../crates/app/assets/brand/arke.ico");
        let icon =
            ico::IconDir::read(std::io::Cursor::new(data)).expect("read Windows icon directory");
        assert_eq!(icon.entries().len(), ICO_SIZES.len());
        for (entry, size) in icon.entries().iter().zip(ICO_SIZES) {
            let image = entry.decode().expect("decode Windows icon frame");
            assert_eq!((image.width(), image.height()), (size, size));
            let n = size as usize;
            let pixels = image.rgba_data().as_chunks::<4>().0;
            for corner in [0, n - 1, n * (n - 1), n * n - 1] {
                assert!(pixels[corner][3] < 32, "{size}px corner {corner}");
            }
            let row = &pixels[n * (n / 2)..][..n];
            assert_eq!(row[n / 2], [0, 0, 0, 255]);
            let stems = row.split(|p| p[0] < 128).filter(|run| !run.is_empty());
            assert_eq!(stems.count(), 2, "{size}px");
            for x in [n / 4, n - 1 - n / 4] {
                assert_eq!(row[x], [255; 4], "{size}px at {x}");
            }
        }
    }
}
