//! DJ edit (phase 8) : intro et / ou outro allongées en répétant un passage choisi par
//! l'utilisateur (sélection libre ou calée sur les mesures), avec en option une boucle de
//! batterie prise sur un autre passage (pistes séparées), seule ou ajoutée par-dessus. Le
//! résultat est un nouveau WAV 24 bits « … (DJ Edit).wav » ; l'original n'est jamais modifié.
//!
//! Le morceau devient : [début → 1er temps] [ajout d'intro] [1er temps → fin de la musique]
//! [ajout d'outro] [suite → fin]. Chaque ajout est calculé en mémoire : la boucle principale
//! répétée N fois, la batterie répétée sur la même durée et mélangée avec son propre volume.
//! Aux raccords qui ne se suivent pas, un fondu enchaîné très court (≈ 6 ms, à puissance
//! constante) évite tout clic.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::structure::Structure;
use crate::audio::decode::Decoder;
use crate::remaster::engine::Wav24;

/// Longueur du fondu aux raccords (trames).
pub const XFADE: usize = 256;
/// Passage le plus court accepté (secondes).
const MIN_ZONE_S: f64 = 0.25;

/// Passage du morceau (millisecondes, précision libre).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Zone {
    pub start_ms: f64,
    pub end_ms: f64,
}

/// Ajout au début ou à la fin du morceau.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PartPlan {
    /// Nombre de répétitions (0 = pas d'ajout).
    pub reps: u32,
    /// Boucle principale (son complet).
    pub main: Option<Zone>,
    /// Boucle de batterie (pistes séparées), seule ou par-dessus la boucle principale.
    pub drums: Option<Zone>,
    /// Volume de la batterie ajoutée (dB).
    pub drums_gain_db: f64,
}

impl Default for PartPlan {
    fn default() -> Self {
        PartPlan { reps: 0, main: None, drums: None, drums_gain_db: 0.0 }
    }
}

impl PartPlan {
    pub fn active(&self) -> bool {
        self.reps > 0 && (self.main.is_some() || self.drums.is_some())
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct EditPlan {
    pub intro: PartPlan,
    pub outro: PartPlan,
    /// Où la musique reprend après l'ajout d'intro (ms) ; par défaut le premier temps.
    /// Ce qui précède dans l'original est alors retiré.
    pub resume_ms: Option<f64>,
    /// Où commence l'ajout d'outro (ms) ; par défaut la fin de la dernière mesure. La suite de
    /// l'original est alors retirée et le morceau se termine par un court fondu.
    pub outro_at_ms: Option<f64>,
}

/// Durée du fondu de fin quand le morceau est coupé (trames à 44,1 kHz ≈ 30 ms).
const END_FADE_MS: f64 = 30.0;

/// Fondu vers le silence sur les `n` dernières trames de `v` (avant `skip` trames de suite).
fn fade_end(v: &mut [f32], ch: usize, n: usize, skip: usize) {
    let frames = v.len() / ch;
    let end = frames.saturating_sub(skip);
    let start = end.saturating_sub(n);
    for i in start..end {
        let g = (end - i) as f32 / n.max(1) as f32;
        for c in 0..ch {
            v[i * ch + c] *= g;
        }
    }
    for x in v[end * ch..].iter_mut() {
        *x = 0.0;
    }
}

/// Passage en trames, vérifié dans le morceau.
pub fn zone_frames(z: &Zone, rate: u32, total: u64) -> Result<(u64, u64), String> {
    let r = rate as f64 / 1000.0;
    let a = (z.start_ms.max(0.0) * r).round() as u64;
    let b = ((z.end_ms * r).round() as u64).min(total);
    if b <= a || ((b - a) as f64) < MIN_ZONE_S * rate as f64 {
        return Err("court".into());
    }
    Ok((a, b))
}

/// Points d'insertion : premier temps (ajout d'intro) et fin de la musique (ajout d'outro),
/// celle-ci calée sur la dernière mesure complète quand la grille est nette.
pub fn anchors(st: &Structure, rate: u32, total: u64) -> (u64, u64) {
    let r = rate as f64 / 1000.0;
    let first = ((st.first_beat_ms * r).round() as u64).min(total);
    let music_end = (((st.duration_ms - st.tail_silence_ms) * r) as u64).clamp(first, total);
    if st.confidence >= 0.15 {
        let bar = st.bar_ms() * r;
        let full = ((music_end - first) as f64 / bar).floor();
        if full >= 1.0 {
            return (first, first + (full * bar).round() as u64);
        }
    }
    (first, music_end)
}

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

/// Mélange à puissance constante : le début de `block` (trames `pos..`) remplace peu à peu
/// la suite `tail` de la plage précédente.
fn crossfade(tail: &[f32], block: &mut [f32], pos: usize, ch: usize) {
    let frames = block.len() / ch;
    for j in 0..frames {
        let k = pos + j;
        if k >= XFADE {
            break;
        }
        let x = (k as f32 + 0.5) / XFADE as f32 * std::f32::consts::FRAC_PI_2;
        for c in 0..ch {
            let old = tail.get(k * ch + c).copied().unwrap_or(0.0);
            block[j * ch + c] = old * x.cos() + block[j * ch + c] * x.sin();
        }
    }
}

/// Passage répété pour couvrir `frames` trames (raccords en fondu), suivi de XFADE trames de
/// suite. `region` : le passage suivi de XFADE trames de suite.
pub fn repeat_to(region: &[f32], ch: usize, frames: usize) -> Vec<f32> {
    let lp = (region.len() / ch).saturating_sub(XFADE).max(1);
    let mut out = Vec::with_capacity((frames + XFADE) * ch);
    let mut r = 0;
    while out.len() < frames * ch {
        let mut block = region[..lp * ch].to_vec();
        if r > 0 {
            crossfade(&region[lp * ch..], &mut block, 0, ch);
        }
        let room = frames * ch - out.len();
        out.extend_from_slice(&block[..block.len().min(room)]);
        r += 1;
    }
    // Suite après la dernière trame : celle du passage (si la dernière répétition est complète).
    let done_in_rep = frames - (r - 1) * lp;
    let tail_from = done_in_rep.min(lp + XFADE);
    for k in 0..XFADE {
        for c in 0..ch {
            out.push(region.get((tail_from + k) * ch + c).copied().unwrap_or(0.0));
        }
    }
    out
}

/// Écoute en boucle : le passage répété `times` fois avec les mêmes raccords qu'à l'export.
pub fn loop_audio(region: &[f32], ch: usize, times: usize) -> Vec<f32> {
    let lp = region.len() / ch - XFADE;
    let mut v = repeat_to(region, ch, lp * times);
    v.truncate(lp * times * ch);
    v
}

/// Limite douce (au-delà de 0,9 seulement) : le mélange boucle + batterie ne sature pas.
fn soft(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.9 {
        x
    } else {
        x.signum() * (0.9 + 0.1 * ((a - 0.9) / 0.1).tanh())
    }
}

/// Ajout calculé en mémoire (trames entrelacées, XFADE trames de suite à la fin).
/// `main` / `drums` : passages suivis de XFADE trames de suite.
pub fn build_extension(main: Option<&[f32]>, drums: Option<&[f32]>, reps: u32, gain_db: f64, ch: usize) -> Vec<f32> {
    let g = 10f32.powf(gain_db as f32 / 20.0);
    let reps = reps.max(1) as usize;
    match (main, drums) {
        (Some(m), None) => repeat_to(m, ch, (m.len() / ch - XFADE) * reps),
        (None, Some(d)) => repeat_to(d, ch, (d.len() / ch - XFADE) * reps).into_iter().map(|x| soft(x * g)).collect(),
        (Some(m), Some(d)) => {
            let frames = (m.len() / ch - XFADE) * reps;
            let mut base = repeat_to(m, ch, frames);
            let layer = repeat_to(d, ch, frames);
            for (b, l) in base.iter_mut().zip(layer.iter()) {
                *b = soft(*b + *l * g);
            }
            base
        }
        (None, None) => vec![0.0; XFADE * ch],
    }
}

/// Morceaux de l'edit : plage du morceau, ou ajout en mémoire (indice).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Piece {
    Track(u64, u64),
    Mem(usize),
}

/// Assemble les morceaux et les donne à `sink` (blocs entrelacés). Renvoie les trames écrites.
fn assemble(dec: &mut Decoder, pieces: &[Piece], mems: &[Vec<f32>], mut sink: impl FnMut(&[f32]) -> Result<(), String>) -> Result<u64, String> {
    let ch = dec.channels.max(1) as usize;
    let rate = dec.sample_rate as f64;
    let mut tail: Option<Vec<f32>> = None;
    let mut written = 0u64;
    let mut buf = Vec::new();
    for (i, piece) in pieces.iter().copied().enumerate() {
        // Raccord discontinu avec la suite : on garde XFADE trames de suite pour le fondu.
        let jump = match (piece, pieces.get(i + 1)) {
            (Piece::Track(_, b), Some(Piece::Track(a2, _))) => *a2 != b,
            (_, Some(_)) => true,
            (_, None) => false,
        };
        let mut seg_tail: Vec<f32> = Vec::new();
        match piece {
            Piece::Mem(k) => {
                let mem = &mems[k];
                let len = mem.len() / ch - XFADE;
                let mut block = mem.clone();
                if let Some(t) = &tail {
                    crossfade(t, &mut block, 0, ch);
                }
                sink(&block[..len * ch])?;
                seg_tail.extend_from_slice(&block[len * ch..]);
                written += len as u64;
            }
            Piece::Track(a, b) => {
                let len = (b - a) as usize;
                let want = len + if jump { XFADE } else { 0 };
                dec.seek_exact(a as f64 * 1000.0 / rate)?;
                let mut pos = 0usize;
                while pos < want {
                    if !dec.next_block(&mut buf)? {
                        break;
                    }
                    let take = (buf.len() / ch).min(want - pos);
                    let chunk = &mut buf[..take * ch];
                    if let Some(t) = &tail {
                        if pos < XFADE {
                            crossfade(t, chunk, pos, ch);
                        }
                    }
                    let in_range = len.saturating_sub(pos).min(take);
                    sink(&chunk[..in_range * ch])?;
                    written += in_range as u64;
                    if take > in_range {
                        seg_tail.extend_from_slice(&chunk[in_range * ch..]);
                    }
                    pos += take;
                }
                let short = len.saturating_sub(pos.min(len));
                if short > 0 {
                    sink(&vec![0.0; short * ch])?;
                    written += short as u64;
                }
            }
        }
        tail = if jump { Some(seg_tail) } else { None };
    }
    Ok(written)
}

/// Source des passages : son du morceau, ou batterie (pistes séparées).
pub trait ZoneAudio {
    /// `n` trames à partir de `a`, suivies de XFADE trames de suite, au format du morceau.
    fn get(&mut self, a: u64, n: u64, drums: bool) -> Result<Vec<f32>, String>;
}

/// Ajout d'une partie (intro ou outro), en mémoire.
pub fn part_audio(part: &PartPlan, rate: u32, total: u64, ch: usize, za: &mut dyn ZoneAudio) -> Result<Vec<f32>, String> {
    let main = match &part.main {
        Some(z) => {
            let (a, b) = zone_frames(z, rate, total)?;
            Some(za.get(a, b - a, false)?)
        }
        None => None,
    };
    let drums = match &part.drums {
        Some(z) => {
            let (a, b) = zone_frames(z, rate, total)?;
            Some(za.get(a, b - a, true)?)
        }
        None => None,
    };
    Ok(build_extension(main.as_deref(), drums.as_deref(), part.reps, part.drums_gain_db, ch))
}

/// Écrit le DJ edit de `src` dans `dst` (WAV 24 bits). Renvoie (durée en ms, position en ms
/// de l'ajout d'outro dans le résultat).
pub fn render(src: &Path, dst: &Path, st: &Structure, plan: &EditPlan, za: &mut dyn ZoneAudio) -> Result<(f64, f64), String> {
    let mut dec = Decoder::open(src)?;
    let (rate, ch) = (dec.sample_rate, dec.channels.max(1));
    let total = count_frames(&mut dec)?;
    let (mut first, mut end) = anchors(st, rate, total);
    let r = rate as f64 / 1000.0;
    // Points choisis par l'utilisateur.
    let resume = plan.resume_ms.map(|ms| ((ms.max(0.0) * r).round() as u64).min(total));
    let cut = plan.outro_at_ms.map(|ms| ((ms.max(0.0) * r).round() as u64).min(total));
    if let Some(a) = resume {
        first = a;
    }
    if let Some(b) = cut {
        end = b;
    }
    if end <= first + (rate as u64 / 4) {
        return Err("points".into());
    }
    let mut mems = Vec::new();
    let mut pieces = if resume.is_some() { Vec::new() } else { vec![Piece::Track(0, first)] };
    let mut intro_len = 0u64;
    if plan.intro.active() {
        let m = part_audio(&plan.intro, rate, total, ch as usize, za)?;
        intro_len = (m.len() / ch as usize - XFADE) as u64;
        mems.push(m);
        pieces.push(Piece::Mem(mems.len() - 1));
    }
    pieces.push(Piece::Track(first, end));
    if plan.outro.active() {
        mems.push(part_audio(&plan.outro, rate, total, ch as usize, za)?);
        pieces.push(Piece::Mem(mems.len() - 1));
    }
    if cut.is_none() {
        pieces.push(Piece::Track(end, total.max(end)));
    }
    pieces.retain(|p| !matches!(p, Piece::Track(a, b) if b <= a));
    // Morceau coupé : court fondu sur la fin, pour ne pas finir sur un clic.
    if cut.is_some() {
        let n = (END_FADE_MS * r) as usize;
        let chs = ch as usize;
        match pieces.last().copied() {
            Some(Piece::Mem(k)) => fade_end(&mut mems[k], chs, n, XFADE),
            Some(Piece::Track(a, b)) if (b - a) as usize > n => {
                let mut tail = read_frames(&mut dec, b - n as u64, n + XFADE)?;
                fade_end(&mut tail, chs, n, XFADE);
                pieces.pop();
                pieces.push(Piece::Track(a, b - n as u64));
                mems.push(tail);
                pieces.push(Piece::Mem(mems.len() - 1));
            }
            _ => {}
        }
    }
    let mut w = Wav24::create(dst, rate, ch).map_err(|e| e.to_string())?;
    let written = assemble(&mut dec, &pieces, &mems, |b| w.write(b).map_err(|e| e.to_string()))?;
    w.finish().map_err(|e| e.to_string())?;
    let ms = |f: u64| f as f64 * 1000.0 / rate as f64;
    // Position de l'ajout d'outro dans le résultat.
    let lead = if resume.is_some() { 0 } else { first };
    Ok((ms(written), ms(lead + intro_len + (end - first))))
}

/// Passages lus dans le fichier ; la batterie est demandée à `drums`.
pub struct FileZones<'a, F: FnMut(u64, u64) -> Result<Vec<f32>, String> + ?Sized> {
    pub dec: Decoder,
    pub drums: &'a mut F,
}

impl<F: FnMut(u64, u64) -> Result<Vec<f32>, String> + ?Sized> ZoneAudio for FileZones<'_, F> {
    fn get(&mut self, a: u64, n: u64, drums: bool) -> Result<Vec<f32>, String> {
        if drums {
            (self.drums)(a, n)
        } else {
            read_frames(&mut self.dec, a, n as usize + XFADE)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_left(p: &Path) -> Vec<f32> {
        let mut d = Decoder::open(p).unwrap();
        let (mut all, mut buf) = (Vec::new(), Vec::new());
        while d.next_block(&mut buf).unwrap() {
            all.extend(buf.iter().step_by(2));
        }
        all
    }

    fn setup() -> (tempfile::TempDir, std::path::PathBuf, Vec<i16>, Structure) {
        let dir = tempfile::tempdir().unwrap();
        let samples = crate::prep::structure::tests::club_track();
        let src = crate::testdata::write(dir.path(), "club.wav", &crate::testdata::wav_from_samples(&samples));
        let st = crate::prep::structure::analyze(&src, Some(128.0)).unwrap();
        (dir, src, samples, st)
    }

    fn zones(src: &Path) -> FileZones<'static, impl FnMut(u64, u64) -> Result<Vec<f32>, String>> {
        let f = Box::leak(Box::new(|_: u64, _: u64| -> Result<Vec<f32>, String> { unreachable!() }));
        FileZones { dec: Decoder::open(src).unwrap(), drums: f }
    }

    #[test]
    fn intro_et_outro_allongees_sans_raccord_audible() {
        let (dir, src, samples, st) = setup();
        let bar = st.bar_ms();
        let f = st.first_beat_ms;
        let total_ms = samples.len() as f64 / 2.0 / 44.1;
        let plan = EditPlan {
            intro: PartPlan { reps: 2, main: Some(Zone { start_ms: f, end_ms: f + 8.0 * bar }), ..Default::default() },
            outro: PartPlan { reps: 1, main: Some(Zone { start_ms: f + 56.0 * bar, end_ms: f + 64.0 * bar - 300.0 }), ..Default::default() },
            ..Default::default()
        };
        let dst = dir.path().join("edit.wav");
        let (ms, _) = render(&src, &dst, &st, &plan, &mut zones(&src)).unwrap();
        let added = 16.0 * bar + (8.0 * bar - 300.0);
        assert!((ms - (total_ms + added)).abs() < 1.0, "{ms} {}", total_ms + added);
        // Pas de saut brutal (clic) plus grand que ceux du son d'origine.
        let all = decode_left(&dst);
        let orig: Vec<f32> = samples.iter().step_by(2).map(|v| *v as f32 / 32768.0).collect();
        let max_step = |v: &[f32]| v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(max_step(&all) <= max_step(&orig) * 1.05 + 1e-3, "{} {}", max_step(&all), max_step(&orig));
        // Après l'ajout d'intro, le morceau reprend exactement.
        let first = (f * 44.1).round() as usize;
        let lp = (8.0 * bar * 44.1).round() as usize;
        assert!((all[first + 2 * lp + 1000] - orig[first + 1000]).abs() < 1e-3);
        assert_eq!(std::fs::read(&src).unwrap(), crate::testdata::wav_from_samples(&samples));
    }

    #[test]
    fn passage_libre_et_batterie_superposee() {
        let (dir, src, samples, st) = setup();
        let bar = st.bar_ms();
        let f = st.first_beat_ms;
        // Passage libre (pas calé sur une mesure) pris dans le drop.
        let main = Zone { start_ms: f + 16.0 * bar + 123.4, end_ms: f + 18.0 * bar + 50.0 };
        let plan = EditPlan { intro: PartPlan { reps: 1, main: Some(main), ..Default::default() }, ..Default::default() };
        let dst = dir.path().join("edit.wav");
        render(&src, &dst, &st, &plan, &mut zones(&src)).unwrap();
        let all = decode_left(&dst);
        let orig: Vec<f32> = samples.iter().step_by(2).map(|v| *v as f32 / 32768.0).collect();
        let first = (f * 44.1).round() as usize;
        let a = (main.start_ms * 44.1).round() as usize;
        assert!((all[first + 3000] - orig[a + 3000]).abs() < 1e-3, "le passage exact est repris");
        // Batterie d'un autre passage, ajoutée par-dessus (−6 dB) : boucle + batterie.
        let drums_zone = Zone { start_ms: f + 40.0 * bar, end_ms: f + 41.0 * bar };
        let plan = EditPlan { intro: PartPlan { reps: 1, main: Some(main), drums: Some(drums_zone), drums_gain_db: -6.0 }, ..Default::default() };
        let mut asked = None;
        let mut drums = |a: u64, n: u64| -> Result<Vec<f32>, String> {
            asked = Some((a, n));
            Ok(vec![0.2; (n as usize + XFADE) * 2])
        };
        let mut z = FileZones { dec: Decoder::open(&src).unwrap(), drums: &mut drums };
        let dst2 = dir.path().join("edit2.wav");
        render(&src, &dst2, &st, &plan, &mut z).unwrap();
        let (da, _) = zone_frames(&drums_zone, 44_100, u64::MAX).unwrap();
        assert_eq!(asked.map(|x| x.0), Some(da));
        let all2 = decode_left(&dst2);
        let want = orig[a + 3000] + 0.2 * 10f32.powf(-6.0 / 20.0);
        assert!((all2[first + 3000] - soft(want)).abs() < 2e-3, "{} {}", all2[first + 3000], want);
    }

    #[test]
    fn reprise_et_debut_d_outro_choisis() {
        let (dir, src, samples, st) = setup();
        let bar = st.bar_ms();
        let f = st.first_beat_ms;
        let main = Zone { start_ms: f, end_ms: f + 4.0 * bar };
        // Reprise au début du drop (mesure 16), outro coupé à la mesure 48 et bouclé.
        let plan = EditPlan {
            intro: PartPlan { reps: 1, main: Some(main), ..Default::default() },
            outro: PartPlan { reps: 1, main: Some(Zone { start_ms: f + 44.0 * bar, end_ms: f + 48.0 * bar }), ..Default::default() },
            resume_ms: Some(f + 16.0 * bar),
            outro_at_ms: Some(f + 48.0 * bar),
        };
        let dst = dir.path().join("edit.wav");
        let (ms, outro_at) = render(&src, &dst, &st, &plan, &mut zones(&src)).unwrap();
        // 4 mesures d'intro + mesures 16 à 48 + 4 mesures d'outro.
        assert!((ms - 40.0 * bar).abs() < 1.0, "{ms} {}", 40.0 * bar);
        assert!((outro_at - 36.0 * bar).abs() < 1.0);
        let all = decode_left(&dst);
        let orig: Vec<f32> = samples.iter().step_by(2).map(|v| *v as f32 / 32768.0).collect();
        let lp = (4.0 * bar * 44.1).round() as usize;
        let resume = ((f + 16.0 * bar) * 44.1).round() as usize;
        assert!((all[lp + 2000] - orig[resume + 2000]).abs() < 1e-3, "la musique reprend au drop");
        // Fin en fondu : le dernier échantillon est (presque) silencieux.
        assert!(all.last().unwrap().abs() < 1e-3);
        // Reprise après la coupe : refusé.
        let bad = EditPlan { resume_ms: Some(f + 50.0 * bar), outro_at_ms: Some(f + 48.0 * bar), ..Default::default() };
        assert!(render(&src, &dir.path().join("x.wav"), &st, &bad, &mut zones(&src)).is_err());
    }

    #[test]
    fn ecoute_en_boucle_sans_clic() {
        let region: Vec<f32> = (0..(1000 + XFADE)).flat_map(|i| { let v = (i as f32 * 0.01).sin(); [v, v] }).collect();
        let out = loop_audio(&region, 2, 3);
        assert_eq!(out.len(), 1000 * 2 * 3);
        let step = out.chunks(2).map(|f| f[0]).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(step < 0.05, "{step}");
        // Passage trop court refusé.
        assert!(zone_frames(&Zone { start_ms: 1000.0, end_ms: 1100.0 }, 44_100, 1_000_000).is_err());
    }
}
