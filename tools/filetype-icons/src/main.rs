//! Fabrique les icônes des fichiers audio affichées par Windows quand l'application est le
//! lecteur par défaut. Les modèles (FLAC, MP3, WAV, M4A) sont fournis par l'utilisateur dans
//! `src-tauri/icons/filetypes/source` ; AIFF, OGG et OPUS sont dessinés dans le même style
//! (octogone de couleur, lettres carrées blanches, logo en bas), chacun avec sa couleur.
//!
//! Lancer depuis la racine du projet : `cargo run --release --manifest-path tools/filetype-icons/Cargo.toml`

use image::codecs::ico::{IcoEncoder, IcoFrame};
use image::imageops::FilterType;
use image::{ExtendedColorType, Rgba, RgbaImage};
use std::path::Path;

const DIR: &str = "src-tauri/icons/filetypes";
const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// Lettres carrées, comme sur les modèles : rectangles (x0, y0, x1, y1) en pixels d'un
/// modèle de 1932 px, dans une case de 311 de haut (largeur donnée à part).
fn glyph(c: char) -> (i32, Vec<[i32; 4]>) {
    let w = 311;
    let full = [0, 0, 73, 311];
    let top = [0, 0, w, 74];
    let bottom = [0, 237, w, 311];
    let right = [238, 0, w, 311];
    match c {
        'A' => (w, vec![full, right, top, [0, 150, w, 231]]),
        'I' => (73, vec![full]),
        'F' => (w, vec![full, top, [0, 119, w, 164]]),
        'O' => (w, vec![full, right, top, bottom]),
        'G' => (w, vec![full, top, bottom, [238, 150, w, 311], [155, 150, w, 224]]),
        'P' => (w, vec![full, top, [238, 0, w, 231], [0, 150, w, 231]]),
        'U' => (w, vec![full, right, bottom]),
        'S' => (w, vec![top, [0, 0, 73, 193], [0, 119, w, 193], [238, 119, w, 311], bottom]),
        _ => (w, vec![]),
    }
}

fn close(a: Rgba<u8>, b: [u8; 3], tol: i32) -> bool {
    (0..3).all(|k| (a[k] as i32 - b[k] as i32).abs() <= tol)
}

/// Nouvelle icône à partir du modèle WAV : fond recoloré, texte effacé puis redessiné.
fn draw(template: &RgbaImage, word: &str, color: [u8; 3]) -> RgbaImage {
    let mut img = template.clone();
    let (w, h) = img.dimensions();
    let s = w as f32 / 1932.0;
    let bg = {
        let p = template.get_pixel(w / 2, h / 6);
        [p[0], p[1], p[2]]
    };
    // 1. Fond : chaque pixel de la couleur du modèle prend la nouvelle couleur (même transparence).
    for p in img.pixels_mut() {
        if close(*p, bg, 40) {
            *p = Rgba([color[0], color[1], color[2], p[3]]);
        }
    }
    // 2. Effacer le texte du modèle (bande du milieu, à l'intérieur de l'octogone).
    let (y0, y1) = ((800.0 * s) as u32, (1190.0 * s) as u32);
    for y in y0..y1 {
        for x in (200.0 * s) as u32..(1732.0 * s) as u32 {
            img.put_pixel(x, y, Rgba([color[0], color[1], color[2], 255]));
        }
    }
    // 3. Écrire le nouveau mot, centré, avec l'espacement des modèles (47).
    let glyphs: Vec<_> = word.chars().map(glyph).collect();
    let total: i32 = glyphs.iter().map(|g| g.0).sum::<i32>() + 47 * (glyphs.len() as i32 - 1);
    let mut x0 = 966 - total / 2;
    for (gw, rects) in glyphs {
        for r in rects {
            let (ax, ay, bx, by) = (((x0 + r[0]) as f32 * s).round() as u32, ((840 + r[1]) as f32 * s).round() as u32, ((x0 + r[2]) as f32 * s).round() as u32, ((840 + r[3]) as f32 * s).round() as u32);
            for y in ay..by {
                for x in ax..bx {
                    img.put_pixel(x, y, Rgba([255, 255, 255, 255]));
                }
            }
        }
        x0 += gw + 47;
    }
    img
}

fn save(name: &str, img: &RgbaImage) {
    let dir = Path::new(DIR);
    let preview = image::imageops::resize(img, 256, 256, FilterType::Lanczos3);
    preview.save(dir.join(format!("{name}.png"))).unwrap();
    let frames: Vec<IcoFrame> = SIZES
        .iter()
        .map(|&n| {
            let r = image::imageops::resize(img, n, n, FilterType::Lanczos3);
            IcoFrame::as_png(r.as_raw(), n, n, ExtendedColorType::Rgba8).unwrap()
        })
        .collect();
    let f = std::fs::File::create(dir.join(format!("{name}.ico"))).unwrap();
    IcoEncoder::new(f).encode_images(&frames).unwrap();
    println!("{name} : fait");
}

fn main() {
    let src = Path::new(DIR).join("source");
    let load = |n: &str| image::open(src.join(format!("{n}.png"))).unwrap().to_rgba8();
    for n in ["flac", "mp3", "wav", "m4a"] {
        save(n, &load(n));
    }
    let wav = load("wav");
    save("aiff", &draw(&wav, "AIFF", [0xA5, 0x7C, 0xF5]));
    save("ogg", &draw(&wav, "OGG", [0xF5, 0x7B, 0xC0]));
    save("opus", &draw(&wav, "OPUS", [0x5B, 0x8D, 0xF5]));
}
