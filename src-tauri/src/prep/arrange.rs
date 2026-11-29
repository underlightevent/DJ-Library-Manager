//! Arrangeur du DJ edit (phase 8) : comme dans un logiciel de musique, des extraits du morceau
//! sont posés sur des pistes, à la position voulue, et mixés ensemble.
//!
//! Un extrait = un passage du morceau (son complet, ou une piste séparée : batterie,
//! instruments sans batterie, instrumental, voix), une position dans le résultat, un nombre de répétitions, un volume et
//! des fondus d'entrée / de sortie. Le résultat est la somme de tous les extraits (limite douce
//! contre la saturation). Les répétitions s'enchaînent avec un fondu enchaîné très court, comme
//! à l'écoute en boucle. L'original n'est jamais modifié.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::djedit::XFADE;
use crate::audio::decode::Decoder;
use crate::remaster::engine::Wav24;

/// Origine du son d'un extrait.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    Full,
    Drums,
    /// Basse et autres instruments (ni batterie, ni voix).
    Instruments,
    /// Tout sauf la voix (batterie comprise).
    Instrumental,
    Vocals,
}

impl Source {
    /// Pistes séparées à additionner (0 batterie, 1 basse, 2 autres, 3 voix).
    fn parts(self) -> &'static [usize] {
        match self {
            Source::Full => &[],
            Source::Drums => &[0],
            Source::Instruments => &[1, 2],
            Source::Instrumental => &[0, 1, 2],
            Source::Vocals => &[3],
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Clip {
    pub source: Source,
    /// Passage du morceau (ms).
    pub start_ms: f64,
    pub end_ms: f64,
    /// Position dans le résultat (ms).
    pub at_ms: f64,
    /// Piste (affichage seulement : toutes les pistes sont mixées).
    pub lane: u32,
    pub reps: u32,
    pub gain_db: f64,
    pub fade_in_ms: f64,
    pub fade_out_ms: f64,
    pub muted: bool,
}

impl Default for Clip {
    fn default() -> Self {
        Clip { source: Source::Full, start_ms: 0.0, end_ms: 0.0, at_ms: 0.0, lane: 0, reps: 1, gain_db: 0.0, fade_in_ms: 5.0, fade_out_ms: 5.0, muted: false }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Arrangement {
    pub clips: Vec<Clip>,
    /// BPM choisi pour l'edit (grille de la fenêtre) : écrit dans le nouveau fichier seulement,
    /// jamais dans l'original. Absent : celui de l'original.
    pub bpm: Option<f64>,
}

/// Lecture suivie d'un fichier (sans nouveau saut si on lit à la suite).
struct SeqReader {
    dec: Decoder,
    ch: usize,
    next: u64,
    pending: Vec<f32>,
}

impl SeqReader {
    fn open(p: &Path) -> Result<SeqReader, String> {
        let dec = Decoder::open(p)?;
        let ch = dec.channels.max(1) as usize;
        Ok(SeqReader { dec, ch, next: u64::MAX, pending: Vec::new() })
    }

    /// `n` trames à partir de `a` (zéros au-delà de la fin).
    fn read(&mut self, a: u64, n: usize) -> Result<Vec<f32>, String> {
        let ch = self.ch;
        if a != self.next {
            self.dec.seek_exact(a as f64 * 1000.0 / self.dec.sample_rate as f64)?;
            self.pending.clear();
        }
        let mut out = Vec::with_capacity(n * ch);
        let take = self.pending.len().min(n * ch);
        out.extend(self.pending.drain(..take));
        let mut buf = Vec::new();
        while out.len() < n * ch {
            if !self.dec.next_block(&mut buf)? {
                break;
            }
            let room = n * ch - out.len();
            if buf.len() > room {
                out.extend_from_slice(&buf[..room]);
                self.pending.extend_from_slice(&buf[room..]);
            } else {
                out.extend_from_slice(&buf);
            }
        }
        out.resize(n * ch, 0.0);
        self.next = a + n as u64;
        Ok(out)
    }
}

/// Somme de pistes séparées (fichiers bruts f32 stéréo, 44,1 kHz ; zéros au-delà de la fin).
struct RawMix {
    files: Vec<std::fs::File>,
}

impl RawMix {
    fn read(&mut self, a: u64, n: usize) -> Result<Vec<f32>, String> {
        use std::io::{Read, Seek, SeekFrom};
        let mut out = vec![0f32; n * 2];
        let mut buf = vec![0u8; n * 8];
        for f in &mut self.files {
            f.seek(SeekFrom::Start(a * 8)).map_err(|e| e.to_string())?;
            let mut got = 0;
            while got < buf.len() {
                let k = f.read(&mut buf[got..]).map_err(|e| e.to_string())?;
                if k == 0 {
                    break;
                }
                got += k;
            }
            for (i, c) in buf[..got - got % 4].chunks_exact(4).enumerate() {
                out[i] += f32::from_le_bytes([c[0], c[1], c[2], c[3]]);
            }
        }
        Ok(out)
    }
}

enum Inner {
    Seq(SeqReader),
    Raw(RawMix),
}

impl Inner {
    fn ch(&self) -> usize {
        match self {
            Inner::Seq(s) => s.ch,
            Inner::Raw(_) => 2,
        }
    }
    fn read(&mut self, a: u64, n: usize) -> Result<Vec<f32>, String> {
        match self {
            Inner::Seq(s) => s.read(a, n),
            Inner::Raw(r) => r.read(a, n),
        }
    }
}

/// Lecteur d'une origine, au format du morceau (fréquence, canaux).
struct SourceReader {
    inner: Inner,
    /// Fréquence de la source (piste séparée : 44,1 kHz) et du morceau.
    from_rate: u32,
    to_rate: u32,
    to_ch: usize,
}

impl SourceReader {
    fn read(&mut self, a: u64, n: usize) -> Result<Vec<f32>, String> {
        let sch = self.inner.ch();
        let raw = if self.from_rate == self.to_rate {
            self.inner.read(a, n)?
        } else {
            // Rééchantillonnage linéaire vers la fréquence du morceau.
            let k = self.from_rate as f64 / self.to_rate as f64;
            let a2 = (a as f64 * k).floor() as u64;
            let n2 = (n as f64 * k).ceil() as usize + 2;
            let v = self.inner.read(a2, n2)?;
            let off = a as f64 * k - a2 as f64;
            let mut out = Vec::with_capacity(n * sch);
            for i in 0..n {
                let p = off + i as f64 * k;
                let j = p as usize;
                let f = (p - j as f64) as f32;
                for c in 0..sch {
                    let x0 = v.get(j * sch + c).copied().unwrap_or(0.0);
                    let x1 = v.get((j + 1) * sch + c).copied().unwrap_or(x0);
                    out.push(x0 + (x1 - x0) * f);
                }
            }
            out
        };
        if sch == self.to_ch {
            return Ok(raw);
        }
        // Canaux : stéréo → mono (moyenne) ou mono → stéréo (copie).
        let mut out = Vec::with_capacity(n * self.to_ch);
        for fr in raw.chunks(sch) {
            if self.to_ch == 1 {
                out.push(fr.iter().sum::<f32>() / sch as f32);
            } else {
                for c in 0..self.to_ch {
                    out.push(fr.get(c).copied().unwrap_or(fr[0]));
                }
            }
        }
        Ok(out)
    }
}

/// Fichiers des 4 pistes séparées (batterie, basse, autres, voix) : échantillons bruts f32
/// stéréo entrelacés, 44,1 kHz, de la longueur du morceau.
#[derive(Debug, Clone, Default)]
pub struct Stems {
    pub files: Option<[std::path::PathBuf; 4]>,
}

/// Fréquence des pistes séparées.
const STEM_RATE: u32 = 44_100;

fn soft(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.9 {
        x
    } else {
        x.signum() * (0.9 + 0.1 * ((a - 0.9) / 0.1).tanh())
    }
}

/// Un extrait prêt à mixer (en trames du morceau).
struct Placed {
    clip: Clip,
    src: Source,
    a: u64,
    len: u64,
    at: u64,
    total: u64,
    gain: f32,
    fi: u64,
    fo: u64,
}

/// Durée totale (ms) d'un arrangement.
pub fn length_ms(arr: &Arrangement) -> f64 {
    arr.clips.iter().map(|c| c.at_ms + (c.end_ms - c.start_ms).max(0.0) * c.reps.max(1) as f64).fold(0.0, f64::max)
}

/// Mixe l'arrangement de `from` à `to` (ms ; `to` = None : jusqu'au bout) et donne les blocs
/// à `sink`. Renvoie le format (fréquence, canaux) et le nombre de trames.
pub fn render(src: &Path, stems: &Stems, arr: &Arrangement, from_ms: f64, to_ms: Option<f64>, mut sink: impl FnMut(&[f32]) -> Result<(), String>) -> Result<(u32, u16, u64), String> {
    let (rate, ch) = {
        let d = Decoder::open(src)?;
        (d.sample_rate, d.channels.max(1))
    };
    let chs = ch as usize;
    let r = rate as f64 / 1000.0;
    let fr = |ms: f64| (ms.max(0.0) * r).round() as u64;
    let mut placed = Vec::new();
    for c in arr.clips.iter().filter(|c| !c.muted) {
        let (a, b) = (fr(c.start_ms), fr(c.end_ms));
        if b <= a + (rate as u64 / 50) {
            return Err("court".into());
        }
        if c.source != Source::Full && stems.files.is_none() {
            return Err("stems_missing".into());
        }
        let len = b - a;
        let total = len * c.reps.max(1) as u64;
        placed.push(Placed {
            clip: *c,
            src: c.source,
            a,
            len,
            at: fr(c.at_ms),
            total,
            gain: 10f32.powf(c.gain_db as f32 / 20.0),
            fi: fr(c.fade_in_ms.max(2.0)).min(total / 2),
            fo: fr(c.fade_out_ms.max(2.0)).min(total / 2),
        });
    }
    let end = placed.iter().map(|p| p.at + p.total).max().unwrap_or(0);
    let t_from = fr(from_ms).min(end);
    let t_to = to_ms.map(fr).unwrap_or(end).min(end);
    // Un lecteur par origine (lecture suivie quand c'est possible).
    let open = |s: Source| -> Result<Option<SourceReader>, String> {
        if s == Source::Full {
            let inner = SeqReader::open(src)?;
            let from_rate = inner.dec.sample_rate;
            return Ok(Some(SourceReader { inner: Inner::Seq(inner), from_rate, to_rate: rate, to_ch: chs }));
        }
        let Some(files) = &stems.files else { return Ok(None) };
        let handles = s.parts().iter().map(|k| std::fs::File::open(&files[*k]).map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
        Ok(Some(SourceReader { inner: Inner::Raw(RawMix { files: handles }), from_rate: STEM_RATE, to_rate: rate, to_ch: chs }))
    };
    let mut readers: Vec<(Source, SourceReader)> = Vec::new();
    for s in [Source::Full, Source::Drums, Source::Instruments, Source::Instrumental, Source::Vocals] {
        if placed.iter().any(|p| p.src == s) {
            if let Some(rd) = open(s)? {
                readers.push((s, rd));
            }
        }
    }
    const BLOCK: u64 = 8192;
    let mut t = t_from;
    let mut out = vec![0f32; BLOCK as usize * chs];
    while t < t_to {
        let n = (t_to - t).min(BLOCK);
        out.iter_mut().take(n as usize * chs).for_each(|x| *x = 0.0);
        for p in &placed {
            let (c0, c1) = (p.at.max(t), (p.at + p.total).min(t + n));
            if c1 <= c0 {
                continue;
            }
            let rd = &mut readers.iter_mut().find(|(s, _)| *s == p.src).ok_or("source absente")?.1;
            let mut u = c0 - p.at;
            let u_end = c1 - p.at;
            while u < u_end {
                let rep = u / p.len;
                let off = u % p.len;
                let seg = (p.len - off).min(u_end - u);
                let mut v = rd.read(p.a + off, seg as usize)?;
                // Début d'une répétition : la suite du passage s'efface sous son début.
                if rep > 0 && off < XFADE as u64 {
                    let k = (XFADE as u64 - off).min(seg) as usize;
                    let tail = rd.read(p.a + p.len + off, k)?;
                    for j in 0..k {
                        let x = ((off as usize + j) as f32 + 0.5) / XFADE as f32 * std::f32::consts::FRAC_PI_2;
                        for c in 0..chs {
                            v[j * chs + c] = tail[j * chs + c] * x.cos() + v[j * chs + c] * x.sin();
                        }
                    }
                }
                let base = (p.at + u - t) as usize;
                for j in 0..seg as usize {
                    let uu = u + j as u64;
                    let mut g = p.gain;
                    if uu < p.fi {
                        g *= uu as f32 / p.fi as f32;
                    }
                    let left = p.total - uu;
                    if left < p.fo {
                        g *= left as f32 / p.fo as f32;
                    }
                    for c in 0..chs {
                        out[(base + j) * chs + c] += v[j * chs + c] * g;
                    }
                }
                u += seg;
            }
            let _ = p.clip;
        }
        for x in out.iter_mut().take(n as usize * chs) {
            *x = soft(*x);
        }
        sink(&out[..n as usize * chs])?;
        t += n;
    }
    Ok((rate, ch, t_to - t_from))
}

/// Écrit l'arrangement complet dans un WAV 24 bits ; renvoie la durée (ms).
pub fn render_file(src: &Path, stems: &Stems, arr: &Arrangement, dst: &Path) -> Result<f64, String> {
    let (rate, ch) = {
        let d = Decoder::open(src)?;
        (d.sample_rate, d.channels.max(1))
    };
    let mut w = Wav24::create(dst, rate, ch).map_err(|e| e.to_string())?;
    let (_, _, n) = render(src, stems, arr, 0.0, None, |b| w.write(b).map_err(|e| e.to_string()))?;
    w.finish().map_err(|e| e.to_string())?;
    Ok(n as f64 * 1000.0 / rate as f64)
}

/// Une seule répétition d'un extrait (suivie de XFADE trames de suite), pour l'écoute en
/// boucle sans fin.
pub fn clip_loop(src: &Path, stems: &Stems, clip: &Clip) -> Result<(Vec<f32>, u32, u16), String> {
    let mut c = *clip;
    c.at_ms = 0.0;
    c.reps = 1;
    c.fade_in_ms = 0.0;
    c.fade_out_ms = 0.0;
    c.muted = false;
    // Une répétition et sa suite (pour le raccord de la boucle).
    let (rate, ch) = {
        let d = Decoder::open(src)?;
        (d.sample_rate, d.channels.max(1))
    };
    let extra_ms = XFADE as f64 * 1000.0 / rate as f64;
    c.end_ms += extra_ms;
    let mut v = Vec::new();
    render(src, stems, &Arrangement { clips: vec![c], bpm: None }, 0.0, None, |b| {
        v.extend_from_slice(b);
        Ok(())
    })?;
    Ok((v, rate, ch))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(dir: &Path) -> (std::path::PathBuf, Vec<f32>) {
        let s = crate::prep::structure::tests::club_track();
        let p = crate::testdata::write(dir, "club.wav", &crate::testdata::wav_from_samples(&s));
        (p, s.iter().step_by(2).map(|v| *v as f32 / 32768.0).collect())
    }

    fn render_left(src: &Path, stems: &Stems, arr: &Arrangement) -> Vec<f32> {
        let mut v = Vec::new();
        render(src, stems, arr, 0.0, None, |b| {
            v.extend(b.iter().step_by(2));
            Ok(())
        })
        .unwrap();
        v
    }

    #[test]
    fn extraits_places_repetes_et_sans_clic() {
        let dir = tempfile::tempdir().unwrap();
        let (src, orig) = track(dir.path());
        let st = crate::prep::structure::analyze(&src, Some(128.0)).unwrap();
        let (f, bar) = (st.first_beat_ms, st.bar_ms());
        // Intro : 8 mesures répétées 2 fois ; puis le morceau depuis le premier temps.
        let arr = Arrangement {
            clips: vec![
                Clip { start_ms: f, end_ms: f + 8.0 * bar, at_ms: 0.0, reps: 2, ..Default::default() },
                Clip { start_ms: f, end_ms: f + 64.0 * bar, at_ms: 16.0 * bar, ..Default::default() },
            ],
            bpm: None,
        };
        assert!((length_ms(&arr) - 80.0 * bar).abs() < 1e-6);
        let out = render_left(&src, &Stems::default(), &arr);
        assert!((out.len() as f64 / 44.1 - 80.0 * bar).abs() < 1.0);
        // Au milieu du second extrait : le morceau, à l'identique.
        let m = (20.0 * bar * 44.1).round() as usize;
        let k = (16.0 * bar * 44.1).round() as usize + m;
        let o = (f * 44.1).round() as usize + m;
        assert!((out[k] - orig[o]).abs() < 2e-3, "{} {}", out[k], orig[o]);
        // Aucun saut plus grand que dans l'original.
        let step = |v: &[f32]| v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(step(&out) <= step(&orig) * 1.05 + 1e-3);
    }

    #[test]
    fn superposition_volume_piste_separee_et_coupure() {
        let dir = tempfile::tempdir().unwrap();
        let (src, orig) = track(dir.path());
        // Pistes séparées factices : niveaux constants reconnaissables (batterie 0,1 ; basse
        // 0,02 ; autres 0,03 ; voix 0,5).
        let files = [("drums", 0.1f32), ("bass", 0.02), ("other", 0.03), ("vocals", 0.5)].map(|(n, v)| {
            let p = dir.path().join(format!("{n}.f32"));
            let bytes: Vec<u8> = std::iter::repeat_n(v, 44_100 * 2 * 30).flat_map(|x| x.to_le_bytes()).collect();
            std::fs::write(&p, bytes).unwrap();
            p
        });
        let stems = Stems { files: Some(files) };
        let arr = Arrangement {
            clips: vec![
                Clip { start_ms: 5000.0, end_ms: 9000.0, at_ms: 0.0, ..Default::default() },
                Clip { source: Source::Drums, start_ms: 0.0, end_ms: 1000.0, at_ms: 0.0, reps: 4, gain_db: -6.0, lane: 1, ..Default::default() },
                Clip { start_ms: 1000.0, end_ms: 2000.0, at_ms: 0.0, muted: true, ..Default::default() },
            ],
            bpm: None,
        };
        let out = render_left(&src, &stems, &arr);
        let i = 2000 * 44; // 2 s
        let want = orig[(5000 + 2000) * 44] + 0.1 * 10f32.powf(-6.0 / 20.0);
        assert!((out[i] - soft(want)).abs() < 3e-3, "{} {}", out[i], want);
        // Sans le fichier de la piste séparée : refus clair.
        assert_eq!(render(&src, &Stems::default(), &arr, 0.0, None, |_| Ok(())).unwrap_err(), "stems_missing");
        // « Instruments » : basse + autres, sans batterie ni voix ; « Instrumental » : avec la batterie.
        for (s, want) in [(Source::Instruments, 0.05f32), (Source::Instrumental, 0.15), (Source::Vocals, 0.5)] {
            let one = Arrangement { clips: vec![Clip { source: s, start_ms: 0.0, end_ms: 1000.0, fade_in_ms: 0.0, fade_out_ms: 0.0, ..Default::default() }], bpm: None };
            let v = render_left(&src, &stems, &one);
            assert!((v[22_050] - soft(want)).abs() < 1e-3, "{s:?} : {}", v[22_050]);
        }
    }

    #[test]
    fn boucle_d_un_extrait() {
        let dir = tempfile::tempdir().unwrap();
        let (src, _) = track(dir.path());
        let c = Clip { start_ms: 2000.0, end_ms: 3000.0, ..Default::default() };
        let (v, rate, ch) = clip_loop(&src, &Stems::default(), &c).unwrap();
        assert_eq!((rate, ch), (44_100, 2));
        assert_eq!(v.len() / 2, 44_100 + XFADE);
    }
}
