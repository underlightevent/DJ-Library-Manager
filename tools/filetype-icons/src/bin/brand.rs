//! Fabrique les images du logo « Noise » à partir des fichiers fournis par l'utilisateur
//! (`docs/images/nouveau/logo-icon.png` et `logo-text.png`, noir sur fond transparent) :
//! - `src/assets/mark.png` : le « N » seul, recadré (barre de gauche) ;
//! - `src/assets/logo.png` et `docs/images/logo.png` : le mot « NOISE », recadré ;
//! - `src-tauri/icons/logo-source.png` : icône de l'application, « N » noir sur un carré
//!   blanc arrondi (un logo noir sur fond transparent disparaîtrait sur une barre des tâches
//!   sombre). Les tailles sont ensuite produites par `npx tauri icon`.
//!
//! Lancer depuis la racine du projet :
//! `cargo run --release --manifest-path tools/filetype-icons/Cargo.toml --bin brand`

use image::imageops::FilterType;
use image::{Rgba, RgbaImage};

/// Plus petit rectangle contenant tous les pixels visibles.
fn crop(img: &RgbaImage) -> RgbaImage {
    let (w, h) = img.dimensions();
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for (x, y, p) in img.enumerate_pixels() {
        if p[3] > 8 {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
    }
    image::imageops::crop_imm(img, x0, y0, x1 - x0 + 1, y1 - y0 + 1).to_image()
}

/// Place l'image au centre d'un carré transparent (marge en part de la taille).
fn square(img: &RgbaImage, size: u32, margin: f32) -> RgbaImage {
    let inner = (size as f32 * (1.0 - 2.0 * margin)) as u32;
    let (w, h) = img.dimensions();
    let k = inner as f32 / w.max(h) as f32;
    let (nw, nh) = ((w as f32 * k).round() as u32, (h as f32 * k).round() as u32);
    let r = image::imageops::resize(img, nw, nh, FilterType::Lanczos3);
    let mut out = RgbaImage::from_pixel(size, size, Rgba([0, 0, 0, 0]));
    image::imageops::overlay(&mut out, &r, ((size - nw) / 2) as i64, ((size - nh) / 2) as i64);
    out
}

/// Carré blanc aux coins arrondis (bords adoucis), de la taille donnée.
fn rounded_white(size: u32, radius: f32) -> RgbaImage {
    let mut out = RgbaImage::new(size, size);
    let s = size as f32;
    for (x, y, p) in out.enumerate_pixels_mut() {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        let cx = fx.clamp(radius, s - radius);
        let cy = fy.clamp(radius, s - radius);
        let d = ((fx - cx).powi(2) + (fy - cy).powi(2)).sqrt();
        let a = (radius - d + 0.5).clamp(0.0, 1.0);
        *p = Rgba([255, 255, 255, (a * 255.0) as u8]);
    }
    out
}

fn main() {
    let load = |n: &str| image::open(format!("docs/images/nouveau/{n}.png")).unwrap().to_rgba8();
    let mark = crop(&load("logo-icon"));
    let word = crop(&load("logo-text"));

    square(&mark, 512, 0.02).save("src/assets/mark.png").unwrap();

    let h = 240;
    let (w0, h0) = word.dimensions();
    let w = (w0 as f32 * h as f32 / h0 as f32).round() as u32;
    let wordmark = image::imageops::resize(&word, w, h, FilterType::Lanczos3);
    wordmark.save("src/assets/logo.png").unwrap();
    wordmark.save("docs/images/logo.png").unwrap();

    let size = 1024;
    let mut icon = rounded_white(size, size as f32 * 0.22);
    let n = square(&mark, size, 0.17);
    image::imageops::overlay(&mut icon, &n, 0, 0);
    icon.save("src-tauri/icons/logo-source.png").unwrap();
    println!("logo : fait (mot {w}x{h})");
}
