//! Lecture continue (lot C2) : une file de morceaux lue sans interruption, avec un fondu à
//! puissance constante entre chaque. Le mélangeur (`Mixer`) est indépendant de l'interface et
//! du matériel : il calcule le son par blocs ; la sortie (rodio) le tire sur son propre fil.
//!
//! - Les silences de début et de fin sont ignorés (ou les repères de fondu Rekordbox).
//! - Volumes harmonisés d'après l'analyse de volume (gain limité à +6 dB), limiteur en sortie.
//! - Le morceau suivant est décodé en mémoire dès que le précédent commence.
//! - Un fichier illisible est sauté (le suivant est préparé à sa place) ; rien n'est modifié.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Fréquence du mélangeur (la sortie convertit vers celle de la carte son).
pub const RATE: u32 = 44_100;

/// Un morceau prêt : stéréo entrelacée à `RATE`, bornes audibles, gain.
#[derive(Clone)]
pub struct Prepared {
    pub id: i64,
    pub samples: Arc<Vec<f32>>,
    /// Première et dernière trame audibles.
    pub start: usize,
    pub end: usize,
    /// Gain linéaire (harmonisation des volumes).
    pub gain: f32,
}

impl Prepared {
    /// Durée audible en millisecondes.
    pub fn audible_ms(&self) -> u64 {
        (self.end.saturating_sub(self.start)) as u64 * 1000 / RATE as u64
    }
}

struct Playing {
    p: Prepared,
    pos: usize,
}

/// Événements du mélangeur, lus par le contrôleur.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Un morceau commence (le fondu d'entrée débute).
    Started(i64),
    /// Un morceau est fini (fin de son fondu de sortie).
    Finished(i64),
    /// Le suivant manque au moment du fondu : silence possible.
    Starved,
    /// Arrêt terminé (après le fondu d'arrêt).
    Stopped,
}

pub struct Mixer {
    cur: Option<Playing>,
    next: Option<Prepared>,
    /// Fondu en cours : morceau entrant et avancement (trames).
    fading: Option<(Playing, usize)>,
    /// Durée du fondu (trames).
    pub fade: usize,
    /// Arrêt demandé : fondu de sortie général (trames restantes, total).
    stopping: Option<(usize, usize)>,
    pub stopped: bool,
    /// Limiteur : enveloppe de crête.
    env: f32,
    events: VecDeque<Event>,
    /// Silence en cours (trames), pour la surveillance.
    pub silent_run: usize,
    pub max_silent_run: usize,
}

const LIMIT: f32 = 0.97;

impl Mixer {
    pub fn new(fade_ms: u32) -> Mixer {
        Mixer {
            cur: None,
            next: None,
            fading: None,
            fade: fade_frames(fade_ms),
            stopping: None,
            stopped: false,
            env: 0.0,
            events: VecDeque::new(),
            silent_run: 0,
            max_silent_run: 0,
        }
    }

    pub fn set_fade_ms(&mut self, ms: u32) {
        self.fade = fade_frames(ms);
    }

    /// Le suivant est-il prêt ?
    pub fn has_next(&self) -> bool {
        self.next.is_some()
    }

    pub fn set_next(&mut self, p: Option<Prepared>) {
        self.next = p;
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn current_id(&self) -> Option<i64> {
        self.fading.as_ref().map(|(n, _)| n.p.id).or(self.cur.as_ref().map(|c| c.p.id))
    }

    /// Position et durée audibles du morceau en cours (ms), depuis son début audible.
    pub fn position(&self) -> Option<(i64, u64, u64)> {
        let c = match &self.fading {
            Some((n, _)) => n,
            None => self.cur.as_ref()?,
        };
        let pos = c.pos.saturating_sub(c.p.start) as u64 * 1000 / RATE as u64;
        Some((c.p.id, pos, c.p.audible_ms()))
    }

    /// Passer au suivant : fondu immédiat (jamais une coupure).
    pub fn skip(&mut self) {
        if self.fading.is_some() {
            return;
        }
        if let Some(c) = &mut self.cur {
            let pos = c.pos;
            c.p.end = c.p.end.min(pos + self.fade.max(1));
        }
    }

    /// Arrêter avec un fondu (3 s par défaut).
    pub fn stop(&mut self, fade_ms: u32) {
        let n = fade_frames(fade_ms).max(1);
        self.stopping = Some((n, n));
    }

    pub fn pop_event(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    fn take_sample(pl: &mut Playing) -> (f32, f32) {
        let i = pl.pos * 2;
        let s = &pl.p.samples;
        let (l, r) = if pl.pos < pl.p.end && i + 1 < s.len() { (s[i], s[i + 1]) } else { (0.0, 0.0) };
        pl.pos += 1;
        (l * pl.p.gain, r * pl.p.gain)
    }

    /// Remplit `out` (stéréo entrelacée).
    pub fn render(&mut self, out: &mut [f32]) {
        for frame in out.chunks_mut(2) {
            if self.stopped {
                frame.iter_mut().for_each(|x| *x = 0.0);
                continue;
            }
            // Rien en cours : le suivant démarre aussitôt.
            if self.cur.is_none() && self.fading.is_none() {
                if let Some(p) = self.next.take() {
                    self.events.push_back(Event::Started(p.id));
                    self.cur = Some(Playing { pos: p.start, p });
                }
            }
            // Début du fondu : à la fin audible moins la durée du fondu.
            if self.fading.is_none() {
                if let Some(c) = &self.cur {
                    let fade_at = c.p.end.saturating_sub(self.fade);
                    if c.pos >= fade_at.max(c.p.start) {
                        if let Some(p) = self.next.take() {
                            self.events.push_back(Event::Started(p.id));
                            // Un fondu plus long que ce qui reste est raccourci d'autant.
                            let left = c.p.end.saturating_sub(c.pos).max(1);
                            let _ = left;
                            self.fading = Some((Playing { pos: p.start, p }, 0));
                        } else if c.pos >= c.p.end {
                            // Fin sans suivant.
                            let id = c.p.id;
                            self.cur = None;
                            self.events.push_back(Event::Finished(id));
                            self.events.push_back(Event::Starved);
                        }
                    }
                }
            }
            let (mut l, mut r);
            if let Some((mut inc, k)) = self.fading.take() {
                let c = self.cur.as_mut().expect("fondu sans morceau en cours");
                let span = c.p.end.saturating_sub(c.p.end.saturating_sub(self.fade).max(c.p.start)).max(1).min(self.fade.max(1));
                let x = (k as f32 + 0.5) / span as f32;
                let x = x.min(1.0) * std::f32::consts::FRAC_PI_2;
                let (ol, or) = Self::take_sample(c);
                let (il, ir) = Self::take_sample(&mut inc);
                l = ol * x.cos() + il * x.sin();
                r = or * x.cos() + ir * x.sin();
                if k + 1 >= span {
                    let id = c.p.id;
                    self.events.push_back(Event::Finished(id));
                    self.cur = Some(inc);
                } else {
                    self.fading = Some((inc, k + 1));
                }
            } else if let Some(c) = &mut self.cur {
                (l, r) = Self::take_sample(c);
            } else {
                (l, r) = (0.0, 0.0);
            }
            // Arrêt : fondu général.
            if let Some((left, total)) = self.stopping {
                let g = left as f32 / total as f32;
                l *= g;
                r *= g;
                if left <= 1 {
                    self.stopped = true;
                    self.stopping = None;
                    self.cur = None;
                    self.fading = None;
                    self.events.push_back(Event::Stopped);
                } else {
                    self.stopping = Some((left - 1, total));
                }
            }
            // Limiteur : la sortie ne sature jamais.
            let peak = l.abs().max(r.abs());
            self.env = if peak > self.env { peak } else { self.env * 0.9995 + peak * 0.0005 };
            let g = if self.env > LIMIT { LIMIT / self.env } else { 1.0 };
            frame[0] = (l * g).clamp(-1.0, 1.0);
            if frame.len() > 1 {
                frame[1] = (r * g).clamp(-1.0, 1.0);
            }
            // Surveillance du silence.
            if peak < 1e-4 {
                self.silent_run += 1;
                self.max_silent_run = self.max_silent_run.max(self.silent_run);
            } else {
                self.silent_run = 0;
            }
        }
    }
}

fn fade_frames(ms: u32) -> usize {
    (ms.min(12_000) as u64 * RATE as u64 / 1000) as usize
}

// =====================================================================
// Préparation d'un morceau
// =====================================================================

/// Seuil d'audibilité pour ignorer les silences (environ −50 dBFS).
const SILENCE: f32 = 0.003;

/// Bornes audibles : premier et dernier échantillon au-dessus du seuil.
pub fn audible_bounds(samples: &[f32]) -> (usize, usize) {
    let frames = samples.len() / 2;
    let loud = |f: usize| samples[f * 2].abs() > SILENCE || samples[f * 2 + 1].abs() > SILENCE;
    let start = (0..frames).find(|&f| loud(f)).unwrap_or(0);
    let end = (0..frames).rev().find(|&f| loud(f)).map(|f| f + 1).unwrap_or(frames);
    (start, end.max(start))
}

/// Gain d'harmonisation : vers la cible (LUFS), +6 dB au plus.
pub fn loudness_gain(lufs: Option<f64>, target: f64) -> f32 {
    match lufs {
        Some(l) if l.is_finite() => {
            let db = (target - l).clamp(-12.0, 6.0);
            10f32.powf(db as f32 / 20.0)
        }
        _ => 1.0,
    }
}

/// Conversion de fréquence (interpolation cubique) et passage en stéréo.
pub fn to_stereo_rate(data: &[f32], channels: usize, rate: u32) -> Vec<f32> {
    let ch = channels.max(1);
    let frames = data.len() / ch;
    let get = |f: isize, c: usize| -> f32 {
        let f = f.clamp(0, frames as isize - 1) as usize;
        data[f * ch + c.min(ch - 1)]
    };
    let stereo_at = |f: isize| -> (f32, f32) {
        if ch == 1 {
            let v = get(f, 0);
            (v, v)
        } else {
            (get(f, 0), get(f, 1))
        }
    };
    if frames == 0 {
        return vec![];
    }
    if rate == RATE {
        let mut out = Vec::with_capacity(frames * 2);
        for f in 0..frames as isize {
            let (l, r) = stereo_at(f);
            out.push(l);
            out.push(r);
        }
        return out;
    }
    let ratio = rate as f64 / RATE as f64;
    let n = (frames as u64 * RATE as u64 / rate as u64) as usize;
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let x = i as f64 * ratio;
        let i0 = x.floor() as isize;
        let t = (x - i0 as f64) as f32;
        let (a0, b0) = stereo_at(i0 - 1);
        let (a1, b1) = stereo_at(i0);
        let (a2, b2) = stereo_at(i0 + 1);
        let (a3, b3) = stereo_at(i0 + 2);
        let cub = |p0: f32, p1: f32, p2: f32, p3: f32| {
            p1 + 0.5 * t * (p2 - p0 + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + t * (3.0 * (p1 - p2) + p3 - p0)))
        };
        out.push(cub(a0, a1, a2, a3));
        out.push(cub(b0, b1, b2, b3));
    }
    out
}

/// Décode un fichier entier en mémoire, prêt pour le mélangeur. Repères Rekordbox de fondu
/// (secondes) : ils remplacent les bornes audibles quand ils existent.
pub fn prepare(id: i64, path: &Path, gain: f32, fade_in_s: Option<f64>, fade_out_s: Option<f64>) -> Result<Prepared, String> {
    let mut dec = super::decode::Decoder::open(path)?;
    let ch = dec.channels as usize;
    let rate = dec.sample_rate;
    let mut all = Vec::new();
    let mut block = Vec::new();
    while dec.next_block(&mut block)? {
        all.extend_from_slice(&block);
        block.clear();
    }
    if all.is_empty() {
        return Err("aucun son".into());
    }
    let samples = to_stereo_rate(&all, ch, rate);
    drop(all);
    let (mut start, mut end) = audible_bounds(&samples);
    let frames = samples.len() / 2;
    if let Some(s) = fade_in_s.filter(|s| *s >= 0.0) {
        let f = (s * RATE as f64) as usize;
        if f < frames {
            start = f;
        }
    }
    if let Some(s) = fade_out_s.filter(|s| *s > 0.0) {
        let f = (s * RATE as f64) as usize;
        if f > start && f <= frames {
            end = f;
        }
    }
    Ok(Prepared { id, samples: Arc::new(samples), start, end, gain })
}

/// Source rodio qui tire le son du mélangeur par blocs.
pub struct MixerSource {
    pub mixer: Arc<Mutex<Mixer>>,
    buf: Vec<f32>,
    i: usize,
}

impl MixerSource {
    pub fn new(mixer: Arc<Mutex<Mixer>>) -> MixerSource {
        MixerSource { mixer, buf: vec![0.0; 2048], i: 2048 }
    }
}

impl Iterator for MixerSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.i >= self.buf.len() {
            if let Ok(mut m) = self.mixer.lock() {
                m.render(&mut self.buf);
            } else {
                self.buf.iter_mut().for_each(|x| *x = 0.0);
            }
            self.i = 0;
        }
        let v = self.buf[self.i];
        self.i += 1;
        Some(v)
    }
}

impl rodio::Source for MixerSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> rodio::ChannelCount {
        std::num::NonZero::new(2).expect("2")
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        std::num::NonZero::new(RATE).expect("rate")
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: usize = RATE as usize;

    /// Morceau de test : bruit doux, silences au début et à la fin.
    fn track(id: i64, secs: f32, lead: f32, tail: f32, seed: u64) -> Prepared {
        let n = (secs * RATE as f32) as usize;
        let mut s = seed | 1;
        let mut v = Vec::with_capacity(n * 2);
        for f in 0..n {
            let t = f as f32 / RATE as f32;
            let on = t >= lead && t < secs - tail;
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let x = if on { ((s % 2000) as f32 / 1000.0 - 1.0) * 0.5 } else { 0.0 };
            v.push(x);
            v.push(x);
        }
        let (start, end) = audible_bounds(&v);
        Prepared { id, samples: Arc::new(v), start, end, gain: 1.0 }
    }

    #[test]
    fn silences_ignores_et_fondu_exact() {
        let a = track(1, 20.0, 2.0, 3.0, 1);
        assert!((a.start as f32 / R as f32 - 2.0).abs() < 0.01);
        assert!((a.end as f32 / R as f32 - 17.0).abs() < 0.01);
        let mut m = Mixer::new(6000);
        m.set_next(Some(a));
        let mut out = vec![0.0; 2 * R];
        let mut events = vec![];
        let mut t = 0usize;
        let mut fade_start = None;
        let mut fade_end = None;
        while t < 40 * R {
            if !m.has_next() && m.current_id() == Some(1) {
                m.set_next(Some(track(2, 30.0, 1.0, 0.0, 9)));
            }
            m.render(&mut out);
            while let Some(e) = m.pop_event() {
                match e {
                    Event::Started(2) => fade_start = Some(t),
                    Event::Finished(1) => fade_end = Some(t),
                    _ => {}
                }
                events.push(e);
            }
            t += out.len() / 2;
        }
        // Le fondu commence 6 s avant la fin audible du premier (17 s − 6 s = 11 s après son début audible).
        let fs = fade_start.unwrap() as f32 / R as f32;
        let fe = fade_end.unwrap() as f32 / R as f32;
        assert!((fe - fs - 6.0).abs() <= 1.0 + 0.1, "durée du fondu {:.3} s (blocs de 1 s)", fe - fs);
    }

    #[test]
    fn duree_du_fondu_a_100_ms_pres() {
        for fade_ms in [0u32, 3000, 6000, 12000] {
            let mut m = Mixer::new(fade_ms);
            m.set_next(Some(track(1, 20.0, 0.0, 0.0, 3)));
            let mut buf = vec![0.0; 2];
            let mut t = 0usize;
            let (mut s, mut e) = (None, None);
            while t < 60 * R && e.is_none() {
                if m.current_id() == Some(1) && !m.has_next() && s.is_none() {
                    m.set_next(Some(track(2, 30.0, 0.0, 0.0, 5)));
                }
                m.render(&mut buf);
                while let Some(ev) = m.pop_event() {
                    match ev {
                        Event::Started(2) => s = Some(t),
                        Event::Finished(1) => e = Some(t),
                        _ => {}
                    }
                }
                t += 1;
            }
            let got_ms = (e.unwrap() - s.unwrap()) as f64 * 1000.0 / RATE as f64;
            assert!((got_ms - fade_ms as f64).abs() <= 100.0, "fondu {fade_ms} ms : {got_ms:.1} ms");
        }
    }

    #[test]
    fn pas_de_saturation_avec_gain() {
        let mut a = track(1, 10.0, 0.0, 0.0, 7);
        a.gain = loudness_gain(Some(-20.0), -8.0); // +6 dB au plus
        assert!((a.gain - 10f32.powf(6.0 / 20.0)).abs() < 1e-3);
        let mut m = Mixer::new(1000);
        m.set_next(Some(a));
        let mut out = vec![0.0; 2 * R];
        for _ in 0..8 {
            m.render(&mut out);
            assert!(out.iter().all(|x| x.abs() <= 1.0));
        }
    }

    #[test]
    fn passer_et_arreter_en_fondu() {
        let mut m = Mixer::new(2000);
        m.set_next(Some(track(1, 60.0, 0.0, 0.0, 11)));
        let mut out = vec![0.0; R / 10 * 2];
        m.render(&mut out);
        m.set_next(Some(track(2, 60.0, 0.0, 0.0, 13)));
        m.skip();
        let mut started = false;
        for _ in 0..40 {
            m.render(&mut out);
            while let Some(e) = m.pop_event() {
                started |= e == Event::Started(2);
            }
        }
        assert!(started, "passer déclenche le fondu vers le suivant");
        m.stop(3000);
        let mut stopped_after = 0;
        for i in 0..50 {
            m.render(&mut out);
            while let Some(e) = m.pop_event() {
                if e == Event::Stopped {
                    stopped_after = i;
                }
            }
        }
        assert!((29..=31).contains(&stopped_after), "arrêt en 3 s ({stopped_after} blocs de 0,1 s)");
    }

    #[test]
    fn conversion_de_frequence() {
        let mono: Vec<f32> = (0..48_000).map(|i| (i as f32 / 48_000.0 * 440.0 * std::f32::consts::TAU).sin()).collect();
        let out = to_stereo_rate(&mono, 1, 48_000);
        assert_eq!(out.len() / 2, 44_100);
        // La fréquence reste 440 Hz : compter les passages par zéro.
        let zc = out.chunks(2).map(|f| f[0]).collect::<Vec<_>>().windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        assert!((438..=442).contains(&zc), "{zc}");
    }

    /// Lecture continue de 8 heures (simulée hors temps réel, en version optimisée : `cargo test --release`) : jamais plus d'une seconde de
    /// silence, mémoire stable (au plus trois morceaux en mémoire), fichiers illisibles sautés.
    #[test]
    #[cfg_attr(debug_assertions, ignore)]
    fn huit_heures_sans_silence() {
        huit_heures(8 * 3600);
    }

    #[test]
    fn vingt_minutes_sans_silence() {
        huit_heures(20 * 60);
    }

    fn huit_heures(secs: usize) {
        let mut m = Mixer::new(6000);
        let mut id = 0i64;
        let mut seed = 42u64;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let make = |id: i64, rnd: &mut dyn FnMut() -> u64| track(id, 40.0 + (rnd() % 60) as f32, (rnd() % 3) as f32 * 0.5, (rnd() % 4) as f32 * 0.5, rnd());
        m.set_next(Some(make(0, &mut rnd)));
        let total = secs * R;
        let mut out = vec![0.0; 8192];
        let mut t = 0usize;
        let mut started = 0;
        let mut skipped = 0;
        while t < total {
            if !m.has_next() && m.current_id().is_some() {
                id += 1;
                // Un fichier sur dix est illisible : le contrôleur prépare le suivant à sa place.
                if rnd() % 10 == 0 {
                    skipped += 1;
                    id += 1;
                }
                m.set_next(Some(make(id, &mut rnd)));
            }
            m.render(&mut out);
            while let Some(e) = m.pop_event() {
                if matches!(e, Event::Started(_)) {
                    started += 1;
                }
                assert_ne!(e, Event::Starved);
            }
            t += out.len() / 2;
            // Mémoire : le morceau en cours, éventuellement l'entrant, et le suivant.
            let held = m.cur.iter().count() + m.fading.iter().count() + m.next.iter().count();
            assert!(held <= 3);
        }
        assert!(m.max_silent_run < R, "silence max {} trames", m.max_silent_run);
        assert!(started > secs / 120 && (secs < 3600 || skipped > 0), "{started} morceaux, {skipped} sautés");
    }
}
