//! DJ edit (phase 8) : intro et / ou outro allongées en répétant une boucle de mesures,
//! calée sur la grille du morceau. La boucle est prise où l'utilisateur la choisit (par défaut
//! le début de l'intro et la fin de l'outro), dans le son complet ou dans la batterie seule
//! (pistes séparées). Le résultat est un nouveau WAV 24 bits « … (DJ Edit).wav » ; l'original
//! n'est jamais modifié.
//!
//! Le morceau est décrit comme une suite de plages :
//! [début → 1er temps] [boucle d'intro × N] [1er temps → fin de la musique gardée]
//! [boucle d'outro × N] [suite → fin]. Aux raccords qui ne se suivent pas, un fondu enchaîné
//! très court (≈ 6 ms, à puissance constante) évite tout clic.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::structure::Structure;
use crate::audio::decode::Decoder;
use crate::remaster::engine::Wav24;

/// Longueur du fondu aux raccords (trames).
pub const XFADE: usize = 256;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct EditPlan {
    /// Mesures ajoutées avant l'intro (0 = rien).
    pub intro_bars: u32,
    /// Mesures ajoutées après l'outro (0 = rien).
    pub outro_bars: u32,
    /// Longueur de la boucle répétée (4, 8 ou 16 mesures).
    pub loop_bars: u32,
    /// Début de la boucle d'intro (ms, ramené à la mesure la plus proche) ; par défaut le
    /// premier temps du morceau.
    pub intro_from_ms: Option<f64>,
    /// Début de la boucle d'outro ; par défaut les dernières mesures du morceau.
    pub outro_from_ms: Option<f64>,
    /// Boucle faite de la batterie seule (pistes séparées).
    pub intro_drums: bool,
    pub outro_drums: bool,
}

impl Default for EditPlan {
    fn default() -> Self {
        EditPlan { intro_bars: 0, outro_bars: 0, loop_bars: 8, intro_from_ms: None, outro_from_ms: None, intro_drums: false, outro_drums: false }
    }
}

/// Repères d'un DJ edit, en trames du morceau.
#[derive(Debug, Clone, Copy)]
pub struct Points {
    pub first: u64,
    /// Fin de la dernière mesure complète de la musique.
    pub end: u64,
    /// Longueur de la boucle.
    pub lp: u64,
    pub intro_from: u64,
    pub outro_from: u64,
    pub bar: f64,
}

/// Calcule les repères (boucles ramenées sur la grille, dans le morceau).
pub fn points(st: &Structure, rate: u32, total: u64, plan: &EditPlan) -> Result<Points, String> {
    let r = rate as f64 / 1000.0;
    let bar = st.bar_ms() * r;
    let lb = plan.loop_bars.clamp(1, 32) as f64;
    let first = (st.first_beat_ms * r).round() as u64;
    let lp = (lb * bar).round() as u64;
    if plan.intro_bars % plan.loop_bars.max(1) != 0 || plan.outro_bars % plan.loop_bars.max(1) != 0 {
        return Err("boucle".into());
    }
    let music_end = (((st.duration_ms - st.tail_silence_ms) * r) as u64).min(total);
    let full_bars = ((music_end.saturating_sub(first)) as f64 / bar).floor();
    let end = first + (full_bars * bar).round() as u64;
    if first + lp > end {
        return Err("court".into());
    }
    // Début d'une boucle : mesure la plus proche, et la boucle entière dans la musique.
    let snap = |ms: Option<f64>, default: u64| -> u64 {
        match ms {
            Some(ms) => {
                let k = ((ms * r - first as f64) / bar).round().max(0.0);
                let a = first + (k * bar).round() as u64;
                a.min(end - lp)
            }
            None => default,
        }
    };
    Ok(Points { first, end, lp, intro_from: snap(plan.intro_from_ms, first), outro_from: snap(plan.outro_from_ms, end - lp), bar })
}

/// Origine d'une plage : le morceau, ou une boucle de batterie gardée en mémoire.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Src {
    Track,
    IntroDrums,
    OutroDrums,
}

/// Plages à mettre bout à bout : (origine, début, fin) en trames de cette origine.
pub fn ranges(p: &Points, total: u64, plan: &EditPlan) -> Vec<(Src, u64, u64)> {
    let mut out = Vec::new();
    let mut push = |s: Src, a: u64, b: u64| {
        if b > a {
            out.push((s, a, b));
        }
    };
    push(Src::Track, 0, p.first);
    for _ in 0..(plan.intro_bars / plan.loop_bars.max(1)) {
        if plan.intro_drums {
            push(Src::IntroDrums, 0, p.lp);
        } else {
            push(Src::Track, p.intro_from, p.intro_from + p.lp);
        }
    }
    push(Src::Track, p.first, p.end);
    for _ in 0..(plan.outro_bars / plan.loop_bars.max(1)) {
        if plan.outro_drums {
            push(Src::OutroDrums, 0, p.lp);
        } else {
            push(Src::Track, p.outro_from, p.outro_from + p.lp);
        }
    }
    push(Src::Track, p.end, total.max(p.end));
    out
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

/// Assemble les plages et les donne à `sink` (blocs entrelacés). `drums` : boucles de
/// batterie (longueur de boucle + XFADE trames), au format du morceau.
pub fn assemble(
    dec: &mut Decoder,
    plan_r: &[(Src, u64, u64)],
    intro_drums: Option<&[f32]>,
    outro_drums: Option<&[f32]>,
    mut sink: impl FnMut(&[f32]) -> Result<(), String>,
) -> Result<u64, String> {
    let ch = dec.channels.max(1) as usize;
    let rate = dec.sample_rate as f64;
    let mut tail: Option<Vec<f32>> = None;
    let mut written = 0u64;
    let mut buf = Vec::new();
    for (i, (src, a, b)) in plan_r.iter().copied().enumerate() {
        let next = plan_r.get(i + 1);
        let jump = next.map(|n| n.0 != src || n.1 != b).unwrap_or(false);
        let len = (b - a) as usize;
        let want = len + if jump { XFADE } else { 0 };
        let mut seg_tail: Vec<f32> = Vec::new();
        match src {
            Src::IntroDrums | Src::OutroDrums => {
                let mem = if src == Src::IntroDrums { intro_drums } else { outro_drums }.ok_or("batterie absente")?;
                let mut block: Vec<f32> = (0..want * ch).map(|k| mem.get(a as usize * ch + k).copied().unwrap_or(0.0)).collect();
                if let Some(t) = &tail {
                    crossfade(t, &mut block, 0, ch);
                }
                sink(&block[..len * ch])?;
                seg_tail.extend_from_slice(&block[len * ch..]);
                written += len as u64;
            }
            Src::Track => {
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
                // Plage plus courte que prévu (fin de fichier) : complétée de silence.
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

/// Écrit le DJ edit de `src` dans `dst` (WAV 24 bits). `drums(début, longueur)` fournit la
/// boucle de batterie (en trames du morceau) quand elle est demandée. Renvoie la durée (ms).
pub fn render(
    src: &Path,
    dst: &Path,
    st: &Structure,
    plan: &EditPlan,
    mut drums: impl FnMut(u64, u64) -> Result<Vec<f32>, String>,
) -> Result<f64, String> {
    let mut dec = Decoder::open(src)?;
    let (rate, ch) = (dec.sample_rate, dec.channels.max(1));
    let total = count_frames(&mut dec)?;
    let p = points(st, rate, total, plan)?;
    let plan_r = ranges(&p, total, plan);
    let id = if plan.intro_drums && plan.intro_bars > 0 { Some(drums(p.intro_from, p.lp)?) } else { None };
    let od = if plan.outro_drums && plan.outro_bars > 0 { Some(drums(p.outro_from, p.lp)?) } else { None };
    let mut w = Wav24::create(dst, rate, ch).map_err(|e| e.to_string())?;
    let written = assemble(&mut dec, &plan_r, id.as_deref(), od.as_deref(), |b| w.write(b).map_err(|e| e.to_string()))?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(written as f64 * 1000.0 / rate as f64)
}

/// Boucle pour l'écoute : la zone répétée `times` fois, avec les mêmes raccords qu'à l'export.
/// `region` : trames de la boucle suivies de XFADE trames de suite.
pub fn loop_audio(region: &[f32], ch: usize, times: usize) -> Vec<f32> {
    let lp = region.len() / ch - XFADE;
    let mut out = Vec::with_capacity(lp * ch * times);
    for r in 0..times {
        let mut block = region[..lp * ch].to_vec();
        if r > 0 {
            crossfade(&region[lp * ch..], &mut block, 0, ch);
        }
        out.extend_from_slice(&block);
    }
    out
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

    #[test]
    fn intro_et_outro_allongees_sans_raccord_audible() {
        let dir = tempfile::tempdir().unwrap();
        let samples = crate::prep::structure::tests::club_track();
        let src = crate::testdata::write(dir.path(), "club.wav", &crate::testdata::wav_from_samples(&samples));
        let st = crate::prep::structure::analyze(&src, Some(128.0)).unwrap();
        let plan = EditPlan { intro_bars: 16, outro_bars: 8, loop_bars: 8, ..Default::default() };
        let dst = dir.path().join("edit.wav");
        let ms = render(&src, &dst, &st, &plan, |_, _| unreachable!()).unwrap();
        // Durée : l'original + 24 mesures.
        let orig_ms = samples.len() as f64 / 2.0 / 44.1;
        assert!((ms - (orig_ms + 24.0 * st.bar_ms())).abs() < 1.0, "{ms} {orig_ms}");
        // Pas de saut brutal (clic) plus grand que ceux du son d'origine.
        let all = decode_left(&dst);
        let orig: Vec<f32> = samples.iter().step_by(2).map(|v| *v as f32 / 32768.0).collect();
        let max_step = |v: &[f32]| v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(max_step(&all) <= max_step(&orig) * 1.05 + 1e-3, "{} {}", max_step(&all), max_step(&orig));
        // Après les boucles d'intro, le morceau reprend exactement.
        let first = (st.first_beat_ms * 44.1).round() as usize;
        let lp = (8.0 * st.bar_ms() * 44.1).round() as usize;
        assert!((all[first + 2 * lp + 1000] - orig[first + 1000]).abs() < 1e-3);
        // L'original n'a pas bougé.
        assert_eq!(std::fs::read(&src).unwrap(), crate::testdata::wav_from_samples(&samples));
    }

    #[test]
    fn boucle_choisie_ramenee_sur_la_grille_et_batterie() {
        let dir = tempfile::tempdir().unwrap();
        let samples = crate::prep::structure::tests::club_track();
        let src = crate::testdata::write(dir.path(), "club.wav", &crate::testdata::wav_from_samples(&samples));
        let st = crate::prep::structure::analyze(&src, Some(128.0)).unwrap();
        let bar = st.bar_ms();
        // Boucle d'intro prise dans le premier drop (mesure 16), demandée un peu à côté.
        let plan = EditPlan { intro_bars: 8, loop_bars: 8, intro_from_ms: Some(st.first_beat_ms + 16.3 * bar), ..Default::default() };
        let mut d = Decoder::open(&src).unwrap();
        let total = count_frames(&mut d).unwrap();
        let p = points(&st, 44_100, total, &plan).unwrap();
        assert_eq!(p.intro_from, p.first + (16.0 * p.bar).round() as u64, "mesure la plus proche");
        let dst = dir.path().join("edit.wav");
        render(&src, &dst, &st, &plan, |_, _| unreachable!()).unwrap();
        let all = decode_left(&dst);
        let orig: Vec<f32> = samples.iter().step_by(2).map(|v| *v as f32 / 32768.0).collect();
        // Au milieu de la boucle ajoutée : le son du drop.
        let k = p.first as usize + 3000;
        assert!((all[k] - orig[p.intro_from as usize + 3000]).abs() < 1e-3);
        // Batterie fournie (ici un signal reconnaissable) : c'est elle qui est répétée.
        let plan = EditPlan { intro_drums: true, ..plan };
        let dst2 = dir.path().join("edit2.wav");
        let mut asked = None;
        render(&src, &dst2, &st, &plan, |a, n| {
            asked = Some((a, n));
            Ok(vec![0.25; (n as usize + XFADE) * 2])
        })
        .unwrap();
        assert_eq!(asked, Some((p.intro_from, p.lp)));
        let all2 = decode_left(&dst2);
        assert!((all2[p.first as usize + 5000] - 0.25).abs() < 1e-3);
    }

    #[test]
    fn ecoute_en_boucle_sans_clic() {
        let region: Vec<f32> = (0..(1000 + XFADE)).flat_map(|i| { let v = (i as f32 * 0.01).sin(); [v, v] }).collect();
        let out = loop_audio(&region, 2, 3);
        assert_eq!(out.len(), 1000 * 2 * 3);
        let step = out.chunks(2).map(|f| f[0]).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(step < 0.05, "{step}");
    }
}
