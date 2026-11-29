//! Langue et paroles d'un morceau, avec le modèle libre Whisper « small » (OpenAI, licence
//! MIT ; conversion ONNX quantifiée publiée par onnx-community, licence Apache 2.0),
//! exécuté sur l'ordinateur par le moteur ONNX Runtime déjà utilisé pour la séparation.
//!
//! Rien n'est fourni avec l'installateur : les fichiers (~250 Mo) sont téléchargés à la
//! première utilisation, avec l'accord de l'utilisateur, et vérifiés par leur empreinte.
//!
//! Traitement : la voix est d'abord isolée (séparation Demucs), ramenée en mono 16 kHz,
//! découpée en passages de 30 s ; les passages sans voix sont sautés. La langue est
//! reconnue sur les passages où la voix est la plus forte, puis chaque passage est
//! retranscrit (décodage glouton, sans horodatage). Les passages douteux (probabilité
//! « pas de parole » élevée, confiance faible, boucles de répétition, phrases parasites
//! connues du modèle) sont écartés : sur du chant, mieux vaut moins de texte que du faux.
//! Le fichier audio n'est jamais modifié (lecture seule).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rustfft::{num_complex::Complex, FftPlanner};
use serde::Serialize;

use crate::audio::decode::Decoder;
use crate::remaster::dsp::Biquad;

const BASE: &str = "https://huggingface.co/onnx-community/whisper-small/resolve/main/";

struct Asset {
    name: &'static str,
    remote: &'static str,
    size: u64,
    sha256: &'static str,
}

const ASSETS: [Asset; 3] = [
    Asset { name: "encoder.onnx", remote: "onnx/encoder_model_quantized.onnx", size: 92_326_160, sha256: "a43a83f3c5361cd591cfa7c36f14b43cf7cb22f47a415cc14a8d557be800fa92" },
    Asset { name: "decoder.onnx", remote: "onnx/decoder_model_quantized.onnx", size: 155_989_346, sha256: "0486afa8eb464bf2210d07aca0cb3f5d91d3f2f01cbe47f9f1e6ff9122abaaf6" },
    Asset { name: "vocab.json", remote: "vocab.json", size: 1_036_584, sha256: "50d6a919f0a0601d56a04eb583c780d18553aa388254ba3158eb6a00f13e2c1a" },
];

/// Taille totale à télécharger (octets).
pub fn download_bytes() -> u64 {
    ASSETS.iter().map(|a| a.size).sum()
}

pub fn dir(data_dir: &Path) -> PathBuf {
    data_dir.join("lyrics")
}

/// Fichiers du modèle présents (la taille suffit ici ; l'empreinte est vérifiée au téléchargement).
pub fn installed(data_dir: &Path) -> bool {
    let d = dir(data_dir);
    ASSETS.iter().all(|a| std::fs::metadata(d.join(a.name)).map(|m| m.len() == a.size).unwrap_or(false))
}

/// Télécharge et vérifie les fichiers manquants. `progress(fait, total)` en octets.
pub fn install(data_dir: &Path, cancelled: impl Fn() -> bool, progress: impl Fn(u64, u64)) -> Result<(), String> {
    let d = dir(data_dir);
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let ag = super::stems::agent();
    let total = download_bytes();
    let mut done = 0u64;
    for a in &ASSETS {
        let dest = d.join(a.name);
        let ok = std::fs::metadata(&dest).map(|m| m.len() == a.size).unwrap_or(false) && super::stems::sha256_file(&dest).as_deref() == Some(a.sha256);
        if !ok {
            let url = format!("{BASE}{}", a.remote);
            super::stems::download_verified(&ag, &url, &dest, a.size, a.sha256, &cancelled, |got| progress(done + got, total))?;
        }
        done += a.size;
        progress(done, total);
    }
    Ok(())
}

// =====================================================================
// Spectre « mel » de Whisper
// =====================================================================

pub const RATE: usize = 16_000;
const N_FFT: usize = 400;
const HOP: usize = 160;
const N_MELS: usize = 80;
/// 30 s à 16 kHz : la fenêtre du modèle.
pub const CHUNK: usize = 480_000;
const FRAMES: usize = 3000;

fn hz_to_mel(f: f64) -> f64 {
    // Échelle « Slaney » (celle de librosa par défaut, utilisée par Whisper).
    let f_sp = 200.0 / 3.0;
    if f >= 1000.0 {
        15.0 + (f / 1000.0).ln() / (6.4f64.ln() / 27.0)
    } else {
        f / f_sp
    }
}

fn mel_to_hz(m: f64) -> f64 {
    let f_sp = 200.0 / 3.0;
    if m >= 15.0 {
        1000.0 * ((m - 15.0) * (6.4f64.ln() / 27.0)).exp()
    } else {
        m * f_sp
    }
}

/// Banc de 80 filtres triangulaires (normalisation « Slaney ») sur les 201 raies de la TFD.
fn mel_filters() -> Vec<f32> {
    let bins = N_FFT / 2 + 1;
    let fft_f: Vec<f64> = (0..bins).map(|i| i as f64 * (RATE as f64 / 2.0) / (bins - 1) as f64).collect();
    let (m0, m1) = (hz_to_mel(0.0), hz_to_mel(8000.0));
    let pts: Vec<f64> = (0..N_MELS + 2).map(|i| mel_to_hz(m0 + (m1 - m0) * i as f64 / (N_MELS + 1) as f64)).collect();
    let mut w = vec![0f32; N_MELS * bins];
    for m in 0..N_MELS {
        let enorm = 2.0 / (pts[m + 2] - pts[m]);
        for (k, f) in fft_f.iter().enumerate() {
            let lower = (f - pts[m]) / (pts[m + 1] - pts[m]);
            let upper = (pts[m + 2] - f) / (pts[m + 2] - pts[m + 1]);
            w[m * bins + k] = (lower.min(upper).max(0.0) * enorm) as f32;
        }
    }
    w
}

/// Spectre log-mel d'un passage (≤ 30 s, complété par du silence) : [80][3000].
pub fn log_mel(samples: &[f32]) -> Vec<f32> {
    let bins = N_FFT / 2 + 1;
    let mut x = vec![0f32; CHUNK];
    let n = samples.len().min(CHUNK);
    x[..n].copy_from_slice(&samples[..n]);
    // TFCT centrée : bord « miroir » de N_FFT/2 de chaque côté.
    let pad = N_FFT / 2;
    let mut sig = Vec::with_capacity(CHUNK + 2 * pad);
    sig.extend((1..=pad).rev().map(|i| x[i]));
    sig.extend_from_slice(&x);
    sig.extend((CHUNK - pad - 1..CHUNK - 1).rev().map(|i| x[i]));
    let win: Vec<f32> = (0..N_FFT).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / N_FFT as f32).cos()).collect();
    let filters = mel_filters();
    let mut planner = FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(N_FFT);
    let mut buf = vec![Complex::new(0f32, 0.0); N_FFT];
    let mut power = vec![0f32; bins];
    let mut mel = vec![0f32; N_MELS * FRAMES];
    for fr in 0..FRAMES {
        let s = fr * HOP;
        for i in 0..N_FFT {
            buf[i] = Complex::new(sig[s + i] * win[i], 0.0);
        }
        fft.process(&mut buf);
        for k in 0..bins {
            power[k] = buf[k].norm_sqr();
        }
        for m in 0..N_MELS {
            let row = &filters[m * bins..(m + 1) * bins];
            let v: f32 = row.iter().zip(&power).map(|(a, b)| a * b).sum();
            mel[m * FRAMES + fr] = v.max(1e-10).log10();
        }
    }
    let max = mel.iter().cloned().fold(f32::MIN, f32::max);
    for v in mel.iter_mut() {
        *v = (v.max(max - 8.0) + 4.0) / 4.0;
    }
    mel
}

// =====================================================================
// Modèle
// =====================================================================

const EOT: i64 = 50257;
const SOT: i64 = 50258;
const LANG0: i64 = 50259;
const TRANSCRIBE: i64 = 50359;
const NO_SPEECH: i64 = 50362;
const NO_TIMESTAMPS: i64 = 50363;
/// Codes des 99 langues, dans l'ordre de leurs jetons (50259 à 50357).
pub const LANGS: [&str; 99] = [
    "en", "zh", "de", "es", "ru", "ko", "fr", "ja", "pt", "tr", "pl", "ca", "nl", "ar", "sv", "it", "id", "hi", "fi", "vi", "he", "uk", "el", "ms", "cs", "ro", "da", "hu", "ta", "no", "th", "ur", "hr", "bg", "lt", "la", "mi", "ml", "cy", "sk", "te", "fa", "lv", "bn", "sr", "az", "sl", "kn", "et", "mk", "br", "eu", "is", "hy", "ne", "mn", "bs", "kk", "sq", "sw", "gl", "mr", "pa", "si", "km", "sn", "yo", "so", "af", "oc", "ka", "be", "tg", "sd", "gu", "am", "yi", "lo", "uz", "fo", "ht", "ps", "tk", "nn", "mt", "sa", "lb", "my", "bo", "tl", "mg", "as", "tt", "haw", "ln", "ha", "ba", "jw", "su",
];
/// Jetons interdits par la configuration d'origine (ponctuation de sous-titres, notes…).
const SUPPRESS: [i64; 82] = [
    1, 2, 7, 8, 9, 10, 14, 25, 26, 27, 28, 29, 31, 58, 59, 60, 61, 62, 63, 90, 91, 92, 93, 359, 503, 522, 542, 873, 893, 902, 918, 922, 931, 1350, 1853, 1982, 2460, 2627, 3246, 3253, 3268, 3536, 3846, 3961, 4183, 4667, 6585, 6647, 7273, 9061, 9383, 10428, 10929, 11938, 12033, 12331, 12562, 13793, 14157, 14635, 15265, 15618, 16553, 16604, 18362, 18956, 20075, 21675, 22520, 26130, 26161, 26435, 28279, 29464, 31650, 32302, 32470, 36865, 42863, 47425, 49870, 50254,
];
const MAX_TOKENS: usize = 200;

pub struct Engine {
    enc: ort::session::Session,
    dec: ort::session::Session,
    /// Octets de chaque jeton de texte (indice = numéro du jeton).
    vocab: Vec<Vec<u8>>,
}

/// Table inverse du codage « octets → caractères » de GPT-2 (utilisé par le vocabulaire).
fn byte_decoder() -> HashMap<char, u8> {
    let mut bs: Vec<u32> = ('!' as u32..='~' as u32).chain('¡' as u32..='¬' as u32).chain('®' as u32..='ÿ' as u32).collect();
    let mut cs = bs.clone();
    let mut n = 0;
    for b in 0..256u32 {
        if !bs.contains(&b) {
            bs.push(b);
            cs.push(256 + n);
            n += 1;
        }
    }
    bs.iter().zip(&cs).map(|(b, c)| (char::from_u32(*c).unwrap_or('?'), *b as u8)).collect()
}

fn build_session(path: &Path) -> Result<ort::session::Session, String> {
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    ort::session::Session::builder()
        .map_err(|e| e.to_string())?
        .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Level3)
        .map_err(|e| e.to_string())?
        .with_intra_threads(threads)
        .map_err(|e| e.to_string())?
        .commit_from_file(path)
        .map_err(|e| e.to_string())
}

impl Engine {
    /// Charge le modèle depuis `model_dir` (le moteur ONNX Runtime doit être chargé).
    pub fn load(model_dir: &Path) -> Result<Engine, String> {
        let raw = std::fs::read_to_string(model_dir.join("vocab.json")).map_err(|e| e.to_string())?;
        let map: HashMap<String, usize> = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
        let bd = byte_decoder();
        let mut vocab = vec![Vec::new(); map.values().max().copied().unwrap_or(0) + 1];
        for (tok, id) in map {
            vocab[id] = tok.chars().map(|c| bd.get(&c).copied().unwrap_or(b'?')).collect();
        }
        Ok(Engine { enc: build_session(&model_dir.join("encoder.onnx"))?, dec: build_session(&model_dir.join("decoder.onnx"))?, vocab })
    }

    /// Encodeur : spectre [80][3000] → états cachés (et leur forme).
    fn encode(&mut self, mel: &[f32]) -> Result<(Vec<f32>, Vec<usize>), String> {
        let t = ort::value::TensorRef::from_array_view(([1usize, N_MELS, FRAMES], mel)).map_err(|e| e.to_string())?;
        let mut outs = self.enc.run(ort::inputs!["input_features" => t]).map_err(|e| e.to_string())?;
        let o = outs.remove("last_hidden_state").ok_or("sortie de l'encodeur absente")?;
        let (shape, data) = o.try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
        Ok((data.to_vec(), shape.iter().map(|d| *d as usize).collect()))
    }

    /// Scores du jeton suivant pour chaque position de `ids` : [len][vocabulaire].
    fn logits(&mut self, ids: &[i64], enc: &[f32], shape: &[usize]) -> Result<(Vec<f32>, usize), String> {
        let i = ort::value::TensorRef::from_array_view(([1usize, ids.len()], ids)).map_err(|e| e.to_string())?;
        let e = ort::value::TensorRef::from_array_view(([shape[0], shape[1], shape[2]], enc)).map_err(|e| e.to_string())?;
        let mut outs = self.dec.run(ort::inputs!["input_ids" => i, "encoder_hidden_states" => e]).map_err(|e| e.to_string())?;
        let o = outs.remove("logits").ok_or("sortie du décodeur absente")?;
        let (sh, data) = o.try_extract_tensor::<f32>().map_err(|e| e.to_string())?;
        let v = *sh.last().unwrap_or(&0) as usize;
        Ok((data.to_vec(), v))
    }

    /// Probabilité de chaque langue (somme 1) pour un passage encodé.
    fn languages(&mut self, enc: &[f32], shape: &[usize]) -> Result<Vec<f32>, String> {
        let (l, _) = self.logits(&[SOT], enc, shape)?;
        let row: Vec<f32> = (0..LANGS.len()).map(|k| l[(LANG0 as usize) + k]).collect();
        Ok(softmax(&row))
    }

    /// Retranscrit un passage encodé dans la langue `lang` (indice dans `LANGS`).
    fn transcribe(&mut self, enc: &[f32], shape: &[usize], lang: usize) -> Result<Piece, String> {
        let mut ids = vec![SOT, LANG0 + lang as i64, TRANSCRIBE, NO_TIMESTAMPS];
        let prompt = ids.len();
        let mut logprob = 0f64;
        let mut no_speech = 0f32;
        for step in 0..MAX_TOKENS {
            let (l, v) = self.logits(&ids, enc, shape)?;
            if step == 0 {
                // « Pas de parole » : jugé juste après le début de transcription.
                let first = softmax(&l[..v]);
                no_speech = first.get(NO_SPEECH as usize).copied().unwrap_or(0.0);
            }
            let mut row = l[(ids.len() - 1) * v..ids.len() * v].to_vec();
            for &t in &SUPPRESS {
                row[t as usize] = f32::NEG_INFINITY;
            }
            // Jetons spéciaux interdits (sauf la fin), et ni espace ni fin en premier jeton.
            for x in row.iter_mut().skip(EOT as usize + 1) {
                *x = f32::NEG_INFINITY;
            }
            if step == 0 {
                row[220] = f32::NEG_INFINITY;
                row[EOT as usize] = f32::NEG_INFINITY;
            }
            let (best, _) = row.iter().enumerate().fold((0usize, f32::MIN), |m, (i, x)| if *x > m.1 { (i, *x) } else { m });
            let p = softmax(&row);
            logprob += (p[best].max(1e-12) as f64).ln();
            if best as i64 == EOT {
                break;
            }
            ids.push(best as i64);
            if looping(&ids[prompt..]) {
                break;
            }
        }
        let toks = &ids[prompt..];
        let mut bytes = Vec::new();
        for t in toks {
            if let Some(b) = self.vocab.get(*t as usize) {
                bytes.extend_from_slice(b);
            }
        }
        let n = toks.len().max(1) as f64;
        Ok(Piece { text: String::from_utf8_lossy(&bytes).trim().to_string(), avg_logprob: logprob / n, no_speech, looped: looping(toks) })
    }
}

fn softmax(x: &[f32]) -> Vec<f32> {
    let m = x.iter().cloned().fold(f32::MIN, f32::max);
    let e: Vec<f32> = x.iter().map(|v| (v - m).exp()).collect();
    let s: f32 = e.iter().sum();
    e.into_iter().map(|v| v / s.max(1e-30)).collect()
}

/// Boucle de répétition (défaut connu de Whisper sur la musique) : la même suite de 1 à 6
/// jetons répétée au moins 4 fois à la fin.
fn looping(toks: &[i64]) -> bool {
    (1..=6).any(|k| {
        let reps = 4;
        toks.len() >= k * reps && (1..reps).all(|r| toks[toks.len() - k..] == toks[toks.len() - (r + 1) * k..toks.len() - r * k])
    })
}

struct Piece {
    text: String,
    avg_logprob: f64,
    no_speech: f32,
    looped: bool,
}

/// Phrases que Whisper invente sur de la musique sans parole (génériques de sous-titres…).
const PHANTOMS: [&str; 14] = [
    "amara.org",
    "sous-titr",
    "merci d'avoir regardé",
    "merci de votre attention",
    "thanks for watching",
    "thank you for watching",
    "subtitles by",
    "subscribe",
    "abonnez-vous",
    "untertitel",
    "www.",
    "♪",
    "[musique]",
    "(musique)",
];

fn keep(p: &Piece) -> bool {
    let low = p.text.to_lowercase();
    !p.text.is_empty()
        && !p.looped
        && !(p.no_speech > 0.6 && p.avg_logprob < -1.0)
        && p.avg_logprob > -1.2
        && !PHANTOMS.iter().any(|ph| low.contains(ph))
        && p.text.chars().any(|c| c.is_alphabetic())
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    /// Code de la langue (« fr », « en »…), absent si aucune voix exploitable.
    pub language: Option<String>,
    /// Probabilité de la langue trouvée (0 à 1).
    pub confidence: f32,
    /// Paroles retranscrites (passages séparés par « / »), vides si rien de sûr.
    pub text: String,
}

/// Langue et paroles d'un son mono 16 kHz (la voix seule de préférence).
pub fn from_samples(engine: &mut Engine, s: &[f32], cancelled: &dyn Fn() -> bool, progress: &dyn Fn(u64, u64)) -> Result<Lyrics, String> {
    let chunks: Vec<&[f32]> = s.chunks(CHUNK).filter(|c| c.len() >= RATE * 2).collect();
    let rms: Vec<f32> = chunks.iter().map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let loud = rms.iter().cloned().fold(0f32, f32::max);
    // Passages avec voix : assez forts dans l'absolu et par rapport au plus fort.
    let voiced: Vec<usize> = (0..chunks.len()).filter(|&i| rms[i] > 0.004 && rms[i] > loud * 0.15).collect();
    let none = Lyrics { language: None, confidence: 0.0, text: String::new() };
    if voiced.is_empty() {
        return Ok(none);
    }
    let total = voiced.len() as u64 + 1;
    // Langue : sur les 3 passages où la voix est la plus forte.
    let mut by_rms = voiced.clone();
    by_rms.sort_by(|a, b| rms[*b].total_cmp(&rms[*a]));
    let mut encoded: HashMap<usize, (Vec<f32>, Vec<usize>)> = HashMap::new();
    let mut probs = vec![0f32; LANGS.len()];
    for &i in by_rms.iter().take(3) {
        if cancelled() {
            return Err("annulé".into());
        }
        let (e, sh) = engine.encode(&log_mel(chunks[i]))?;
        for (k, p) in engine.languages(&e, &sh)?.into_iter().enumerate() {
            probs[k] += p;
        }
        encoded.insert(i, (e, sh));
    }
    let n = by_rms.len().min(3) as f32;
    let (lang, p) = probs.iter().enumerate().fold((0usize, 0f32), |m, (k, p)| if *p > m.1 { (k, *p) } else { m });
    progress(1, total);
    let mut parts: Vec<String> = Vec::new();
    for (done, &i) in voiced.iter().enumerate() {
        if cancelled() {
            return Err("annulé".into());
        }
        let (e, sh) = match encoded.remove(&i) {
            Some(x) => x,
            None => engine.encode(&log_mel(chunks[i]))?,
        };
        let piece = engine.transcribe(&e, &sh, lang)?;
        if keep(&piece) && parts.last() != Some(&piece.text) {
            parts.push(piece.text);
        }
        progress(done as u64 + 2, total);
    }
    let text = parts.join(" / ");
    // Aucune parole sûre : la langue seule n'est pas fiable non plus.
    if text.is_empty() {
        return Ok(none);
    }
    Ok(Lyrics { language: Some(LANGS[lang].to_string()), confidence: p / n, text })
}

/// Son d'un fichier en mono 16 kHz (filtré avant rééchantillonnage).
pub fn load_16k(path: &Path) -> Result<Vec<f32>, String> {
    let mut dec = Decoder::open(path)?;
    let ch = dec.channels.max(1) as usize;
    let rate = dec.sample_rate.max(1) as f64;
    let q = std::f64::consts::FRAC_1_SQRT_2;
    let mut lp = [Biquad::lowpass(rate, 7_200.0, q), Biquad::lowpass(rate, 7_200.0, q)];
    let mut mono = Vec::new();
    let mut buf = Vec::new();
    while dec.next_block(&mut buf)? {
        for f in buf.chunks(ch) {
            let x = f.iter().map(|v| *v as f64).sum::<f64>() / f.len() as f64;
            mono.push(lp.iter_mut().fold(x, |v, b| b.process(v)) as f32);
        }
    }
    let step = rate / RATE as f64;
    let n = (mono.len() as f64 / step) as usize;
    Ok((0..n)
        .map(|i| {
            let p = i as f64 * step;
            let k = p as usize;
            let fr = (p - k as f64) as f32;
            let a = mono.get(k).copied().unwrap_or(0.0);
            let b = mono.get(k + 1).copied().unwrap_or(a);
            a + (b - a) * fr
        })
        .collect())
}

/// Modèle chargé pendant une tâche (environ 400 Mo de mémoire), libéré ensuite.
static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

/// Libère la mémoire du modèle (fin de tâche).
pub fn release() {
    if let Ok(mut g) = ENGINE.lock() {
        *g = None;
    }
}

/// Langue et paroles d'un morceau : voix isolée (fichier de travail effacé ensuite), puis
/// transcription. `progress` : 0 à 100.
pub fn analyze(data_dir: &Path, src: &Path, cancelled: &dyn Fn() -> bool, progress: &dyn Fn(u64, u64)) -> Result<Lyrics, String> {
    let work = super::stems::dir(data_dir).join("work");
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    let voc = work.join(format!("paroles-{}.wav", std::process::id()));
    let res = (|| {
        super::stems::separate(data_dir, src, &[3], std::slice::from_ref(&voc), cancelled, |d, t| progress(d * 60 / t.max(1), 100))?;
        let s = load_16k(&voc)?;
        let mut g = ENGINE.lock().map_err(|_| "modèle occupé".to_string())?;
        if g.is_none() {
            super::stems::init_runtime(data_dir)?;
            *g = Some(Engine::load(&dir(data_dir))?);
        }
        let e = g.as_mut().ok_or("modèle indisponible")?;
        from_samples(e, &s, cancelled, &|d, t| progress(60 + d * 40 / t.max(1), 100))
    })();
    let _ = std::fs::remove_file(&voc);
    res
}

/// Longueur maximale des paroles dans le commentaire (caractères).
const MAX_COMMENT: usize = 1500;

fn shorten(t: &str, max: usize) -> String {
    if t.chars().count() <= max {
        return t.to_string();
    }
    let cut: String = t.chars().take(max).collect();
    let cut = cut.rfind(' ').map(|i| &cut[..i]).unwrap_or(&cut);
    format!("{cut}…")
}

/// Texte du commentaire : l'ancien commentaire est gardé devant (rien n'est perdu) ; une
/// transcription précédente de l'application est remplacée.
pub fn comment_with(old: Option<&str>, word: &str, lang_label: &str, text: &str) -> String {
    let keep = old
        .map(|o| match o.find(&format!("{word} (")) {
            Some(i) if o[i..].contains(") : ") => o[..i].trim_end_matches([' ', '|', '\n']).to_string(),
            _ => o.trim().to_string(),
        })
        .filter(|o| !o.is_empty() && !o.chars().all(|c| c.is_ascii_hexdigit() || c.is_whitespace()));
    let lyrics = format!("{word} ({lang_label}) : {}", shorten(text, MAX_COMMENT));
    match keep {
        Some(k) => format!("{k} | {lyrics}"),
        None => lyrics,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filtres_mel() {
        let w = mel_filters();
        assert_eq!(w.len(), 80 * 201);
        // Chaque filtre couvre au moins une raie, et ils avancent vers les aigus.
        let peak = |m: usize| (0..201).max_by(|a, b| w[m * 201 + a].total_cmp(&w[m * 201 + b])).unwrap();
        assert!((0..80).all(|m| w[m * 201..(m + 1) * 201].iter().any(|v| *v > 0.0)));
        assert!(peak(79) > peak(40) && peak(40) > peak(5));
        // Aller-retour de l'échelle.
        for f in [0.0, 500.0, 1000.0, 4000.0, 8000.0] {
            assert!((mel_to_hz(hz_to_mel(f)) - f).abs() < 1e-6);
        }
    }

    #[test]
    fn spectre_mel_borne() {
        let s: Vec<f32> = (0..RATE * 5).map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / RATE as f32).sin() * 0.3).collect();
        let m = log_mel(&s);
        assert_eq!(m.len(), 80 * 3000);
        let max = m.iter().cloned().fold(f32::MIN, f32::max);
        let min = m.iter().cloned().fold(f32::MAX, f32::min);
        assert!(max <= 1.0 + 1.5 && min >= max - 2.0 - 1e-4, "{min} {max}");
    }

    #[test]
    fn boucles_reconnues() {
        assert!(looping(&[5, 1, 2, 1, 2, 1, 2, 1, 2]));
        assert!(!looping(&[1, 2, 3, 4, 5, 6, 7, 8]));
        assert!(looping(&[9, 9, 9, 9]));
    }

    #[test]
    fn decodage_des_octets() {
        let bd = byte_decoder();
        assert_eq!(bd.len(), 256);
        assert_eq!(bd[&'Ġ'], b' '); // espace de GPT-2
        assert_eq!(bd[&'a'], b'a');
    }

    #[test]
    fn commentaire_compose() {
        assert_eq!(comment_with(None, "Paroles", "français", "la la"), "Paroles (français) : la la");
        assert_eq!(comment_with(Some("Super titre"), "Paroles", "français", "la la"), "Super titre | Paroles (français) : la la");
        // Une nouvelle transcription remplace l'ancienne, pas le reste.
        let once = comment_with(Some("Super titre"), "Paroles", "français", "la la");
        assert_eq!(comment_with(Some(&once), "Paroles", "anglais", "yeah"), "Super titre | Paroles (anglais) : yeah");
        // Données techniques d'autres logiciels (chiffres hexadécimaux) : non reprises.
        assert_eq!(comment_with(Some(" 0000021A 00000226 "), "Lyrics", "English", "yeah"), "Lyrics (English) : yeah");
        // Paroles très longues : coupées sur un mot.
        let long = "mot ".repeat(1000);
        let c = comment_with(None, "Paroles", "français", &long);
        assert!(c.chars().count() < 1600 && c.ends_with("mot…"), "{}", c.len());
    }

    /// Essai réel (modèle téléchargé) : DJLM_ORT = moteur, DJLM_WHISPER = dossier du modèle
    /// (fichiers encoder.onnx, decoder.onnx, vocab.json), DJLM_SPEECH = dossier avec fr.wav et en.wav.
    #[test]
    #[ignore]
    fn essai_reel() {
        let ort_lib = std::env::var("DJLM_ORT").unwrap();
        let model = PathBuf::from(std::env::var("DJLM_WHISPER").unwrap());
        let speech = PathBuf::from(std::env::var("DJLM_SPEECH").unwrap());
        super::super::stems::init_runtime_from(Path::new(&ort_lib)).unwrap();
        let mut e = Engine::load(&model).unwrap();
        for (file, lang) in [("fr.wav", "fr"), ("en.wav", "en")] {
            let s = load_16k(&speech.join(file)).unwrap();
            let t0 = std::time::Instant::now();
            let r = from_samples(&mut e, &s, &|| false, &|_, _| {}).unwrap();
            eprintln!("{file} : {:?} en {:?}", r, t0.elapsed());
            assert_eq!(r.language.as_deref(), Some(lang));
            assert!(!r.text.is_empty());
        }
    }

    /// Essai réel sur un morceau chanté (lecture seule) : DJLM_DATA = dossier de données de
    /// l'application (séparation installée), DJLM_TRACK = morceau, DJLM_OUT = dossier de travail.
    #[test]
    #[ignore]
    fn essai_morceau() {
        let data = PathBuf::from(std::env::var("DJLM_DATA").unwrap());
        let track = PathBuf::from(std::env::var("DJLM_TRACK").unwrap());
        let out = PathBuf::from(std::env::var("DJLM_OUT").unwrap()).join("voix.wav");
        let model = PathBuf::from(std::env::var("DJLM_WHISPER").unwrap());
        super::super::stems::init_runtime(&data).unwrap();
        let t0 = std::time::Instant::now();
        super::super::stems::separate(&data, &track, &[3], std::slice::from_ref(&out), || false, |_, _| {}).unwrap();
        let t1 = t0.elapsed();
        let mut e = Engine::load(&model).unwrap();
        let r = from_samples(&mut e, &load_16k(&out).unwrap(), &|| false, &|_, _| {}).unwrap();
        eprintln!("séparation {t1:?}, total {:?}\n{r:?}", t0.elapsed());
    }
}
