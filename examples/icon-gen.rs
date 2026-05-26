use image::{
    DynamicImage, ImageFormat, Pixel, Rgba, RgbaImage,
    imageops::{self, FilterType},
};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};

const CANVAS: u32 = 1024;
const SUBJECT_SIZE: u32 = 720;
const BG: Rgba<u8> = Rgba([248, 244, 236, 255]);
const BORDER: Rgba<u8> = Rgba([216, 205, 188, 255]);
const TILE_SIZE: u32 = 840;
const TILE_RADIUS: f32 = 184.0;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let source = root.join("assets/icons/source/singboot-icon.png");
    let output = root.join("assets/icons");

    fs::create_dir_all(output.join("macos/app.iconset")).unwrap();
    fs::create_dir_all(output.join("windows")).unwrap();
    fs::create_dir_all(output.join("runtime")).unwrap();

    let base = make_base_icon(&source);
    save_png(&base, &output.join("macos/icon_1024x1024.png"));
    save_png(&resize(&base, 256), &output.join("runtime/app-icon.png"));
    save_png(&resize(&base, 128), &root.join("assets/app-icon.png"));

    let mac_entries = [
        ("icon_16x16.png", 16),
        ("icon_16x16@2x.png", 32),
        ("icon_32x32.png", 32),
        ("icon_32x32@2x.png", 64),
        ("icon_128x128.png", 128),
        ("icon_128x128@2x.png", 256),
        ("icon_256x256.png", 256),
        ("icon_256x256@2x.png", 512),
        ("icon_512x512.png", 512),
        ("icon_512x512@2x.png", 1024),
    ];
    for (name, size) in mac_entries {
        save_png(
            &resize(&base, size),
            &output.join("macos/app.iconset").join(name),
        );
    }
    let icns_images = [
        ("icp4", 16),
        ("icp5", 32),
        ("icp6", 64),
        ("ic07", 128),
        ("ic08", 256),
        ("ic09", 512),
        ("ic10", 1024),
    ]
    .into_iter()
    .map(|(kind, size)| (kind, encode_png(&resize(&base, size))))
    .collect::<Vec<_>>();
    write_icns(&icns_images, &output.join("macos/app.icns"));

    let windows_sizes = [16, 24, 32, 48, 64, 128, 256];
    let mut windows_images = Vec::new();
    for size in windows_sizes {
        let image = resize(&base, size);
        save_png(
            &image,
            &output.join("windows").join(format!("icon-{size}.png")),
        );
        windows_images.push((size, encode_png(&image)));
    }
    write_ico(&windows_images, &output.join("windows/app.ico"));
}

fn make_base_icon(source: &Path) -> RgbaImage {
    let source = image::open(source)
        .expect("source icon should be readable")
        .resize_exact(SUBJECT_SIZE, SUBJECT_SIZE, FilterType::Lanczos3)
        .to_rgba8();
    let mut canvas = RgbaImage::from_pixel(CANVAS, CANVAS, Rgba([0, 0, 0, 0]));
    draw_rounded_tile(&mut canvas);
    let line_art = extract_line_art(&source);
    let offset = ((CANVAS - SUBJECT_SIZE) / 2) as i64;
    imageops::overlay(&mut canvas, &line_art, offset, offset);
    canvas
}

fn draw_rounded_tile(canvas: &mut RgbaImage) {
    let min = ((CANVAS - TILE_SIZE) / 2) as f32;
    let center = CANVAS as f32 * 0.5;
    let half = TILE_SIZE as f32 * 0.5;

    for y in 0..CANVAS {
        for x in 0..CANVAS {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let qx = (px - center).abs() - (half - TILE_RADIUS);
            let qy = (py - center).abs() - (half - TILE_RADIUS);
            let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0)
                - TILE_RADIUS;
            if outside > 1.0 {
                continue;
            }

            let coverage = (1.0 - outside).clamp(0.0, 1.0);
            let near_border = px < min + 2.0
                || px > min + TILE_SIZE as f32 - 2.0
                || py < min + 2.0
                || py > min + TILE_SIZE as f32 - 2.0
                || outside > -2.0;
            let color = if near_border { BORDER } else { BG };
            canvas.put_pixel(
                x,
                y,
                Rgba([
                    color[0],
                    color[1],
                    color[2],
                    (color[3] as f32 * coverage) as u8,
                ]),
            );
        }
    }
}

fn extract_line_art(source: &RgbaImage) -> RgbaImage {
    let mut line_art = RgbaImage::new(source.width(), source.height());
    let edge_margin = source.width() / 10;

    for (x, y, pixel) in source.enumerate_pixels() {
        let near_source_edge = x < edge_margin
            || y < edge_margin
            || x + edge_margin >= source.width()
            || y + edge_margin >= source.height();
        if near_source_edge {
            continue;
        }

        let channels = pixel.channels();
        let luma =
            0.2126 * channels[0] as f32 + 0.7152 * channels[1] as f32 + 0.0722 * channels[2] as f32;
        if luma >= 205.0 {
            continue;
        }

        let alpha = ((205.0 - luma) * 2.8).clamp(0.0, 210.0) as u8;
        if alpha > 10 {
            line_art.put_pixel(x, y, Rgba([80, 78, 74, alpha]));
        }
    }

    line_art
}

fn resize(image: &RgbaImage, size: u32) -> RgbaImage {
    DynamicImage::ImageRgba8(image.clone())
        .resize_exact(size, size, FilterType::Lanczos3)
        .to_rgba8()
}

fn save_png(image: &RgbaImage, path: &Path) {
    image.save_with_format(path, ImageFormat::Png).unwrap();
}

fn encode_png(image: &RgbaImage) -> Vec<u8> {
    let mut buffer = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image.clone())
        .write_to(&mut buffer, ImageFormat::Png)
        .unwrap();
    buffer.into_inner()
}

fn write_ico(images: &[(u32, Vec<u8>)], path: &Path) {
    let count = images.len() as u16;
    let dir_size = 6 + images.len() * 16;
    let mut offset = dir_size as u32;
    let mut out = Vec::new();

    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());

    for (size, png) in images {
        out.push(if *size == 256 { 0 } else { *size as u8 });
        out.push(if *size == 256 { 0 } else { *size as u8 });
        out.push(0);
        out.push(0);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += png.len() as u32;
    }

    for (_, png) in images {
        out.extend_from_slice(png);
    }

    fs::write(path, out).unwrap();
}

fn write_icns(images: &[(&str, Vec<u8>)], path: &Path) {
    let total_len = 8 + images
        .iter()
        .map(|(_, image)| 8 + image.len())
        .sum::<usize>();
    let mut out = Vec::with_capacity(total_len);

    out.extend_from_slice(b"icns");
    out.extend_from_slice(&(total_len as u32).to_be_bytes());

    for (kind, image) in images {
        out.extend_from_slice(kind.as_bytes());
        out.extend_from_slice(&((image.len() + 8) as u32).to_be_bytes());
        out.extend_from_slice(image);
    }

    fs::write(path, out).unwrap();
}
