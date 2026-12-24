//! Decoding, thumbnails, palettes and perceptual hashes. Everything happens in memory.

use crate::{
    color::{delta_e, Rgb},
    Error, Result,
};
use clipmorph_platform::RawImage;
use image::{
    codecs::png::{CompressionType, FilterType, PngEncoder},
    imageops, ExtendedColorType, ImageEncoder, ImageReader, Limits, RgbaImage,
};
use std::io::Cursor;

pub const THUMB_EDGE: u32 = 480;
/// Hamming distance (of 64 bits) at or below which two images are shown as near-duplicates.
pub const NEAR_DUPLICATE: u32 = 8;

pub struct Processed {
    pub png: Vec<u8>,
    pub thumb: Vec<u8>,
    pub phash: u64,
    pub palette: Vec<(Rgb, f32)>,
}

pub fn process(raw: &RawImage) -> Result<Processed> {
    let img = to_buffer(raw)?;
    let thumb = thumbnail(&img, THUMB_EDGE);
    Ok(Processed {
        png: encode_png(&img)?,
        phash: phash(&thumb),
        palette: palette(&thumb, 6),
        thumb: encode_png(&thumb)?,
    })
}

pub fn to_buffer(raw: &RawImage) -> Result<RgbaImage> {
    RgbaImage::from_raw(raw.width, raw.height, raw.rgba.clone()).ok_or(Error::BadImage)
}

fn thumbnail(img: &RgbaImage, edge: u32) -> RgbaImage {
    let (w, h) = img.dimensions();
    if w.max(h) <= edge {
        return img.clone();
    }
    let scale = edge as f64 / w.max(h) as f64;
    let size = |v: u32| ((v as f64 * scale).round() as u32).max(1);
    imageops::thumbnail(img, size(w), size(h))
}

pub fn encode_png(img: &RgbaImage) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Adaptive)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|_| Error::BadImage)?;
    Ok(out)
}

/// Decodes with hard limits, so a crafted file can't exhaust memory.
pub fn decode_png(bytes: &[u8]) -> Result<RawImage> {
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| Error::BadImage)?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(32_768);
    limits.max_image_height = Some(32_768);
    limits.max_alloc = Some(1 << 30);
    reader.limits(limits);
    let img = reader.decode().map_err(|_| Error::BadImage)?.into_rgba8();
    Ok(RawImage {
        width: img.width(),
        height: img.height(),
        rgba: img.into_raw(),
    })
}

fn luma_on_white(img: &RgbaImage, w: u32, h: u32) -> Vec<f64> {
    imageops::resize(img, w, h, imageops::FilterType::Triangle)
        .pixels()
        .map(|p| {
            let a = p[3] as f64 / 255.0;
            let c = |i: usize| p[i] as f64 * a + 255.0 * (1.0 - a);
            0.299 * c(0) + 0.587 * c(1) + 0.114 * c(2)
        })
        .collect()
}

/// DCT perceptual hash: survives scaling, recompression and small edits.
pub fn phash(img: &RgbaImage) -> u64 {
    const N: usize = 32;
    let px = luma_on_white(img, N as u32, N as u32);
    let cos: Vec<f64> = (0..8 * N)
        .map(|i| {
            let (u, x) = (i / N, i % N);
            (std::f64::consts::PI * u as f64 * (2 * x + 1) as f64 / (2 * N) as f64).cos()
        })
        .collect();
    let mut rows = [[0.0f64; N]; 8];
    for (u, row) in rows.iter_mut().enumerate() {
        for (y, cell) in row.iter_mut().enumerate() {
            *cell = (0..N).map(|x| px[y * N + x] * cos[u * N + x]).sum();
        }
    }
    let mut coeffs = [0.0f64; 64];
    for v in 0..8 {
        for (u, row) in rows.iter().enumerate() {
            coeffs[v * 8 + u] = (0..N).map(|y| row[y] * cos[v * N + y]).sum();
        }
    }
    // The first coefficient is average brightness, which says nothing about structure.
    let mut sorted: Vec<f64> = coeffs[1..].to_vec();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    // Flat artwork has many coefficients at almost exactly the median; without a margin, rounding
    // noise would decide those bits.
    let margin = sorted.iter().fold(0.0f64, |m, c| m.max(c.abs())) * 0.01;
    coeffs.iter().enumerate().skip(1).fold(
        0,
        |h, (i, c)| if *c > median + margin { h | 1 << i } else { h },
    )
}

/// Deterministic k-means in CIELAB, merging colours that look the same.
pub fn palette(img: &RgbaImage, k: usize) -> Vec<(Rgb, f32)> {
    let small = thumbnail(img, 72);
    let mut counts = std::collections::BTreeMap::<u32, (u32, [u32; 3])>::new();
    for p in small.pixels().filter(|p| p[3] >= 128) {
        let key = ((p[0] >> 3) as u32) << 10 | ((p[1] >> 3) as u32) << 5 | (p[2] >> 3) as u32;
        let e = counts.entry(key).or_default();
        e.0 += 1;
        (0..3).for_each(|i| e.1[i] += p[i] as u32);
    }
    let points: Vec<([f64; 3], Rgb, f64)> = counts
        .values()
        .map(|(n, s)| {
            let c = Rgb((s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8);
            (c.lab(), c, *n as f64)
        })
        .collect();
    let total: f64 = points.iter().map(|p| p.2).sum();
    if points.is_empty() {
        return vec![];
    }
    let d2 = |a: &[f64; 3], b: &[f64; 3]| (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>();
    // Farthest-point seeding from the most common colour, weighted so noise doesn't win.
    let mut centers = vec![points.iter().max_by(|a, b| a.2.total_cmp(&b.2)).unwrap().0];
    while centers.len() < (k + 2).min(points.len()) {
        let next = points
            .iter()
            .max_by(|a, b| {
                let score = |p: &([f64; 3], Rgb, f64)| {
                    centers.iter().map(|c| d2(c, &p.0)).fold(f64::MAX, f64::min) * p.2.sqrt()
                };
                score(a).total_cmp(&score(b))
            })
            .unwrap();
        centers.push(next.0);
    }
    let nearest = |centers: &[[f64; 3]], p: &[f64; 3]| {
        (0..centers.len())
            .min_by(|&a, &b| d2(&centers[a], p).total_cmp(&d2(&centers[b], p)))
            .unwrap()
    };
    for _ in 0..12 {
        let mut sums = vec![([0.0; 3], 0.0); centers.len()];
        for p in &points {
            let s = &mut sums[nearest(&centers, &p.0)];
            (0..3).for_each(|i| s.0[i] += p.0[i] * p.2);
            s.1 += p.2;
        }
        for (c, (s, n)) in centers.iter_mut().zip(&sums) {
            if *n > 0.0 {
                *c = s.map(|v| v / n);
            }
        }
    }
    // Report the real pixel colour closest to each centre rather than a blend nobody drew.
    let mut out: Vec<(Rgb, f64)> = Vec::new();
    let mut weights = vec![0.0; centers.len()];
    for p in &points {
        weights[nearest(&centers, &p.0)] += p.2;
    }
    let mut order: Vec<usize> = (0..centers.len()).filter(|&i| weights[i] > 0.0).collect();
    order.sort_by(|&a, &b| weights[b].total_cmp(&weights[a]));
    for i in order {
        let real = points
            .iter()
            .min_by(|a, b| d2(&a.0, &centers[i]).total_cmp(&d2(&b.0, &centers[i])))
            .unwrap();
        match out.iter_mut().find(|o| delta_e(o.0.lab(), real.0) < 6.0) {
            Some(o) => o.1 += weights[i],
            None => out.push((real.1, weights[i])),
        }
    }
    out.truncate(k);
    out.into_iter()
        .map(|(c, w)| (c, (w / total) as f32))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Deterministic test picture: two flat areas and a diagonal gradient.
    pub fn picture(w: u32, h: u32, seed: u8) -> RawImage {
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x * 100 / w, y * 100 / h);
                let p = if fx < 40 {
                    [0x24, 0x37, 0x2F]
                } else if fy < 50 {
                    [0xE9, 0x8F, 0x72]
                } else {
                    [((fx + fy) as u8).wrapping_mul(seed | 1), 0xB8, 0xAE]
                };
                rgba.extend([p[0], p[1], p[2], 255]);
            }
        }
        RawImage {
            width: w,
            height: h,
            rgba,
        }
    }

    #[test]
    fn processes_and_round_trips() {
        let raw = picture(900, 600, 1);
        let p = process(&raw).unwrap();
        let back = decode_png(&p.png).unwrap();
        assert_eq!((back.width, back.height), (900, 600));
        assert!(back.rgba == raw.rgba);
        let t = decode_png(&p.thumb).unwrap();
        assert_eq!((t.width, t.height), (480, 320));
    }

    #[test]
    fn phash_survives_scaling_but_separates_pictures() {
        let a = phash(&to_buffer(&picture(800, 600, 1)).unwrap());
        let b = phash(&to_buffer(&picture(333, 250, 1)).unwrap());
        assert!(
            (a ^ b).count_ones() <= NEAR_DUPLICATE,
            "{}",
            (a ^ b).count_ones()
        );
        let mut other = picture(800, 600, 1);
        other.rgba.reverse();
        for p in other.rgba.as_chunks_mut::<4>().0 {
            p[3] = 255;
        }
        let c = phash(&to_buffer(&other).unwrap());
        assert!((a ^ c).count_ones() > NEAR_DUPLICATE);
    }

    #[test]
    fn palette_finds_real_dominant_colours_in_order() {
        let p = palette(&to_buffer(&picture(400, 300, 1)).unwrap(), 6);
        assert_eq!(p[0].0, Rgb(0x24, 0x37, 0x2F));
        assert!(p.iter().any(|c| c.0 == Rgb(0xE9, 0x8F, 0x72)));
        assert!((p.iter().map(|c| c.1).sum::<f32>() - 1.0).abs() < 0.05);
        let clear = RgbaImage::new(10, 10);
        assert!(palette(&clear, 6).is_empty());
    }

    #[test]
    fn rejects_garbage_and_lying_sizes() {
        assert!(matches!(decode_png(b"not an image"), Err(Error::BadImage)));
        let mut png = process(&picture(64, 64, 1)).unwrap().png;
        png.truncate(60);
        assert!(matches!(decode_png(&png), Err(Error::BadImage)));
        let bad = RawImage {
            width: 10,
            height: 10,
            rgba: vec![0; 5],
        };
        assert!(process(&bad).is_err());
    }
}
