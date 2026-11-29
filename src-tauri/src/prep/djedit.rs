//! Aides du DJ edit (phase 8) : lecture d'un passage, raccords de boucle sans clic. Le DJ edit
//! lui-même est un arrangement d'extraits (voir `arrange`).

use crate::audio::decode::Decoder;

/// Longueur du fondu aux raccords (trames).
pub const XFADE: usize = 256;

/// Nombre exact de trames du fichier.
pub fn count_frames(dec: &mut Decoder) -> Result<u64, String> {
    let ch = dec.channels.max(1) as u64;
    let mut buf = Vec::new();
    let mut n = 0;
    while dec.next_block(&mut buf)? {
        n += buf.len() as u64 / ch;
    }
    Ok(n)
}

/// Lit `n` trames du morceau à partir de la trame `a` (zéros au-delà de la fin).
pub fn read_frames(dec: &mut Decoder, a: u64, n: usize) -> Result<Vec<f32>, String> {
    let ch = dec.channels.max(1) as usize;
    dec.seek_exact(a as f64 * 1000.0 / dec.sample_rate as f64)?;
    let mut out = Vec::with_capacity(n * ch);
    let mut buf = Vec::new();
    while out.len() < n * ch && dec.next_block(&mut buf)? {
        out.extend_from_slice(&buf[..buf.len().min(n * ch - out.len())]);
    }
    out.resize(n * ch, 0.0);
    Ok(out)
}
