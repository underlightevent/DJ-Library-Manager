//! Essai d'un enchaînement (phase 8) : la fin du morceau A, puis le début du morceau B
//! mélangé sur quelques mesures, les deux morceaux joués au « BPM du mélange » (comme des
//! platines sans « master tempo » : la hauteur suit), calés sur les grilles des deux morceaux.
//! Calage automatique (début de l'outro de A, premier temps de B) ou manuel (mesure de A où
//! commence le mélange, mesure de B qui entre, décalage fin en ms). Après le mélange, B rejoint
//! en douceur le « BPM après » (8 mesures). Écoute seulement : rien n'est enregistré.

use serde::Deserialize;

use std::collections::VecDeque;
use std::num::NonZero;
use std::path::PathBuf;
use std::time::Duration;

use rodio::source::SeekError;
use rodio::{ChannelCount, SampleRate, Source};
use serde::Serialize;

use super::structure::Structure;
use crate::audio::decode::Decoder;

/// Écart de tempo maximal accepté (±16 %, la plage large des platines).
pub const MAX_PITCH: f64 = 0.16;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Vitesse de A (BPM du mélange / BPM de A).
    pub a_speed: f64,
    /// Mesure de A où commence le mélange, mesure de B qui entre (calage retenu).
    pub mix_bar: f64,
    pub b_bar: f64,
    /// Tempo pendant le mélange et après (B rejoint ce tempo sur 8 mesures).
    pub mix_bpm: f64,
    pub after_bpm: f64,
    /// Vitesse finale de B (après la transition de tempo) et durée de cette transition (ms
    /// d'écoute).
    pub b_after_speed: f64,
    pub glide_ms: f64,
    /// Début du mélange dans l'écoute (ms).
    pub mix_out_ms: f64,
    #[serde(skip)]
    pub a_path: PathBuf,
    #[serde(skip)]
    pub b_path: PathBuf,
    /// Début de l'écoute dans A (ms) : quelques mesures avant le mélange.
    pub a_from_ms: f64,
    /// Début du mélange dans A (ms, sur un premier temps de mesure).
    pub mix_at_ms: f64,
    /// Durée du mélange (ms, au tempo de A).
    pub mix_ms: f64,
    /// Début de B (ms, son premier temps fort).
    pub b_from_ms: f64,
    /// Vitesse de lecture de B (1,02 = 2 % plus vite).
    pub b_speed: f64,
    /// Durée totale de l'écoute (ms).
    pub total_ms: f64,
    pub bars: usize,
    /// Échange des basses au milieu du mélange (0.9.40).
    pub bass_swap: bool,
}

/// Réglages d'un enchaînement (tous facultatifs : sans réglage, calage automatique).
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct MixOpts {
    /// Longueur du mélange en mesures (0 : 16).
    pub bars: u32,
    /// Mesure de A (depuis son premier temps) où commence le mélange.
    pub mix_bar: Option<f64>,
    /// Mesure de B (depuis son premier temps) qui entre au début du mélange.
    pub b_bar: Option<f64>,
    /// Décalage fin de B (ms, + : B plus tard).
    pub nudge_ms: f64,
    /// Tempo pendant le mélange (absent : celui de A).
    pub mix_bpm: Option<f64>,
    /// Tempo de B après le mélange (absent : celui du mélange).
    pub after_bpm: Option<f64>,
    /// Mesures de A écoutées avant le mélange (0 : 8).
    pub lead_bars: u32,
    /// « Bass swap » (0.9.40) : les basses de B restent coupées pendant la première moitié du
    /// mélange, puis celles de A sont coupées (jamais les deux en même temps).
    pub bass_swap: bool,
}

/// Tempo de `bpm` ramené le plus près de `target` (demi / double tempo compris).
fn near(bpm: f64, target: f64) -> f64 {
    let mut best = bpm;
    for f in [2.0, 0.5] {
        if ((bpm * f) / target - 1.0).abs() < (best / target - 1.0).abs() {
            best = bpm * f;
        }
    }
    best
}

/// Calcule l'enchaînement avec ses réglages.
pub fn plan_with(a_path: PathBuf, a: &Structure, b_path: PathBuf, b: &Structure, o: &MixOpts) -> Result<Plan, String> {
    let bars = if o.bars == 0 { 16 } else { o.bars.clamp(1, 128) } as usize;
    let mix_bpm = o.mix_bpm.filter(|v| *v > 20.0).unwrap_or(a.bpm);
    let a_speed = mix_bpm / near(a.bpm, mix_bpm);
    let b_speed = mix_bpm / near(b.bpm, mix_bpm);
    let after_bpm = o.after_bpm.filter(|v| *v > 20.0).unwrap_or(mix_bpm);
    let b_after_speed = after_bpm / near(b.bpm, after_bpm);
    for (s, bpm) in [(a_speed, a.bpm), (b_speed, b.bpm), (b_after_speed, b.bpm)] {
        if (s - 1.0).abs() > MAX_PITCH {
            return Err(format!("tempo {:.1} {:.1}", bpm, bpm * s));
        }
    }
    let bar_a = a.bar_ms();
    let bar_b = b.bar_ms();
    let bar_out = 240_000.0 / mix_bpm;
    let mix_out = bars as f64 * bar_out;
    // Point de mélange dans A : réglé, sinon début de l'outro s'il laisse assez de place,
    // sinon la dernière mesure qui permet un mélange complet.
    let music_end = a.duration_ms - a.tail_silence_ms;
    let mix_in_a = mix_out * a_speed;
    let last_fit = ((music_end - mix_in_a - a.first_beat_ms) / bar_a).floor().max(0.0);
    let mix_bar = match o.mix_bar {
        Some(m) => m.max(0.0),
        None => {
            let mut m = last_fit;
            if let Some(s) = a.sections.iter().find(|s| s.kind == "outro") {
                if s.start_ms + mix_in_a <= music_end + bar_a {
                    m = s.start_bar as f64;
                }
            }
            m
        }
    };
    let mix_at_ms = a.first_beat_ms + mix_bar * bar_a;
    if mix_at_ms >= a.duration_ms {
        return Err("points".into());
    }
    let lead = if o.lead_bars == 0 { 8 } else { o.lead_bars } as f64;
    let a_from_ms = (mix_at_ms - lead * bar_a).max(0.0);
    let b_bar = o.b_bar.unwrap_or(0.0).max(0.0);
    let b_from_ms = (b.first_beat_ms + b_bar * bar_b + o.nudge_ms).max(0.0);
    if b_from_ms >= b.duration_ms {
        return Err("points".into());
    }
    let mix_out_ms = (mix_at_ms - a_from_ms) / a_speed;
    // Après le mélange : transition de tempo sur 8 mesures, puis encore 8 mesures de B
    // (ou moins si B est court).
    let glide_ms = if (b_after_speed - b_speed).abs() > 1e-6 { 8.0 * 240_000.0 / ((mix_bpm + after_bpm) / 2.0) } else { 0.0 };
    let b_left_ms = b.duration_ms - b.tail_silence_ms - b_from_ms;
    let used_in_mix = mix_out * b_speed;
    let after_out = ((glide_ms + 8.0 * 240_000.0 / after_bpm).min(((b_left_ms - used_in_mix) / b_after_speed.max(b_speed)).max(0.0))).max(0.0);
    Ok(Plan {
        a_speed,
        mix_bar,
        b_bar,
        mix_bpm,
        after_bpm,
        b_after_speed,
        glide_ms: glide_ms.min(after_out),
        mix_out_ms,
        a_path,
        b_path,
        a_from_ms,
        mix_at_ms,
        mix_ms: mix_out,
        b_from_ms,
        b_speed,
        total_ms: mix_out_ms + mix_out + after_out,
        bars,
        bass_swap: o.bass_swap,
    })
}

/// Calcule l'enchaînement automatique. `bars` : longueur du mélange (16 ou 32 mesures).
/// Repères d'enchaînement d'un set (0.9.40), pour l'export vers les logiciels DJ : pour chaque
/// paire A → B, le début du mélange dans A et l'entrée de B, avec les réglages enregistrés
/// (sinon le calage automatique). Seules les analyses de structure déjà faites sont utilisées :
/// l'export n'analyse rien. Résultat : (morceau, position en ms, nom du repère).
pub fn set_marks(conn: &rusqlite::Connection, set_id: i64, ids: &[i64], short: &dyn Fn(i64) -> String) -> Vec<(i64, f64, String)> {
    let mut out = Vec::new();
    for w in ids.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (Ok(Some(sa)), Ok(Some(sb))) = (super::structure::get(conn, a), super::structure::get(conn, b)) else { continue };
        let opts: MixOpts = conn
            .query_row("SELECT opts FROM set_mixes WHERE playlist_id = ?1 AND a_id = ?2 AND b_id = ?3", [set_id, a, b], |r| r.get::<_, String>(0))
            .ok()
            .and_then(|r| serde_json::from_str(&r).ok())
            .unwrap_or_default();
        let Ok(p) = plan_with(PathBuf::new(), &sa, PathBuf::new(), &sb, &opts) else { continue };
        out.push((a, p.mix_at_ms, format!("Mix → {}", short(b))));
        out.push((b, p.b_from_ms, format!("Entrée ← {}", short(a))));
    }
    out
}

pub fn plan(a_path: PathBuf, a: &Structure, b_path: PathBuf, b: &Structure, bars: usize) -> Result<Plan, String> {
    plan_with(a_path, a, b_path, b, &MixOpts { bars: bars as u32, ..Default::default() })
}

/// Source audio de l'enchaînement (stéréo, à la fréquence de A).
pub struct MixSource {
    plan: Plan,
    a: Decoder,
    b: Decoder,
    rate: u32,
    a_buf: VecDeque<[f32; 2]>,
    a_pos: f64,
    a_step: f64,
    a_done: bool,
    /// Vitesse de B (trames de B par trame de sortie) pendant et après le mélange.
    b_step0: f64,
    b_step1: f64,
    glide_len: u64,
    /// Trames de B décodées (stéréo), position fractionnaire de lecture.
    b_buf: VecDeque<[f32; 2]>,
    b_pos: f64,
    b_step: f64,
    b_done: bool,
    /// Trame de sortie courante.
    k: u64,
    mix_k: u64,
    mix_len: u64,
    total: u64,
    pending: Option<f32>,
    block: Vec<f32>,
    /// Filtres passe-bas (séparation des basses) de A et de B, pour l'échange des basses.
    lp_a: LowPass,
    lp_b: LowPass,
}

/// Fréquence de séparation des basses (Hz) et durée du basculement (part du mélange).
const BASS_HZ: f64 = 160.0;
const SWAP_RAMP: f32 = 0.04;

/// Passe-bas du 2e ordre (Butterworth), stéréo. Basses = filtré ; le reste = signal − basses,
/// si bien que basses + reste redonne exactement le signal d'origine.
#[derive(Clone)]
struct LowPass {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z: [[f32; 2]; 2],
}

impl LowPass {
    fn new(rate: u32, hz: f64) -> LowPass {
        let w = 2.0 * std::f64::consts::PI * hz / rate.max(1) as f64;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * std::f64::consts::FRAC_1_SQRT_2);
        let a0 = 1.0 + alpha;
        LowPass {
            b0: ((1.0 - c) / 2.0 / a0) as f32,
            b1: ((1.0 - c) / a0) as f32,
            b2: ((1.0 - c) / 2.0 / a0) as f32,
            a1: (-2.0 * c / a0) as f32,
            a2: ((1.0 - alpha) / a0) as f32,
            z: [[0.0; 2]; 2],
        }
    }
    /// Basses de la trame (forme transposée directe II).
    fn low(&mut self, x: [f32; 2]) -> [f32; 2] {
        let mut y = [0.0; 2];
        for c in 0..2 {
            let v = self.b0 * x[c] + self.z[c][0];
            self.z[c][0] = self.b1 * x[c] - self.a1 * v + self.z[c][1];
            self.z[c][1] = self.b2 * x[c] - self.a2 * v;
            y[c] = v;
        }
        y
    }
    fn reset(&mut self) {
        self.z = [[0.0; 2]; 2];
    }
}

/// Garde une part `g` des basses de la trame `x`.
fn with_bass(lp: &mut LowPass, x: [f32; 2], g: f32) -> [f32; 2] {
    let l = lp.low(x);
    [x[0] - l[0] * (1.0 - g), x[1] - l[1] * (1.0 - g)]
}

fn stereo(block: &[f32], ch: usize, out: &mut VecDeque<[f32; 2]>) {
    for f in block.chunks(ch.max(1)) {
        let l = f[0];
        let r = if ch >= 2 { f[1] } else { l };
        out.push_back([l, r]);
    }
}

impl MixSource {
    pub fn new(plan: Plan) -> Result<MixSource, String> {
        let a = Decoder::open(&plan.a_path)?;
        let b = Decoder::open(&plan.b_path)?;
        let rate = a.sample_rate;
        let r = rate as f64 / 1000.0;
        let mut s = MixSource {
            mix_k: (plan.mix_out_ms * r).round() as u64,
            mix_len: (plan.mix_ms * r).round().max(1.0) as u64,
            total: (plan.total_ms * r).round() as u64,
            b_step: plan.b_speed * b.sample_rate as f64 / rate as f64,
            b_step0: plan.b_speed * b.sample_rate as f64 / rate as f64,
            b_step1: plan.b_after_speed * b.sample_rate as f64 / rate as f64,
            glide_len: (plan.glide_ms * r).round() as u64,
            a_pos: 0.0,
            a_step: plan.a_speed,
            plan,
            a,
            b,
            rate,
            a_buf: VecDeque::new(),
            a_done: false,
            b_buf: VecDeque::new(),
            b_pos: 0.0,
            b_done: false,
            k: 0,
            pending: None,
            block: Vec::new(),
            lp_a: LowPass::new(rate, BASS_HZ),
            lp_b: LowPass::new(rate, BASS_HZ),
        };
        s.seek_to(0)?;
        Ok(s)
    }

    /// Place les deux morceaux à la trame de sortie `k`.
    fn seek_to(&mut self, k: u64) -> Result<(), String> {
        let r = self.rate as f64 / 1000.0;
        self.k = k;
        self.a_buf.clear();
        self.b_buf.clear();
        self.a_done = false;
        self.b_done = false;
        self.pending = None;
        self.lp_a.reset();
        self.lp_b.reset();
        self.a.seek_exact(self.plan.a_from_ms + k as f64 / r * self.plan.a_speed)?;
        self.a_pos = 0.0;
        // Position de B (ms de B) au moment `k` : vitesse du mélange, puis transition de tempo.
        let u = k.saturating_sub(self.mix_k) as f64 / r;
        let m = self.plan.mix_ms;
        let (s0, s1, g) = (self.plan.b_speed, self.plan.b_after_speed, self.plan.glide_ms);
        let in_b = if u <= m {
            u * s0
        } else {
            let v = u - m;
            m * s0 + if g <= 0.0 { v * s1 } else if v <= g { s0 * v + (s1 - s0) * v * v / (2.0 * g) } else { s0 * g + (s1 - s0) * g / 2.0 + s1 * (v - g) }
        };
        self.b.seek_exact(self.plan.b_from_ms + in_b)?;
        self.b_pos = 0.0;
        Ok(())
    }

    /// Trame de A rééchantillonnée (vitesse du mélange).
    fn next_a(&mut self) -> [f32; 2] {
        while self.a_buf.len() < self.a_pos as usize + 2 && !self.a_done {
            match self.a.next_block(&mut self.block) {
                Ok(true) => stereo(&self.block, self.a.channels as usize, &mut self.a_buf),
                _ => self.a_done = true,
            }
        }
        let i = self.a_pos as usize;
        let f = (self.a_pos - i as f64) as f32;
        let x0 = self.a_buf.get(i).copied().unwrap_or([0.0, 0.0]);
        let x1 = self.a_buf.get(i + 1).copied().unwrap_or(x0);
        self.a_pos += self.a_step;
        let drop = (self.a_pos as usize).min(self.a_buf.len());
        if drop > 1024 {
            self.a_buf.drain(..drop);
            self.a_pos -= drop as f64;
        }
        [x0[0] + (x1[0] - x0[0]) * f, x0[1] + (x1[1] - x0[1]) * f]
    }

    /// Trame de B rééchantillonnée (interpolation linéaire).
    fn next_b(&mut self) -> [f32; 2] {
        while self.b_buf.len() < self.b_pos as usize + 2 && !self.b_done {
            match self.b.next_block(&mut self.block) {
                Ok(true) => stereo(&self.block, self.b.channels as usize, &mut self.b_buf),
                _ => self.b_done = true,
            }
        }
        let i = self.b_pos as usize;
        let f = (self.b_pos - i as f64) as f32;
        let x0 = self.b_buf.get(i).copied().unwrap_or([0.0, 0.0]);
        let x1 = self.b_buf.get(i + 1).copied().unwrap_or(x0);
        self.b_pos += self.b_step;
        // Libère ce qui est déjà joué.
        let drop = (self.b_pos as usize).min(self.b_buf.len());
        if drop > 1024 {
            self.b_buf.drain(..drop);
            self.b_pos -= drop as f64;
        }
        [x0[0] + (x1[0] - x0[0]) * f, x0[1] + (x1[1] - x0[1]) * f]
    }

    fn frame(&mut self) -> Option<[f32; 2]> {
        if self.k >= self.total {
            return None;
        }
        let k = self.k;
        self.k += 1;
        let half_pi = std::f32::consts::FRAC_PI_2;
        let in_mix = k >= self.mix_k;
        let x = if in_mix { ((k - self.mix_k) as f32 / self.mix_len as f32).min(1.0) } else { 0.0 };
        let ga = if in_mix { (x * half_pi).cos() } else { 1.0 };
        let a = if ga > 0.0 { self.next_a() } else { [0.0, 0.0] };
        if in_mix {
            // Vitesse de B : celle du mélange, puis transition de tempo vers le « BPM après ».
            let after = (k - self.mix_k).saturating_sub(self.mix_len);
            self.b_step = if after == 0 {
                self.b_step0
            } else if self.glide_len == 0 || after >= self.glide_len {
                self.b_step1
            } else {
                self.b_step0 + (self.b_step1 - self.b_step0) * after as f64 / self.glide_len as f64
            };
        }
        let (gb, mut b) = if in_mix { ((x * half_pi).sin(), self.next_b()) } else { (0.0, [0.0, 0.0]) };
        let mut a = a;
        if self.plan.bass_swap && in_mix {
            // Basculement des basses au milieu du mélange (court fondu pour éviter un clic).
            let s = ((x - 0.5) / SWAP_RAMP + 0.5).clamp(0.0, 1.0);
            a = with_bass(&mut self.lp_a, a, 1.0 - s);
            b = with_bass(&mut self.lp_b, b, s);
        }
        // Petit fondu sur la dernière demi-seconde.
        let end = ((self.total - k) as f32 / (self.rate as f32 * 0.5)).min(1.0);
        Some([(a[0] * ga + b[0] * gb) * end, (a[1] * ga + b[1] * gb) * end])
    }
}

impl Iterator for MixSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.pending.take() {
            return Some(r);
        }
        let [l, r] = self.frame()?;
        self.pending = Some(r);
        Some(l)
    }
}

impl Source for MixSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        NonZero::new(2).unwrap()
    }
    fn sample_rate(&self) -> SampleRate {
        NonZero::new(self.rate).unwrap_or(NonZero::<u32>::MIN)
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_millis(self.plan.total_ms as u64))
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let k = (pos.as_secs_f64() * self.rate as f64) as u64;
        self.seek_to(k.min(self.total)).map_err(|_| SeekError::NotSupported { underlying_source: "enchaînement" })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separation_des_basses() {
        let rate = 44_100;
        let energy = |hz: f64| {
            let mut lp = LowPass::new(rate, BASS_HZ);
            let mut e = 0.0f64;
            for n in 0..rate as usize {
                let v = (2.0 * std::f64::consts::PI * hz * n as f64 / rate as f64).sin() as f32;
                let l = lp.low([v, v]);
                if n > 4410 {
                    e += (l[0] as f64).powi(2);
                }
            }
            e / (rate as f64 - 4410.0)
        };
        assert!(energy(50.0) > 0.4, "les basses passent");
        assert!(energy(2000.0) < 0.001, "les aigus sont arrêtés");
        // Basses gardées en entier : le signal ne change pas ; sans basses : il reste les aigus.
        let mut lp = LowPass::new(rate, BASS_HZ);
        let x = [0.3, -0.2];
        assert_eq!(with_bass(&mut lp, x, 1.0), x);
    }

    #[test]
    fn enchainement_cale_sur_les_temps() {
        let dir = tempfile::tempdir().unwrap();
        let samples = crate::prep::structure::tests::club_track();
        let a = crate::testdata::write(dir.path(), "a.wav", &crate::testdata::wav_from_samples(&samples));
        let b = crate::testdata::write(dir.path(), "b.wav", &crate::testdata::wav_from_samples(&samples));
        let sa = crate::prep::structure::analyze(&a, Some(128.0)).unwrap();
        let mut sb = sa.clone();
        // B annoncé à 126 BPM : il doit être accéléré de 128 / 126.
        sb.bpm = 126.0;
        let p = plan(a.clone(), &sa, b.clone(), &sb, 16).unwrap();
        assert!((p.b_speed - 128.0 / 126.0).abs() < 1e-9);
        // Le mélange commence sur un premier temps de mesure et tient avant la fin de A.
        let bar = sa.bar_ms();
        let mix_bar = (p.mix_at_ms - sa.first_beat_ms) / bar;
        assert!((mix_bar - mix_bar.round()).abs() < 1e-6 && (46.0..=56.0).contains(&mix_bar), "{mix_bar}");
        // La source produit la durée annoncée, sans saturer.
        let src = MixSource::new(p.clone()).unwrap();
        let out: Vec<f32> = src.collect();
        assert_eq!(out.len() as f64, (p.total_ms * 44.1).round() * 2.0);
        assert!(out.iter().all(|x| x.abs() <= 1.0));
        // Réglages manuels : point de mélange, entrée de B, tempo du mélange et après.
        let o = MixOpts { bars: 8, mix_bar: Some(40.0), b_bar: Some(4.0), nudge_ms: 20.0, mix_bpm: Some(127.0), after_bpm: Some(126.0), lead_bars: 2, ..Default::default() };
        let m = plan_with(a.clone(), &sa, b.clone(), &sb, &o).unwrap();
        assert!((m.mix_at_ms - (sa.first_beat_ms + 40.0 * bar)).abs() < 1e-6);
        assert!((m.b_from_ms - (sb.first_beat_ms + 4.0 * sb.bar_ms() + 20.0)).abs() < 1e-6);
        assert!((m.a_speed - 127.0 / 128.0).abs() < 1e-9 && (m.b_speed - 127.0 / 126.0).abs() < 1e-9);
        assert!((m.b_after_speed - 1.0).abs() < 1e-9 && m.glide_ms > 0.0);
        assert!((m.mix_ms - 8.0 * 240_000.0 / 127.0).abs() < 1e-6);
        let out: Vec<f32> = MixSource::new(m.clone()).unwrap().collect();
        // Échange des basses : même durée, sans saturer.
        let bs = plan_with(a.clone(), &sa, b.clone(), &sb, &MixOpts { bass_swap: true, ..o.clone() }).unwrap();
        let out_bs: Vec<f32> = MixSource::new(bs).unwrap().collect();
        assert_eq!(out_bs.len(), out.len());
        assert!(out_bs.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        assert_eq!(out.len() as f64, (m.total_ms * 44.1).round() * 2.0);
        // Tempo trop éloigné : refusé.
        sb.bpm = 90.0;
        assert!(plan(a, &sa, b, &sb, 16).is_err());
    }
}
