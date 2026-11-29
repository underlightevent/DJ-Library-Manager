//! Forme d'onde : 1 000 colonnes (crête de chaque tranche, 0 à 255), calculée une fois
//! puis gardée en cache dans la base.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use super::decode::Decoder;
use crate::error::AppError;

pub const BINS: usize = 1000;

/// Calcule la forme d'onde d'un fichier (décodage complet).
pub fn compute(path: &Path) -> Result<Vec<u8>, String> {
    let mut dec = Decoder::open(path)?;
    let ch = dec.channels as usize;
    // Crête par bloc de 512 trames, puis regroupement en 1 000 colonnes.
    let mut peaks: Vec<f32> = Vec::new();
    let mut block_peak = 0f32;
    let mut in_block = 0usize;
    let mut buf = Vec::new();
    while dec.next_block(&mut buf)? {
        for frame in buf.chunks(ch) {
            let v = frame.iter().fold(0f32, |m, s| m.max(s.abs()));
            block_peak = block_peak.max(v);
            in_block += 1;
            if in_block == 512 {
                peaks.push(block_peak);
                block_peak = 0.0;
                in_block = 0;
            }
        }
    }
    if in_block > 0 {
        peaks.push(block_peak);
    }
    if peaks.is_empty() {
        return Ok(vec![0; BINS]);
    }
    let max = peaks.iter().cloned().fold(0f32, f32::max).max(1e-6);
    let mut out = Vec::with_capacity(BINS);
    for i in 0..BINS {
        let a = i * peaks.len() / BINS;
        let b = ((i + 1) * peaks.len() / BINS).max(a + 1).min(peaks.len());
        let p = peaks[a.min(peaks.len() - 1)..b].iter().cloned().fold(0f32, f32::max);
        out.push(((p / max).sqrt() * 255.0).round() as u8); // racine : les passages calmes restent visibles
    }
    Ok(out)
}

/// Colonnes par seconde de la forme d'onde en 3 bandes (une toutes les 10 ms).
pub const BANDS_PER_SEC: usize = 100;
/// Limites des bandes : graves < 200 Hz < médiums < 2 500 Hz < aigus.
const LOW_HZ: f64 = 200.0;
const HIGH_HZ: f64 = 2500.0;

/// Forme d'onde détaillée en 3 bandes (graves, médiums, aigus), pour l'affichage en
/// couleurs du DJ edit : 3 octets par colonne de 10 ms (0 à 255, échelle commune ; médiums et
/// aigus, naturellement plus faibles, sont amplifiés pour rester visibles). Lecture seule du fichier.
pub fn compute_bands(path: &Path) -> Result<Vec<u8>, String> {
    use crate::remaster::dsp::Biquad;
    let mut dec = Decoder::open(path)?;
    let ch = dec.channels.max(1) as usize;
    let rate = dec.sample_rate.max(1) as f64;
    let q = std::f64::consts::FRAC_1_SQRT_2;
    // Deux filtres à la suite pour chaque limite : séparation plus nette (24 dB par octave).
    let mut low = [Biquad::lowpass(rate, LOW_HZ, q), Biquad::lowpass(rate, LOW_HZ, q)];
    let mut mid = [
        Biquad::highpass(rate, LOW_HZ, q),
        Biquad::highpass(rate, LOW_HZ, q),
        Biquad::lowpass(rate, HIGH_HZ, q),
        Biquad::lowpass(rate, HIGH_HZ, q),
    ];
    let mut high = [Biquad::highpass(rate, HIGH_HZ, q), Biquad::highpass(rate, HIGH_HZ, q)];
    let per_col = ((rate as usize) / BANDS_PER_SEC).max(1);
    let mut cols: Vec<[f32; 3]> = Vec::new();
    let mut cur = [0f32; 3];
    let mut n = 0usize;
    let mut buf = Vec::new();
    while dec.next_block(&mut buf)? {
        for frame in buf.chunks(ch) {
            let x = frame.iter().map(|v| *v as f64).sum::<f64>() / frame.len() as f64;
            let l = low.iter_mut().fold(x, |v, f| f.process(v));
            let m = mid.iter_mut().fold(x, |v, f| f.process(v));
            let h = high.iter_mut().fold(x, |v, f| f.process(v));
            cur[0] = cur[0].max(l.abs() as f32);
            cur[1] = cur[1].max(m.abs() as f32);
            cur[2] = cur[2].max(h.abs() as f32);
            n += 1;
            if n == per_col {
                cols.push(cur);
                cur = [0.0; 3];
                n = 0;
            }
        }
    }
    if n > 0 {
        cols.push(cur);
    }
    const WEIGHT: [f32; 3] = [1.0, 1.6, 3.0];
    let max = cols.iter().flat_map(|c| (0..3).map(move |k| c[k] * WEIGHT[k])).fold(1e-6f32, f32::max);
    let mut out = Vec::with_capacity(cols.len() * 3);
    for c in &cols {
        for k in 0..3 {
            out.push(((c[k] * WEIGHT[k] / max).sqrt() * 255.0).round().min(255.0) as u8);
        }
    }
    Ok(out)
}

/// Forme d'onde en cache, si elle correspond toujours au fichier (taille et date).
pub fn cached(conn: &Connection, track_id: i64) -> Result<Option<Vec<u8>>, AppError> {
    Ok(conn
        .query_row(
            "SELECT w.data FROM waveforms w JOIN tracks t ON t.id = w.track_id
             WHERE w.track_id = ?1 AND w.size = t.size AND w.mtime = t.mtime",
            [track_id],
            |r| r.get(0),
        )
        .optional()?)
}

pub fn store(conn: &Connection, track_id: i64, data: &[u8]) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO waveforms (track_id, size, mtime, data)
         SELECT id, size, mtime, ?2 FROM tracks WHERE id = ?1
         ON CONFLICT(track_id) DO UPDATE SET size = excluded.size, mtime = excluded.mtime, data = excluded.data",
        params![track_id, data],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forme_d_onde_de_chaque_format() {
        let dir = tempfile::tempdir().unwrap();
        for p in crate::testdata::all_formats(dir.path()) {
            let w = compute(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            assert_eq!(w.len(), BINS);
            if !p.to_string_lossy().ends_with(".mp3") {
                // Le MP3 de test est du silence ; les autres contiennent une onde.
                assert!(w.iter().any(|v| *v > 100), "{}", p.display());
            }
        }
    }

    #[test]
    fn bandes_separees() {
        // 60 Hz seul : les graves dominent ; 1 kHz : les médiums ; 8 kHz : les aigus.
        let dir = tempfile::tempdir().unwrap();
        for (hz, strong) in [(60.0f64, 0usize), (1000.0, 1), (8000.0, 2)] {
            let s: Vec<i16> = (0..44_100usize)
                .flat_map(|i| {
                    let v = ((i as f64 * hz * std::f64::consts::TAU / 44_100.0).sin() * 16_000.0) as i16;
                    [v, v]
                })
                .collect();
            let p = crate::testdata::write(dir.path(), &format!("s{hz}.wav"), &crate::testdata::wav_from_samples(&s));
            let b = compute_bands(&p).unwrap();
            assert!(b.len() >= 99 * 3, "{}", b.len());
            let col = &b[150..153];
            for k in 0..3 {
                if k != strong {
                    assert!(col[strong] > col[k] * 2, "{hz} Hz : {col:?}");
                }
            }
        }
    }

    #[test]
    fn decodage_et_deplacement() {
        let dir = tempfile::tempdir().unwrap();
        let p = crate::testdata::write(dir.path(), "a.wav", &crate::testdata::wav_bytes(1));
        let mut d = Decoder::open(&p).unwrap();
        assert_eq!(d.sample_rate, 44_100);
        assert_eq!(d.channels, 2);
        assert!(d.duration_ms.unwrap() >= 490);
        d.seek_ms(250).unwrap();
        let mut buf = Vec::new();
        assert!(d.next_block(&mut buf).unwrap());
    }
}
