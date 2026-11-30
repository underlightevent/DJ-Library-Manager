//! Studio (lot E) : banc d'essai de transitions à deux platines (A et B) et une table de
//! mixage simple. Grilles et repères : ceux du XML Rekordbox, sinon le BPM du tag (grille à
//! caler à la main, gardée dans l'application). Changement de tempo sans changer la tonalité :
//! bibliothèque `timestretch` (MIT, 100 % Rust, voir docs/DECISIONS.md), en rendu complet
//! du morceau à chaque nouveau tempo, toujours avec le même calcul (exports identiques).
//!
//! Le mélangeur (`Desk`) est indépendant du matériel : il sert à l'écoute et au rendu exporté.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

pub const RATE: u32 = super::continuous::RATE;
const R: f64 = RATE as f64;

/// Grille de temps : début (s, temps du morceau) et BPM d'origine.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Grid {
    pub start: f64,
    pub bpm: f64,
    /// « rekordbox », « manual » ou « tag » (à caler à la main).
    #[serde(skip)]
    pub source: u8,
}

/// Morceau chargé sur une platine.
#[derive(Clone)]
pub struct Track {
    pub id: i64,
    /// Son d'origine, stéréo entrelacé à `RATE`.
    pub src: Arc<Vec<f32>>,
    pub grid: Option<Grid>,
    pub start: usize,
    pub end: usize,
    /// Repères Rekordbox (secondes) : fondu d'entrée, de sortie, repères mémoire.
    pub fade_in: Option<f64>,
    pub fade_out: Option<f64>,
    pub memory: Vec<f64>,
    /// Tonalité (tag, sinon analyse).
    pub key: Option<String>,
}

impl Track {
    pub fn seconds(&self) -> f64 {
        self.src.len() as f64 / 2.0 / R
    }
    /// Point de sortie suggéré : fondu de sortie, sinon dernier repère mémoire, sinon 32
    /// mesures avant la fin audible.
    pub fn exit_point(&self) -> f64 {
        if let Some(f) = self.fade_out {
            return f;
        }
        if let Some(m) = self.memory.iter().copied().filter(|m| *m > self.seconds() * 0.4).reduce(f64::max) {
            return m;
        }
        let end = self.end as f64 / R;
        match self.grid {
            Some(g) if g.bpm > 0.0 => (end - 32.0 * 4.0 * 60.0 / g.bpm).max(self.start as f64 / R),
            _ => (end - 60.0).max(0.0),
        }
    }
    /// Point d'entrée suggéré : fondu d'entrée, sinon premier repère mémoire, sinon premier temps.
    pub fn entry_point(&self) -> f64 {
        if let Some(f) = self.fade_in {
            return f;
        }
        if let Some(m) = self.memory.iter().copied().reduce(f64::min) {
            return m;
        }
        match self.grid {
            Some(g) => {
                let beat = 60.0 / g.bpm.max(1.0);
                let a = self.start as f64 / R;
                g.start + ((a - g.start) / beat).ceil().max(0.0) * beat
            }
            None => self.start as f64 / R,
        }
    }
}

/// Change le tempo d'un son stéréo : `keylock` garde la tonalité (timestretch), sinon la
/// tonalité suit le tempo (lecture plus ou moins rapide).
pub fn stretch(src: &[f32], tempo: f64, keylock: bool) -> Result<Vec<f32>, String> {
    if (tempo - 1.0).abs() < 1e-6 || src.is_empty() {
        return Ok(src.to_vec());
    }
    if keylock {
        let rate = timestretch::TempoRate::new(tempo).map_err(|e| e.to_string())?;
        let cfg = timestretch::SessionConfig {
            source_sample_rate: RATE,
            output_sample_rate: RATE,
            channels: 2,
            backend: timestretch::Backend::Portable,
            parameters: timestretch::Parameters::keylock(rate),
            ..Default::default()
        };
        return timestretch::render(src, cfg).map(|r| r.samples).map_err(|e| e.to_string());
    }
    let frames = src.len() / 2;
    let n = (frames as f64 / tempo) as usize;
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let x = i as f64 * tempo;
        let i0 = x.floor() as usize;
        let f = (x - i0 as f64) as f32;
        for c in 0..2 {
            let a = src.get(i0 * 2 + c).copied().unwrap_or(0.0);
            let b = src.get((i0 + 1) * 2 + c).copied().unwrap_or(a);
            out.push(a + (b - a) * f);
        }
    }
    Ok(out)
}

// =====================================================================
// Filtres
// =====================================================================

#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z: [[f64; 2]; 2],
}

impl Biquad {
    fn lowpass(f: f64, q: f64) -> Biquad {
        let w = 2.0 * std::f64::consts::PI * f / R;
        let (s, c) = w.sin_cos();
        let a = s / (2.0 * q);
        let a0 = 1.0 + a;
        Biquad { b0: (1.0 - c) / 2.0 / a0, b1: (1.0 - c) / a0, b2: (1.0 - c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - a) / a0, z: [[0.0; 2]; 2] }
    }
    fn highpass(f: f64, q: f64) -> Biquad {
        let w = 2.0 * std::f64::consts::PI * f / R;
        let (s, c) = w.sin_cos();
        let a = s / (2.0 * q);
        let a0 = 1.0 + a;
        Biquad { b0: (1.0 + c) / 2.0 / a0, b1: -(1.0 + c) / a0, b2: (1.0 + c) / 2.0 / a0, a1: -2.0 * c / a0, a2: (1.0 - a) / a0, z: [[0.0; 2]; 2] }
    }
    fn set_coeffs(&mut self, o: &Biquad) {
        self.b0 = o.b0;
        self.b1 = o.b1;
        self.b2 = o.b2;
        self.a1 = o.a1;
        self.a2 = o.a2;
    }
    fn run(&mut self, ch: usize, x: f64) -> f64 {
        let z = &mut self.z[ch];
        let y = self.b0 * x + z[0];
        z[0] = self.b1 * x - self.a1 * y + z[1];
        z[1] = self.b2 * x - self.a2 * y;
        y
    }
}

// =====================================================================
// Platine
// =====================================================================

/// Réglages d'une voie (enregistrables en gestes).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Channel {
    pub gain: f32,
    /// Égaliseur : 0 coupure totale, 1 neutre, 2 maximum (+6 dB).
    pub low: f32,
    pub mid: f32,
    pub high: f32,
    /// Filtre : −1 passe-bas fermé, 0 neutre, +1 passe-haut fermé.
    pub filter: f32,
    pub fader: f32,
}

impl Default for Channel {
    fn default() -> Self {
        Channel { gain: 1.0, low: 1.0, mid: 1.0, high: 1.0, filter: 0.0, fader: 1.0 }
    }
}

pub struct Deck {
    pub track: Option<Track>,
    /// Son lu (au tempo voulu) et tempo auquel il a été calculé.
    pub buf: Arc<Vec<f32>>,
    pub buf_tempo: f64,
    pub tempo: f64,
    pub keylock: bool,
    /// Position dans le temps du morceau (secondes).
    pub pos: f64,
    pub playing: bool,
    pub cue: f64,
    /// Boucle (secondes du morceau).
    pub looping: Option<(f64, f64)>,
    /// Recalage en direct : la platine va un peu plus vite (> 0) ou moins vite (< 0) tant
    /// que le bouton est appuyé.
    pub bend: f64,
    pub ch: Channel,
    pub pfl: bool,
    lo: Biquad,
    hi: Biquad,
    flt: Biquad,
    flt_on: f32,
    pub peak: f32,
}

impl Default for Deck {
    fn default() -> Self {
        Deck {
            track: None,
            buf: Arc::new(vec![]),
            buf_tempo: 1.0,
            tempo: 1.0,
            keylock: true,
            pos: 0.0,
            playing: false,
            cue: 0.0,
            looping: None,
            bend: 0.0,
            ch: Channel::default(),
            pfl: false,
            lo: Biquad::lowpass(250.0, 0.707),
            hi: Biquad::highpass(3500.0, 0.707),
            flt: Biquad::lowpass(20_000.0, 0.707),
            flt_on: 0.0,
            peak: 0.0,
        }
    }
}

impl Deck {
    pub fn load(&mut self, t: Track) {
        self.buf = t.src.clone();
        self.buf_tempo = 1.0;
        self.tempo = 1.0;
        self.pos = t.entry_point();
        self.cue = self.pos;
        self.playing = false;
        self.looping = None;
        self.track = Some(t);
    }

    /// BPM actuel (d'origine × tempo).
    pub fn bpm(&self) -> Option<f64> {
        self.track.as_ref().and_then(|t| t.grid).map(|g| g.bpm * self.tempo)
    }

    /// Phase dans le temps (0 à 1) à la position donnée.
    pub fn phase_at(&self, pos: f64) -> Option<f64> {
        let g = self.track.as_ref()?.grid?;
        let beat = 60.0 / g.bpm;
        Some(((pos - g.start) / beat).rem_euclid(1.0))
    }

    /// Avance d'un échantillon, renvoie (gauche, droite) après la voie.
    fn sample(&mut self) -> (f32, f32) {
        let Some(t) = &self.track else { return (0.0, 0.0) };
        if !self.playing {
            return (0.0, 0.0);
        }
        // Position dans le son lu : le tampon a été calculé au tempo `buf_tempo` ; s'il n'est
        // pas encore à jour, la lecture accélère le tampon (la tonalité suit, le temps du
        // calcul).
        let idx = self.pos * R / self.buf_tempo;
        let i0 = idx.floor() as usize;
        let f = (idx - i0 as f64) as f32;
        let s = &self.buf;
        let get = |i: usize, c: usize| s.get(i * 2 + c).copied().unwrap_or(0.0);
        let mut l = get(i0, 0) + (get(i0 + 1, 0) - get(i0, 0)) * f;
        let mut r = get(i0, 1) + (get(i0 + 1, 1) - get(i0, 1)) * f;
        self.pos += self.tempo * (1.0 + self.bend) / R;
        if let Some((a, b)) = self.looping {
            if self.pos >= b {
                self.pos = a + (self.pos - b);
            }
        }
        if self.pos >= t.seconds() {
            self.playing = false;
        }
        // Égaliseur 3 bandes avec coupure totale.
        let c = self.ch;
        let mut out = [0.0f32; 2];
        for (k, x) in [l, r].into_iter().enumerate() {
            let x = x as f64;
            let low = self.lo.run(k, x);
            let high = self.hi.run(k, x);
            let mid = x - low - high;
            let y = low * c.low as f64 + mid * c.mid as f64 + high * c.high as f64;
            out[k] = y as f32;
        }
        (l, r) = (out[0], out[1]);
        // Filtre sur un seul bouton.
        if c.filter.abs() > 0.02 {
            if (c.filter - self.flt_on).abs() > 0.005 {
                let d = if c.filter < 0.0 {
                    Biquad::lowpass(20_000.0 * (200.0f64 / 20_000.0).powf(-c.filter as f64), 0.9)
                } else {
                    Biquad::highpass(20.0 * (5000.0f64 / 20.0).powf(c.filter as f64), 0.9)
                };
                if (c.filter < 0.0) != (self.flt_on < 0.0) || self.flt_on == 0.0 {
                    self.flt = d;
                } else {
                    self.flt.set_coeffs(&d);
                }
                self.flt_on = c.filter;
            }
            l = self.flt.run(0, l as f64) as f32;
            r = self.flt.run(1, r as f64) as f32;
        } else {
            self.flt_on = 0.0;
        }
        let g = c.gain * c.fader;
        (l * g, r * g)
    }
}

// =====================================================================
// Table de mixage
// =====================================================================

/// Un geste enregistré : instant (trames depuis le départ de la pré-écoute), réglage, valeur.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Gesture {
    pub t: u64,
    pub ctl: String,
    pub v: f32,
}

pub struct Desk {
    pub a: Deck,
    pub b: Deck,
    /// −1 tout A, +1 tout B.
    pub xfader: f32,
    /// Courbe douce (puissance constante) ou sèche.
    pub sharp: bool,
    pub master: f32,
    env: f32,
    /// B démarre quand A atteint cette position (transition préparée).
    pub armed_at: Option<f64>,
    /// Trames depuis le départ de la transition préparée.
    pub clock: u64,
    pub recording: bool,
    pub gestures: Vec<Gesture>,
    replay: Option<usize>,
    pub vu: [f32; 3],
}

impl Default for Desk {
    fn default() -> Self {
        Desk { a: Deck::default(), b: Deck::default(), xfader: 0.0, sharp: false, master: 0.9, env: 0.0, armed_at: None, clock: 0, recording: false, gestures: vec![], replay: None, vu: [0.0; 3] }
    }
}

impl Desk {
    pub fn deck(&mut self, which: char) -> &mut Deck {
        if which == 'b' {
            &mut self.b
        } else {
            &mut self.a
        }
    }

    /// Applique un réglage (et l'enregistre si « Enregistrer » est actif).
    pub fn set(&mut self, ctl: &str, v: f32) {
        if self.recording {
            self.gestures.push(Gesture { t: self.clock, ctl: ctl.to_string(), v });
        }
        self.apply(ctl, v);
    }

    fn apply(&mut self, ctl: &str, v: f32) {
        let (deck, name) = ctl.split_once('.').unwrap_or(("", ctl));
        if deck.is_empty() {
            match name {
                "xfader" => self.xfader = v.clamp(-1.0, 1.0),
                "master" => self.master = v.clamp(0.0, 1.5),
                _ => {}
            }
            return;
        }
        let d = self.deck(if deck == "b" { 'b' } else { 'a' });
        match name {
            "gain" => d.ch.gain = v.clamp(0.0, 2.0),
            "low" => d.ch.low = v.clamp(0.0, 2.0),
            "mid" => d.ch.mid = v.clamp(0.0, 2.0),
            "high" => d.ch.high = v.clamp(0.0, 2.0),
            "filter" => d.ch.filter = v.clamp(-1.0, 1.0),
            "fader" => d.ch.fader = v.clamp(0.0, 1.0),
            _ => {}
        }
    }

    /// Synchronise la platine `which` sur l'autre : même tempo et temps alignés.
    pub fn sync(&mut self, which: char) -> bool {
        let (src, dst) = if which == 'b' { (&self.a, &mut self.b) } else { (&self.b, &mut self.a) };
        let (Some(target), Some(dg)) = (src.bpm(), dst.track.as_ref().and_then(|t| t.grid)) else { return false };
        dst.tempo = (target / dg.bpm).clamp(0.5, 1.5);
        if let (Some(ps), Some(pd)) = (src.phase_at(src.pos), dst.phase_at(dst.pos)) {
            let mut d = ps - pd;
            if d > 0.5 {
                d -= 1.0;
            }
            if d < -0.5 {
                d += 1.0;
            }
            dst.pos += d * 60.0 / dg.bpm;
        }
        true
    }

    /// Prépare la transition : synchronise, place A à son point de sortie moins la
    /// pré-écoute (`bars` mesures) et arme B sur son point d'entrée.
    pub fn prepare(&mut self, bars: u32) -> bool {
        let (Some(ta), Some(tb)) = (self.a.track.clone(), self.b.track.clone()) else { return false };
        let exit = ta.exit_point();
        let pre = ta.grid.map(|g| bars as f64 * 4.0 * 60.0 / g.bpm).unwrap_or(bars as f64 * 2.0);
        self.a.pos = (exit - pre).max(0.0);
        self.a.cue = self.a.pos;
        self.b.pos = tb.entry_point();
        self.b.cue = self.b.pos;
        self.b.playing = false;
        self.a.playing = false;
        self.sync('b');
        // Après la synchronisation, la phase de B est alignée sur celle de A à son départ ;
        // B partira pile sur le temps fort quand A atteindra son point de sortie.
        let (Some(ga), Some(gb)) = (ta.grid, tb.grid) else {
            self.armed_at = Some(exit);
            self.b.pos = tb.entry_point();
            return true;
        };
        let beat_a = 60.0 / ga.bpm;
        let bar_a = 4.0 * beat_a;
        // Point de sortie arrondi à la mesure de A.
        let exit_bar = ga.start + ((exit - ga.start) / bar_a).round() * bar_a;
        self.armed_at = Some(exit_bar);
        let beat_b = 60.0 / gb.bpm;
        let entry = tb.entry_point();
        self.b.pos = gb.start + ((entry - gb.start) / beat_b).round() * beat_b;
        self.b.cue = self.b.pos;
        self.xfader = -1.0;
        true
    }

    /// Recommence depuis la pré-écoute ; les gestes enregistrés sont rejoués.
    pub fn replay_from(&mut self, a_pos: f64, b_pos: f64, start: &Channels) {
        self.a.pos = a_pos;
        self.b.pos = b_pos;
        self.a.playing = true;
        self.b.playing = false;
        self.a.ch = start.a;
        self.b.ch = start.b;
        self.xfader = start.xfader;
        self.clock = 0;
        self.replay = if self.recording { None } else { Some(0) };
        if self.recording {
            self.gestures.clear();
        }
    }

    /// Calcule `out` (stéréo) pour la salle et `cue` pour le casque (voies en pré-écoute).
    pub fn render(&mut self, out: &mut [f32], cue: &mut [f32]) {
        for (k, frame) in out.chunks_mut(2).enumerate() {
            // Gestes enregistrés, rejoués à l'identique.
            if let Some(mut i) = self.replay {
                while let Some(g) = self.gestures.get(i).filter(|g| g.t <= self.clock).cloned() {
                    self.apply(&g.ctl, g.v);
                    i += 1;
                }
                self.replay = Some(i);
            }
            if let Some(at) = self.armed_at {
                if self.a.playing && self.a.pos >= at && !self.b.playing {
                    self.b.playing = true;
                    self.armed_at = None;
                }
            }
            let (al, ar) = self.a.sample();
            let (bl, br) = self.b.sample();
            let x = (self.xfader + 1.0) / 2.0;
            let (ga, gb) = if self.sharp {
                ((((1.0 - x) * 10.0).min(1.0)), ((x * 10.0).min(1.0)))
            } else {
                ((x * std::f32::consts::FRAC_PI_2).cos(), (x * std::f32::consts::FRAC_PI_2).sin())
            };
            let mut l = (al * ga + bl * gb) * self.master;
            let mut r = (ar * ga + br * gb) * self.master;
            self.a.peak = self.a.peak.max(al.abs().max(ar.abs()));
            self.b.peak = self.b.peak.max(bl.abs().max(br.abs()));
            // Limiteur général.
            let peak = l.abs().max(r.abs());
            self.env = if peak > self.env { peak } else { self.env * 0.9995 + peak * 0.0005 };
            let g = if self.env > 0.97 { 0.97 / self.env } else { 1.0 };
            l = (l * g).clamp(-1.0, 1.0);
            r = (r * g).clamp(-1.0, 1.0);
            frame[0] = l;
            frame[1] = r;
            self.vu[2] = self.vu[2].max(l.abs().max(r.abs()));
            if let Some(c) = cue.get_mut(k * 2..k * 2 + 2) {
                let pa = if self.a.pfl { 1.0 } else { 0.0 };
                let pb = if self.b.pfl { 1.0 } else { 0.0 };
                c[0] = ((al * pa + bl * pb) * 0.8).clamp(-1.0, 1.0);
                c[1] = ((ar * pa + br * pb) * 0.8).clamp(-1.0, 1.0);
            }
            self.clock += 1;
        }
        self.vu[0] = self.a.peak;
        self.vu[1] = self.b.peak;
    }

    /// Lit et remet à zéro les crêtes (vumètres).
    pub fn take_vu(&mut self) -> [f32; 3] {
        let v = self.vu;
        self.vu = [0.0; 3];
        self.a.peak = 0.0;
        self.b.peak = 0.0;
        v
    }
}

/// Réglages des voies au départ d'une transition (pour la rejouer à l'identique).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Channels {
    pub a: Channel,
    pub b: Channel,
    pub xfader: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Morceau de clics : un clic court à chaque temps.
    fn clicks(bpm: f64, offset: f64, secs: f64) -> Track {
        let n = (secs * R) as usize;
        let mut v = vec![0.0f32; n * 2];
        let beat = 60.0 / bpm;
        let mut t = offset;
        while t < secs {
            let i = (t * R) as usize;
            for k in 0..40 {
                if i + k < n {
                    v[(i + k) * 2] = 0.9;
                    v[(i + k) * 2 + 1] = 0.9;
                }
            }
            t += beat;
        }
        Track { id: 1, src: Arc::new(v), grid: Some(Grid { start: offset, bpm, source: 0 }), start: 0, end: n, fade_in: None, fade_out: None, memory: vec![], key: None }
    }

    #[test]
    fn synchro_tenue_sur_32_mesures() {
        let mut d = Desk::default();
        d.a.load(clicks(124.0, 0.12, 120.0));
        d.b.load(clicks(127.0, 0.31, 120.0));
        d.a.pos = 10.0;
        d.b.pos = 5.0;
        assert!(d.sync('b'));
        // Même tempo, tampon de B recalculé au tempo (sans tonalité gardée : exact).
        let tb = d.b.tempo;
        let buf = stretch(&d.b.track.as_ref().unwrap().src, tb, false).unwrap();
        d.b.buf = Arc::new(buf);
        d.b.buf_tempo = tb;
        d.a.playing = true;
        d.b.playing = true;
        // 32 mesures de A : les phases restent alignées à quelques millisecondes près.
        let bar = 4.0 * 60.0 / 124.0;
        let frames = (32.0 * bar * R) as usize;
        let mut out = vec![0.0; 2 * 1024];
        let mut cue = vec![0.0; 2 * 1024];
        let mut done = 0;
        while done < frames {
            d.render(&mut out, &mut cue);
            done += 1024;
            let pa = d.a.phase_at(d.a.pos).unwrap();
            let pb = d.b.phase_at(d.b.pos).unwrap();
            let mut diff = (pa - pb).abs();
            diff = diff.min(1.0 - diff);
            let ms = diff * 60_000.0 / 124.0;
            assert!(ms < 3.0, "décalage de {ms:.2} ms après {done} trames");
        }
    }

    #[test]
    fn tempo_sans_changer_la_tonalite() {
        // Son de test à 440 Hz, accéléré de 6 % avec la tonalité gardée.
        let n = (4.0 * R) as usize;
        let src: Vec<f32> = (0..n).flat_map(|i| {
            let v = (i as f64 / R * 440.0 * std::f64::consts::TAU).sin() as f32 * 0.5;
            [v, v]
        })
        .collect();
        let t0 = std::time::Instant::now();
        let out = stretch(&src, 1.06, true).unwrap();
        eprintln!("4 s étirées en {:?}", t0.elapsed());
        let frames = out.len() / 2;
        assert!(((frames as f64 / n as f64) - 1.0 / 1.06).abs() < 0.03, "durée {frames} pour {n}");
        // Fréquence mesurée par les passages par zéro, au milieu (hors bords).
        let mid: Vec<f32> = out.chunks(2).map(|f| f[0]).skip(frames / 4).take(frames / 2).collect();
        let zc = mid.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f64;
        let hz = zc / (mid.len() as f64 / R);
        assert!((hz - 440.0).abs() < 440.0 * 0.01, "fréquence {hz:.1} Hz");
        // Sans verrouillage, la tonalité monte avec le tempo.
        let up = stretch(&src, 1.06, false).unwrap();
        let mid: Vec<f32> = up.chunks(2).map(|f| f[0]).collect();
        let zc = mid.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count() as f64;
        assert!(((zc / (mid.len() as f64 / R)) - 466.4).abs() < 5.0);
    }

    #[test]
    fn rejouer_donne_la_meme_transition() {
        let render = |d: &mut Desk, secs: f64| -> Vec<f32> {
            let n = (secs * R) as usize;
            let mut all = vec![0.0; n * 2];
            let mut cue = vec![0.0; n * 2];
            d.render(&mut all, &mut cue);
            all
        };
        let mut d = Desk::default();
        let mut a = clicks(124.0, 0.0, 90.0);
        a.fade_out = Some(40.0);
        d.a.load(a);
        d.b.load(clicks(124.0, 0.05, 90.0));
        assert!(d.prepare(8));
        let start = Channels { a: d.a.ch, b: d.b.ch, xfader: d.xfader };
        let (pa, pb) = (d.a.pos, d.b.pos);
        // Enregistrement des gestes : crossfader et coupure des basses.
        d.recording = true;
        d.replay_from(pa, pb, &start);
        let mut first = render(&mut d, 2.0);
        d.set("xfader", 0.0);
        d.set("b.low", 0.0);
        first.extend(render(&mut d, 2.0));
        d.set("xfader", 1.0);
        d.set("a.filter", 0.6);
        first.extend(render(&mut d, 3.0));
        d.recording = false;
        assert_eq!(d.gestures.len(), 4);
        // Rejouer : même départ, mêmes gestes, même son à l'échantillon près.
        d.replay_from(pa, pb, &start);
        let again = render(&mut d, 7.0);
        assert_eq!(first.len(), again.len());
        assert!(first.iter().zip(&again).all(|(x, y)| (x - y).abs() < 1e-6), "rendu différent");
    }

    #[test]
    fn points_suggeres() {
        let mut t = clicks(128.0, 0.5, 300.0);
        t.memory = vec![1.0, 200.0];
        assert_eq!(t.exit_point(), 200.0);
        assert_eq!(t.entry_point(), 1.0);
        t.memory.clear();
        let e = t.entry_point();
        assert!((e - 0.5).abs() < 1e-9, "premier temps : {e}");
        t.fade_out = Some(250.0);
        assert_eq!(t.exit_point(), 250.0);
    }
}
