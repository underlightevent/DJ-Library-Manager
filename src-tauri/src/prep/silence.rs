//! Suppression du silence au début et à la fin d'un morceau.
//!
//! Garanties :
//! - le son gardé est **identique au bit près** à celui de l'original (aucun réencodage) :
//!   WAV et AIFF sont coupés octet par octet ; FLAC est recompressé sans perte ; MP3 est coupé
//!   trame par trame (sans réencodage) ;
//! - tous les tags et la pochette sont gardés tels quels (blocs recopiés) ;
//! - le nouveau fichier est écrit à côté, relu et comparé à l'original avant de le remplacer ;
//! - l'ancien fichier n'est jamais effacé : il part en quarantaine (restaurable), sauf si
//!   l'utilisateur garde les deux (le nouveau est alors « … (Sans silence).ext »).

use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::audio::decode::Decoder;
use crate::error::AppError;
use crate::library::{index, volumes, Library};

/// Fenêtre de mesure du volume (ms).
const WIN_MS: f64 = 10.0;
/// Marge gardée avant le premier son et après le dernier (ms).
const MARGIN_MS: f64 = 10.0;
/// En dessous, la coupe n'en vaut pas la peine (ms).
pub const MIN_CUT_MS: f64 = 100.0;
/// Seuil par défaut du « son très faible » (dBFS).
pub const DEFAULT_THRESHOLD_DB: f64 = -50.0;
/// Trames MP3 gardées avant le premier son : le décodeur s'y amorce (réservoir de bits).
const MP3_PRIMING_FRAMES: usize = 3;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detection {
    pub duration_ms: f64,
    /// Silence mesuré au début et à la fin (ms).
    pub lead_ms: f64,
    pub tail_ms: f64,
    /// Ce qui sera gardé, en ms de l'original (calé sur les trames pour le MP3).
    pub keep_start_ms: f64,
    pub keep_end_ms: f64,
    /// Forme d'onde de l'original (0 à 1).
    pub peaks: Vec<f32>,
    pub format: String,
    /// Format pris en charge ; sinon la raison (clé de traduction).
    pub unsupported: Option<String>,
    /// Rien d'assez long à couper.
    pub nothing: bool,
    /// Morceau présent dans Rekordbox (ses repères seront décalés).
    pub in_rekordbox: bool,
}

/// Mesure du volume par fenêtres de 10 ms : premières et dernières fenêtres au-dessus du seuil.
struct Scan {
    rate: u32,
    frames: u64,
    first_loud: Option<u64>,
    last_loud_end: Option<u64>,
    peaks: Vec<f32>,
}

fn scan(path: &Path, threshold_db: f64) -> Result<Scan, String> {
    let mut dec = Decoder::open(path)?;
    let ch = dec.channels.max(1) as usize;
    let rate = dec.sample_rate;
    let win = ((rate as f64 * WIN_MS / 1000.0).round() as usize).max(1);
    let thr = 10f64.powf(threshold_db / 20.0);
    let (mut acc, mut n, mut peak) = (vec![0f64; ch], 0usize, 0f32);
    let (mut frames, mut first, mut last) = (0u64, None, None);
    let mut maxima: Vec<f32> = Vec::new();
    let mut buf = Vec::new();
    let close = |acc: &mut Vec<f64>, n: usize, peak: f32, start: u64, frames: u64, first: &mut Option<u64>, last: &mut Option<u64>, maxima: &mut Vec<f32>| {
        let rms = acc.iter().map(|a| (a / n.max(1) as f64).sqrt()).fold(0.0, f64::max);
        if rms > thr {
            if first.is_none() {
                *first = Some(start);
            }
            *last = Some(frames);
        }
        maxima.push(peak);
        acc.iter_mut().for_each(|a| *a = 0.0);
    };
    while dec.next_block(&mut buf)? {
        for f in buf.chunks(ch) {
            for (k, x) in f.iter().enumerate() {
                acc[k] += (*x as f64) * (*x as f64);
                peak = peak.max(x.abs());
            }
            n += 1;
            frames += 1;
            if n == win {
                close(&mut acc, n, peak, frames - n as u64, frames, &mut first, &mut last, &mut maxima);
                n = 0;
                peak = 0.0;
            }
        }
    }
    if n > 0 {
        close(&mut acc, n, peak, frames - n as u64, frames, &mut first, &mut last, &mut maxima);
    }
    // Forme d'onde réduite à 1 000 points au plus.
    let step = maxima.len().div_ceil(1000).max(1);
    let peaks = maxima.chunks(step).map(|c| c.iter().cloned().fold(0.0, f32::max).min(1.0)).collect();
    Ok(Scan { rate, frames, first_loud: first, last_loud_end: last, peaks })
}

fn ext_of(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// Formats coupés sans perte.
fn supported(ext: &str) -> bool {
    matches!(ext, "wav" | "aif" | "aiff" | "flac" | "mp3")
}

/// Trames gardées `[début, fin)` (en trames audio de l'original).
fn keep_range(s: &Scan) -> Option<(u64, u64)> {
    let margin = (s.rate as f64 * MARGIN_MS / 1000.0) as u64;
    let a = s.first_loud?.saturating_sub(margin);
    let b = (s.last_loud_end? + margin).min(s.frames);
    (b > a).then_some((a, b))
}

fn ms(frames: u64, rate: u32) -> f64 {
    frames as f64 * 1000.0 / rate.max(1) as f64
}

/// Analyse un fichier : silences, coupe prévue, forme d'onde.
pub fn detect_path(path: &Path, threshold_db: f64) -> Result<Detection, String> {
    let ext = ext_of(path);
    let s = scan(path, threshold_db)?;
    let duration_ms = ms(s.frames, s.rate);
    let (lead_ms, tail_ms) = match (s.first_loud, s.last_loud_end) {
        (Some(a), Some(b)) => (ms(a, s.rate), ms(s.frames - b, s.rate)),
        _ => (duration_ms, 0.0),
    };
    let mut d = Detection {
        duration_ms,
        lead_ms,
        tail_ms,
        keep_start_ms: 0.0,
        keep_end_ms: duration_ms,
        peaks: s.peaks.clone(),
        format: ext.clone(),
        unsupported: (!supported(&ext)).then(|| "silence.unsupported".to_string()),
        nothing: false,
        in_rekordbox: false,
    };
    let Some((a, b)) = keep_range(&s) else {
        d.nothing = true;
        return Ok(d);
    };
    let (mut a, mut b) = (a, b);
    if ext == "mp3" {
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(m) = Mp3::parse(&bytes) {
                let (fa, fb) = m.frame_range(a, b);
                a = fa as u64 * m.spf as u64;
                b = ((fb as u64) * m.spf as u64).min(s.frames);
            }
        }
    }
    d.keep_start_ms = ms(a, s.rate);
    d.keep_end_ms = ms(b, s.rate);
    d.nothing = d.keep_start_ms < MIN_CUT_MS && duration_ms - d.keep_end_ms < MIN_CUT_MS;
    Ok(d)
}

// =====================================================================
// WAV / AIFF : coupe octet par octet du bloc audio, les autres blocs recopiés
// =====================================================================

fn u16le(b: &[u8]) -> u16 {
    u16::from_le_bytes([b[0], b[1]])
}
fn u32le(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}
fn u16be(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}
fn u32be(b: &[u8]) -> u32 {
    u32::from_be_bytes([b[0], b[1], b[2], b[3]])
}

/// Blocs (identifiant, données) d'un fichier RIFF / FORM.
fn chunks(bytes: &[u8], le: bool) -> Result<Vec<([u8; 4], &[u8])>, String> {
    let mut out = Vec::new();
    let mut pos = 12usize;
    while pos + 8 <= bytes.len() {
        let id: [u8; 4] = bytes[pos..pos + 4].try_into().unwrap();
        let size = if le { u32le(&bytes[pos + 4..]) } else { u32be(&bytes[pos + 4..]) } as usize;
        let start = pos + 8;
        let end = start.checked_add(size).ok_or("bloc trop grand")?;
        if end > bytes.len() {
            // Dernier bloc tronqué (fréquent pour le bloc audio) : gardé tel quel.
            out.push((id, &bytes[start..]));
            break;
        }
        out.push((id, &bytes[start..end]));
        pos = end + (size & 1);
    }
    Ok(out)
}

fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], data: &[u8], le: bool) {
    out.extend_from_slice(id);
    let n = data.len() as u32;
    out.extend_from_slice(&if le { n.to_le_bytes() } else { n.to_be_bytes() });
    out.extend_from_slice(data);
    if data.len() & 1 == 1 {
        out.push(0);
    }
}

fn cut_wav(bytes: &[u8], a: u64, b: u64) -> Result<Vec<u8>, String> {
    if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("en-tête WAV introuvable".into());
    }
    let list = chunks(bytes, true)?;
    let fmt = list.iter().find(|(id, _)| id == b"fmt ").ok_or("bloc fmt absent")?.1;
    if fmt.len() < 16 {
        return Err("bloc fmt trop court".into());
    }
    let block = u16le(&fmt[12..]) as u64;
    if block == 0 {
        return Err("taille de trame nulle".into());
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(b"RIFF\0\0\0\0WAVE");
    let mut seen = false;
    for (id, data) in &list {
        match id {
            b"data" => {
                let total = data.len() as u64 / block;
                let (a, b) = (a.min(total), b.min(total));
                push_chunk(&mut out, id, &data[(a * block) as usize..(b * block) as usize], true);
                seen = true;
            }
            b"fact" if data.len() >= 4 => {
                let mut f = data.to_vec();
                f[0..4].copy_from_slice(&(b.saturating_sub(a) as u32).to_le_bytes());
                push_chunk(&mut out, id, &f, true);
            }
            _ => push_chunk(&mut out, id, data, true),
        }
    }
    if !seen {
        return Err("bloc audio absent".into());
    }
    let n = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&n.to_le_bytes());
    Ok(out)
}

fn cut_aiff(bytes: &[u8], a: u64, b: u64) -> Result<Vec<u8>, String> {
    if &bytes[0..4] != b"FORM" || !(&bytes[8..12] == b"AIFF" || &bytes[8..12] == b"AIFC") {
        return Err("en-tête AIFF introuvable".into());
    }
    let aifc = &bytes[8..12] == b"AIFC";
    let list = chunks(bytes, false)?;
    let comm = list.iter().find(|(id, _)| id == b"COMM").ok_or("bloc COMM absent")?.1;
    if comm.len() < 18 {
        return Err("bloc COMM trop court".into());
    }
    if aifc && comm.len() >= 22 && !matches!(&comm[18..22], b"NONE" | b"sowt" | b"twos" | b"raw " | b"fl32" | b"FL32" | b"fl64" | b"FL64" | b"in24" | b"in32") {
        return Err("AIFF compressé non pris en charge".into());
    }
    let ch = u16be(comm) as u64;
    let bits = u16be(&comm[6..]) as u64;
    let block = ch * bits.div_ceil(8);
    if block == 0 {
        return Err("taille de trame nulle".into());
    }
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(b"FORM\0\0\0\0");
    out.extend_from_slice(&bytes[8..12]);
    let mut seen = false;
    for (id, data) in &list {
        match id {
            b"COMM" => {
                let mut c = data.to_vec();
                c[2..6].copy_from_slice(&(b.saturating_sub(a) as u32).to_be_bytes());
                push_chunk(&mut out, id, &c, false);
            }
            b"SSND" if data.len() >= 8 => {
                let offset = u32be(data) as usize;
                let audio = data.get(8 + offset..).ok_or("bloc SSND abîmé")?;
                let total = audio.len() as u64 / block;
                let (a, b) = (a.min(total), b.min(total));
                let mut s = vec![0u8; 8];
                s.extend_from_slice(&audio[(a * block) as usize..(b * block) as usize]);
                push_chunk(&mut out, id, &s, false);
                seen = true;
            }
            _ => push_chunk(&mut out, id, data, false),
        }
    }
    if !seen {
        return Err("bloc audio absent".into());
    }
    let n = (out.len() - 8) as u32;
    out[4..8].copy_from_slice(&n.to_be_bytes());
    Ok(out)
}

// =====================================================================
// FLAC : son recompressé sans perte, blocs de métadonnées recopiés
// =====================================================================

/// Blocs de métadonnées (type, données) et position des trames audio.
fn flac_blocks(bytes: &[u8]) -> Result<(Vec<(u8, &[u8])>, usize), String> {
    if bytes.len() < 4 || &bytes[0..4] != b"fLaC" {
        return Err("en-tête FLAC introuvable".into());
    }
    let mut pos = 4;
    let mut out = Vec::new();
    loop {
        if pos + 4 > bytes.len() {
            return Err("métadonnées FLAC tronquées".into());
        }
        let last = bytes[pos] & 0x80 != 0;
        let kind = bytes[pos] & 0x7F;
        let len = ((bytes[pos + 1] as usize) << 16) | ((bytes[pos + 2] as usize) << 8) | bytes[pos + 3] as usize;
        let data = bytes.get(pos + 4..pos + 4 + len).ok_or("métadonnées FLAC tronquées")?;
        out.push((kind, data));
        pos += 4 + len;
        if last {
            return Ok((out, pos));
        }
    }
}

fn cut_flac(src: &Path, a: u64, b: u64, tmp: &Path) -> Result<Vec<u8>, String> {
    let orig = std::fs::read(src).map_err(|e| e.to_string())?;
    let (blocks, _) = flac_blocks(&orig)?;
    let info = blocks.iter().find(|(k, _)| *k == 0).ok_or("STREAMINFO absent")?.1;
    if info.len() < 18 {
        return Err("STREAMINFO trop court".into());
    }
    let bits = (((info[12] & 1) << 4) | (info[13] >> 4)) as u16 + 1;
    if bits != 16 && bits != 24 {
        return Err(format!("FLAC {bits} bits non pris en charge"));
    }
    crate::convert::write_flac_range(src, tmp, bits, Some((a, b)))?;
    let enc = std::fs::read(tmp).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(tmp);
    let (eblocks, frames_at) = flac_blocks(&enc)?;
    let new_info = eblocks.iter().find(|(k, _)| *k == 0).ok_or("STREAMINFO absent")?.1;
    // STREAMINFO neuf, puis les autres blocs de l'original (tags, pochette…), sauf la table de
    // saut (ses positions ne valent plus).
    let mut keep: Vec<(u8, &[u8])> = vec![(0, new_info)];
    keep.extend(blocks.iter().filter(|(k, _)| *k != 0 && *k != 3).cloned());
    let mut out = b"fLaC".to_vec();
    for (i, (k, d)) in keep.iter().enumerate() {
        let last = if i + 1 == keep.len() { 0x80 } else { 0 };
        out.push(last | k);
        out.extend_from_slice(&(d.len() as u32).to_be_bytes()[1..]);
        out.extend_from_slice(d);
    }
    out.extend_from_slice(&enc[frames_at..]);
    Ok(out)
}

// =====================================================================
// MP3 : coupe trame par trame, sans réencodage
// =====================================================================

#[derive(Debug, Clone, Copy)]
struct Frame {
    pos: usize,
    len: usize,
}

struct Mp3 {
    /// Octets avant la première trame (tag ID3v2…), recopiés tels quels.
    head: usize,
    /// Trame d'informations Xing / Info (première trame, sans son), si présente.
    info: Option<Frame>,
    frames: Vec<Frame>,
    /// Octets après la dernière trame (ID3v1, APE…), recopiés tels quels.
    tail: usize,
    spf: usize,
    /// Position du mot « Xing » / « Info » dans la trame d'informations.
    xing_at: usize,
}

fn mp3_header(b: &[u8]) -> Option<(usize, usize, bool, bool)> {
    // (longueur, échantillons par trame, MPEG-1, mono)
    if b.len() < 4 || b[0] != 0xFF || b[1] & 0xE0 != 0xE0 {
        return None;
    }
    let version = (b[1] >> 3) & 3; // 3 : MPEG-1, 2 : MPEG-2, 0 : MPEG-2.5
    let layer = (b[1] >> 1) & 3; // 1 : Layer III
    if version == 1 || layer != 1 {
        return None;
    }
    let br_i = (b[2] >> 4) as usize;
    let sr_i = ((b[2] >> 2) & 3) as usize;
    if br_i == 0 || br_i == 15 || sr_i == 3 {
        return None;
    }
    let pad = ((b[2] >> 1) & 1) as usize;
    const BR1: [usize; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
    const BR2: [usize; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let mpeg1 = version == 3;
    let sr = match version {
        3 => [44100, 48000, 32000][sr_i],
        2 => [22050, 24000, 16000][sr_i],
        _ => [11025, 12000, 8000][sr_i],
    };
    let br = if mpeg1 { BR1[br_i] } else { BR2[br_i] } * 1000;
    let len = if mpeg1 { 144 * br / sr + pad } else { 72 * br / sr + pad };
    let mono = (b[3] >> 6) == 3;
    Some((len, if mpeg1 { 1152 } else { 576 }, mpeg1, mono))
}

impl Mp3 {
    fn parse(bytes: &[u8]) -> Result<Mp3, String> {
        let mut pos = 0usize;
        if bytes.len() >= 10 && &bytes[0..3] == b"ID3" {
            let size = bytes[6..10].iter().fold(0usize, |acc, b| (acc << 7) | (*b as usize & 0x7F));
            pos = 10 + size + if bytes[5] & 0x10 != 0 { 10 } else { 0 };
        }
        // Première trame : deux en-têtes valides à la suite (évite les faux départs).
        let start = (pos..bytes.len().saturating_sub(4))
            .find(|&p| match mp3_header(&bytes[p..]) {
                Some((len, ..)) => mp3_header(bytes.get(p + len..).unwrap_or(&[])).is_some() || p + len == bytes.len(),
                None => false,
            })
            .ok_or("aucune trame MP3")?;
        let (_, spf, mpeg1, mono) = mp3_header(&bytes[start..]).unwrap();
        let mut frames = Vec::new();
        let mut p = start;
        while let Some((len, s, ..)) = mp3_header(&bytes[p..]) {
            if s != spf || p + len > bytes.len() {
                break;
            }
            frames.push(Frame { pos: p, len });
            p += len;
        }
        let xing_at = 4 + match (mpeg1, mono) {
            (true, false) => 32,
            (true, true) => 17,
            (false, false) => 17,
            (false, true) => 9,
        };
        let mut info = None;
        if let Some(f) = frames.first() {
            let tag = bytes.get(f.pos + xing_at..f.pos + xing_at + 4);
            if matches!(tag, Some(b"Xing") | Some(b"Info")) {
                info = Some(*f);
                frames.remove(0);
            } else if bytes.get(f.pos + 36..f.pos + 40) == Some(b"VBRI") {
                // En-tête VBRI (rare) : trame sans son, ses chiffres ne vaudraient plus : retirée.
                frames.remove(0);
            }
        }
        if frames.is_empty() {
            return Err("aucune trame MP3".into());
        }
        Ok(Mp3 { head: start, info, frames, tail: p, spf, xing_at })
    }

    /// Trames gardées `[début, fin)` pour garder le son des échantillons `[a, b)`, avec
    /// quelques trames d'amorce avant (le décodeur y reprend son souffle, réservoir de bits).
    fn frame_range(&self, a: u64, b: u64) -> (usize, usize) {
        let spf = self.spf as u64;
        let first = ((a / spf) as usize).saturating_sub(MP3_PRIMING_FRAMES);
        let last = (b.div_ceil(spf) as usize + 1).min(self.frames.len());
        (first.min(last), last)
    }

    fn cut(&self, bytes: &[u8], fa: usize, fb: usize) -> Vec<u8> {
        let kept = &self.frames[fa..fb];
        let music: usize = kept.iter().map(|f| f.len).sum();
        let mut out = Vec::with_capacity(bytes.len());
        out.extend_from_slice(&bytes[..self.head]);
        let info_len = self.info.map(|f| f.len).unwrap_or(0);
        if let Some(f) = self.info {
            let mut fr = bytes[f.pos..f.pos + f.len].to_vec();
            self.patch_info(&mut fr, bytes, kept, music + info_len);
            out.extend_from_slice(&fr);
        }
        for f in kept {
            out.extend_from_slice(&bytes[f.pos..f.pos + f.len]);
        }
        out.extend_from_slice(&bytes[self.tail..]);
        out
    }

    /// Met à jour la trame Xing / Info : nombre de trames, d'octets, table de saut et
    /// sommes de contrôle LAME (sinon les lecteurs afficheraient une mauvaise durée).
    fn patch_info(&self, fr: &mut [u8], bytes: &[u8], kept: &[Frame], total_bytes: usize) {
        let x = self.xing_at;
        if fr.len() < x + 8 {
            return;
        }
        let flags = u32be(&fr[x + 4..]);
        let mut p = x + 8;
        if flags & 1 != 0 && p + 4 <= fr.len() {
            fr[p..p + 4].copy_from_slice(&(kept.len() as u32).to_be_bytes());
            p += 4;
        }
        if flags & 2 != 0 && p + 4 <= fr.len() {
            fr[p..p + 4].copy_from_slice(&(total_bytes as u32).to_be_bytes());
            p += 4;
        }
        if flags & 4 != 0 && p + 100 <= fr.len() {
            // Table de saut : position (sur 256) de chaque pour-cent de la durée.
            let mut offsets = Vec::with_capacity(kept.len());
            let mut acc = fr.len();
            for f in kept {
                offsets.push(acc);
                acc += f.len;
            }
            for i in 0..100 {
                let k = (i * kept.len() / 100).min(kept.len().saturating_sub(1));
                let v = (offsets.get(k).copied().unwrap_or(0) as f64 * 256.0 / total_bytes.max(1) as f64).floor().min(255.0);
                fr[p + i] = v as u8;
            }
            p += 100;
        }
        if flags & 8 != 0 {
            p += 4;
        }
        // Étiquette LAME (36 octets) : longueur et CRC de la musique, CRC de l'étiquette.
        if p + 36 <= fr.len() && (&fr[p..p + 4] == b"LAME" || &fr[p..p + 4] == b"Lavf" || &fr[p..p + 4] == b"Lavc") {
            fr[p + 28..p + 32].copy_from_slice(&(total_bytes as u32).to_be_bytes());
            let mut crc = 0u16;
            for f in kept {
                crc = crc16(crc, &bytes[f.pos..f.pos + f.len]);
            }
            fr[p + 32..p + 34].copy_from_slice(&crc.to_be_bytes());
            if p + 34 >= 190 {
                let tag_crc = crc16(0, &fr[..190]);
                fr[p + 34..p + 36].copy_from_slice(&tag_crc.to_be_bytes());
            }
        }
    }
}

/// CRC-16 utilisé par l'étiquette LAME (polynôme 0x8005, réfléchi).
fn crc16(mut crc: u16, data: &[u8]) -> u16 {
    for &b in data {
        crc ^= b as u16;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xA001 } else { crc >> 1 };
        }
    }
    crc
}

// =====================================================================
// Vérification : le son gardé est celui de l'original
// =====================================================================

/// Tous les échantillons décodés (entrelacés).
fn decode_all(path: &Path) -> Result<(Vec<f32>, u16), String> {
    let mut d = Decoder::open(path)?;
    let mut out = Vec::new();
    let mut buf = Vec::new();
    while d.next_block(&mut buf)? {
        out.extend_from_slice(&buf);
    }
    Ok((out, d.channels.max(1)))
}

/// Le son de `new` est celui de `orig` à partir de la trame `a`. `skip` : trames du début de
/// `new` non comparées (amorce du décodeur MP3). `exact_len` : longueur attendue `b - a`.
fn verify(orig: &Path, new: &Path, a: u64, b: u64, skip: u64, exact_len: bool) -> Result<(), String> {
    let (o, ch) = decode_all(orig)?;
    let (n, ch2) = decode_all(new)?;
    if ch != ch2 {
        return Err("nombre de voies différent".into());
    }
    let ch = ch as u64;
    let want = (b - a) * ch;
    let got = n.len() as u64;
    if exact_len && got != want {
        return Err(format!("longueur différente ({got} au lieu de {want})"));
    }
    if !exact_len && (got as i64 - want as i64).unsigned_abs() > 4 * 1152 * ch {
        return Err("longueur très différente".into());
    }
    let from = (skip * ch) as usize;
    let len = (got.min(want) as usize).min(o.len().saturating_sub((a * ch) as usize));
    for k in from..len {
        if n[k] != o[(a * ch) as usize + k] {
            return Err(format!("échantillon {} différent", k as u64 / ch));
        }
    }
    if len <= from && b > a + skip {
        return Err("rien à comparer".into());
    }
    Ok(())
}

/// Écrit dans `dst` le fichier coupé (même format, tags recopiés), vérifié.
/// Renvoie les trames réellement gardées `[a, b)`.
fn write_cut(src: &Path, dst: &Path, threshold_db: f64) -> Result<(u64, u64), String> {
    let ext = ext_of(src);
    if !supported(&ext) {
        return Err("format non pris en charge".into());
    }
    let s = scan(src, threshold_db)?;
    let (a, b) = keep_range(&s).ok_or("le morceau est entièrement silencieux")?;
    let (bytes_out, a, b, skip, exact) = match ext.as_str() {
        "wav" => {
            let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
            (cut_wav(&bytes, a, b)?, a, b, 0, true)
        }
        "aif" | "aiff" => {
            let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
            (cut_aiff(&bytes, a, b)?, a, b, 0, true)
        }
        "flac" => {
            let tmp = dst.with_extension("encodage.flac");
            (cut_flac(src, a, b, &tmp)?, a, b, 0, true)
        }
        _ => {
            let bytes = std::fs::read(src).map_err(|e| e.to_string())?;
            let m = Mp3::parse(&bytes)?;
            let (fa, fb) = m.frame_range(a, b);
            let spf = m.spf as u64;
            let a2 = fa as u64 * spf;
            let b2 = fb as u64 * spf;
            (m.cut(&bytes, fa, fb), a2, b2, MP3_PRIMING_FRAMES as u64 * spf, false)
        }
    };
    {
        use std::io::Write;
        let mut f = std::fs::File::create(dst).map_err(|e| e.to_string())?;
        f.write_all(&bytes_out).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
    }
    if let Err(e) = verify(src, dst, a, b, skip, exact) {
        let _ = std::fs::remove_file(dst);
        return Err(format!("vérification du son : {e}"));
    }
    // Les tags doivent rester lisibles.
    if let Err(e) = crate::tags::read::read_file(dst, &[]) {
        let _ = std::fs::remove_file(dst);
        return Err(format!("relecture des tags : {e}"));
    }
    Ok((a, b))
}

// =====================================================================
// Bibliothèque
// =====================================================================

struct TrackLoc {
    vol: i64,
    root_id: Option<i64>,
    rel: String,
    root_rel: String,
    mount: PathBuf,
}

fn locate(lib: &Library, conn: &Connection, id: i64) -> Result<TrackLoc, AppError> {
    let (vol, root_id, rel, root_rel): (i64, Option<i64>, String, Option<String>) = conn.query_row(
        "SELECT t.volume_id, t.root_id, t.rel_path, r.rel_path FROM tracks t
         LEFT JOIN roots r ON r.id = t.root_id AND r.volume_id = t.volume_id WHERE t.id = ?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    let mount = lib.mounts().get(&vol).cloned().ok_or(AppError::Offline)?;
    Ok(TrackLoc { vol, root_id, rel, root_rel: root_rel.unwrap_or_default(), mount })
}

/// Analyse le morceau `id` (silences, coupe prévue).
pub fn detect(lib: &Library, conn: &Connection, id: i64, threshold_db: f64) -> Result<Detection, AppError> {
    let loc = locate(lib, conn, id)?;
    let path = volumes::join_rel(&loc.mount, &loc.rel);
    let mut d = detect_path(&path, threshold_db).map_err(|e| AppError::Io(std::io::Error::other(e)))?;
    d.in_rekordbox = crate::rekordbox::in_rekordbox(conn, id);
    Ok(d)
}

/// Aperçu « après » : le fichier coupé, écrit dans `dir` (dossier de l'application).
pub fn preview(lib: &Library, conn: &Connection, id: i64, threshold_db: f64, dir: &Path) -> Result<PathBuf, AppError> {
    let loc = locate(lib, conn, id)?;
    let src = volumes::join_rel(&loc.mount, &loc.rel);
    std::fs::create_dir_all(dir)?;
    // Un seul aperçu à la fois : les anciens sont effacés (fichiers de l'application).
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let _ = std::fs::remove_file(e.path());
        }
    }
    let dst = dir.join(format!("apercu-{id}.{}", ext_of(&src)));
    write_cut(&src, &dst, threshold_db).map_err(|e| AppError::Io(std::io::Error::other(e)))?;
    Ok(dst)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    /// Morceau sans silence (le même identifiant si l'original est remplacé).
    pub track_id: i64,
    pub file_name: String,
    /// Durée retirée (ms).
    pub removed_ms: f64,
    /// L'original a été mis en quarantaine (sinon gardé à côté).
    pub quarantined: bool,
}

/// Nom libre « … (`label`).ext » dans le même dossier.
fn free_beside(mount: &Path, rel: &str, label: &str) -> String {
    let (dir, file) = rel.rsplit_once('/').map(|(d, f)| (format!("{d}/"), f)).unwrap_or((String::new(), rel));
    let p = Path::new(file);
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for n in 1..1000 {
        let c = if n == 1 { format!("{dir}{stem} ({label}){ext}") } else { format!("{dir}{stem} ({label} {n}){ext}") };
        if !volumes::join_rel(mount, &c).exists() {
            return c;
        }
    }
    format!("{dir}{stem} ({label} {}){ext}", std::process::id())
}

fn mtime_of(p: &Path) -> (i64, i64) {
    let meta = std::fs::metadata(p).ok();
    let size = meta.as_ref().map(|m| m.len() as i64).unwrap_or(0);
    let mtime = meta
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    (size, mtime)
}

/// Retire le silence du morceau `id`. `keep_original` : l'original reste en place et le
/// nouveau fichier s'appelle « … (Sans silence).ext » ; sinon le nouveau prend la place de
/// l'original (même nom, même fiche, mêmes playlists) et l'original part en quarantaine.
pub fn apply(lib: &Library, conn: &Connection, id: i64, threshold_db: f64, keep_original: bool, label: &str) -> Result<Applied, AppError> {
    let io = |e: String| AppError::Io(std::io::Error::other(e));
    let loc = locate(lib, conn, id)?;
    let src = volumes::join_rel(&loc.mount, &loc.rel);
    let ext = ext_of(&src);
    let tmp = src.with_file_name(format!(".djlm-silence-{id}-{}.{ext}", std::process::id()));
    let (a, b) = write_cut(&src, &tmp, threshold_db).map_err(io)?;
    let total_ms = crate::tags::read::read_file(&src, &[]).map(|i| i.duration_ms as f64).unwrap_or(0.0);
    let rate = Decoder::open(&src).map(|d| d.sample_rate).unwrap_or(44_100);
    let removed_ms = (total_ms - ms(b - a, rate)).max(0.0);
    let exceptions = index::artist_exceptions(conn).unwrap_or_default();

    if keep_original {
        let new_rel = free_beside(&loc.mount, &loc.rel, label);
        let dst = volumes::join_rel(&loc.mount, &new_rel);
        if let Err(e) = std::fs::rename(&tmp, &dst) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
        let (size, mtime) = mtime_of(&dst);
        let new_id = index::store(conn, loc.vol, loc.root_id, &new_rel, size, mtime, crate::tags::read::read_file(&dst, &exceptions))?;
        // Annulation : le nouveau fichier part en quarantaine (jamais effacé).
        let batch = crate::history::begin_batch(conn, "history.silence", None)?;
        let qrel = crate::library::quarantine::free_target(&loc.mount, &loc.root_rel, &new_rel);
        let before = crate::library::quarantine::QuarantineState { volume_id: loc.vol, rel_path: qrel, quarantined: true, reason: Some("silence".into()) };
        let after = crate::library::quarantine::QuarantineState { volume_id: loc.vol, rel_path: new_rel.clone(), quarantined: false, reason: None };
        crate::history::record(conn, batch, "quarantine", Some(new_id), &serde_json::to_string(&before).unwrap_or_default(), &serde_json::to_string(&after).unwrap_or_default())?;
        log::info!("Silence retiré : {} → {new_rel}", loc.rel);
        lib.notify_changed(true);
        return Ok(Applied { track_id: new_id, file_name: dst.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), removed_ms, quarantined: false });
    }

    // 1. L'original part en quarantaine (simple renommage sur le même disque).
    let qrel = crate::library::quarantine::free_target(&loc.mount, &loc.root_rel, &loc.rel);
    let qpath = volumes::join_rel(&loc.mount, &qrel);
    if let Some(p) = qpath.parent() {
        if let Err(e) = std::fs::create_dir_all(p) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e.into());
        }
    }
    if let Err(e) = std::fs::rename(&src, &qpath) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    // 2. Le nouveau fichier prend sa place.
    if let Err(e) = std::fs::rename(&tmp, &src) {
        let _ = std::fs::rename(&qpath, &src);
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    // 3. Base : même fiche pour le nouveau fichier ; une fiche en quarantaine pour l'original,
    //    restaurable à côté sous « … (Avec silence).ext ».
    let structure_before = structure_row(conn, id);
    let mut quar_id = 0;
    let res = (|| -> Result<(), AppError> {
        let (size, mtime) = mtime_of(&src);
        index::store(conn, loc.vol, loc.root_id, &loc.rel, size, mtime, crate::tags::read::read_file(&src, &exceptions))?;
        let (qsize, qmtime) = mtime_of(&qpath);
        let qid = index::store(conn, loc.vol, loc.root_id, &qrel, qsize, qmtime, crate::tags::read::read_file(&qpath, &exceptions))?;
        let back = free_beside(&loc.mount, &loc.rel, "Avec silence");
        quar_id = qid;
        conn.execute("UPDATE tracks SET status = 'quarantined' WHERE id = ?1", [qid])?;
        conn.execute(
            "INSERT INTO quarantine (track_id, volume_id, orig_rel, quar_rel, size, reason) VALUES (?1, ?2, ?3, ?4, ?5, 'silence')
             ON CONFLICT(track_id) DO UPDATE SET orig_rel = excluded.orig_rel, quar_rel = excluded.quar_rel, reason = excluded.reason, added_at = unixepoch()",
            params![qid, loc.vol, back, qrel, qsize],
        )?;
        // Les repères de la structure sont décalés d'autant ; une structure modifiée à la main
        // est recalée, une structure automatique sera refaite.
        crate::prep::structure::shift_after_cut(conn, id, ms(a, rate), ms(b - a, rate))?;
        conn.execute("DELETE FROM inbox_items WHERE track_id = ?1", [qid]).ok();
        Ok(())
    })();
    if let Err(e) = res {
        // La base n'a pas suivi : l'original revient à sa place, le nouveau fichier est gardé à côté.
        log::error!("Silence : base non mise à jour ({e}) ; retour en arrière");
        let side = volumes::join_rel(&loc.mount, &free_beside(&loc.mount, &loc.rel, label));
        let _ = std::fs::rename(&src, &side);
        let _ = std::fs::rename(&qpath, &src);
        return Err(e);
    }
    let _: Option<i64> = conn.query_row("SELECT id FROM tracks WHERE id = ?1", [id], |r| r.get(0)).optional()?;
    // Annulation (Ctrl+Z, 0.9.40) : les deux fichiers échangent leur place ; la fiche du morceau
    // (playlists, notes) suit le fichier remis en place.
    let state = |structure: Option<StructureRow>| SwapState { volume_id: loc.vol, root_id: loc.root_id, live_rel: loc.rel.clone(), quar_rel: qrel.clone(), live_id: id, quar_id, structure };
    let batch = crate::history::begin_batch(conn, "history.silence", None)?;
    crate::history::record(
        conn,
        batch,
        "silence_swap",
        Some(id),
        &serde_json::to_string(&state(structure_before)).unwrap_or_default(),
        &serde_json::to_string(&state(structure_row(conn, id))).unwrap_or_default(),
    )?;
    log::info!("Silence retiré : {} (original en quarantaine : {qrel})", loc.rel);
    lib.notify_changed(true);
    Ok(Applied { track_id: id, file_name: src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), removed_ms, quarantined: true })
}

/// Ligne d'analyse de structure d'un morceau (taille, date, données, silences début et fin).
type StructureRow = (i64, i64, String, Option<i64>, Option<i64>);

fn structure_row(conn: &Connection, id: i64) -> Option<StructureRow> {
    conn.query_row("SELECT size, mtime, data, lead_silence_ms, tail_silence_ms FROM structure WHERE track_id = ?1", [id], |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
    })
    .ok()
}

/// État d'une suppression du silence « à la place de l'original », pour l'annuler.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct SwapState {
    pub volume_id: i64,
    pub root_id: Option<i64>,
    pub live_rel: String,
    pub quar_rel: String,
    pub live_id: i64,
    pub quar_id: i64,
    pub structure: Option<StructureRow>,
}

/// Annule (ou rétablit) une suppression du silence : le fichier en place et celui en quarantaine
/// échangent leur place, par simples renommages sur le même disque (aucune copie, aucun
/// fichier effacé). En cas d'échec à mi-chemin, tout revient comme avant.
pub fn restore_swap(lib: &Library, conn: &Connection, state_json: &str) -> Result<(), crate::library::edit::EditFailure> {
    let fail = |id: i64, code: &str, m: String| crate::library::edit::EditFailure { track_id: id, file_name: String::new(), code: code.into(), message: m };
    let s: SwapState = serde_json::from_str(state_json).map_err(|e| fail(0, "internal", e.to_string()))?;
    let mount = lib.mounts().get(&s.volume_id).cloned().ok_or_else(|| fail(s.live_id, "offline", "disque déconnecté".into()))?;
    let live = volumes::join_rel(&mount, &s.live_rel);
    let quar = volumes::join_rel(&mount, &s.quar_rel);
    if !live.exists() || !quar.exists() {
        return Err(fail(s.live_id, "missing", "fichier introuvable (déplacé ou restauré depuis la Quarantaine ?)".into()));
    }
    let tmp = live.with_file_name(format!(".djlm-swap-{}-{}", s.live_id, std::process::id()));
    let io = |e: std::io::Error| fail(s.live_id, "io", crate::tags::write::classify_io(e).to_string());
    std::fs::rename(&live, &tmp).map_err(io)?;
    if let Err(e) = std::fs::rename(&quar, &live) {
        let _ = std::fs::rename(&tmp, &live);
        return Err(io(e));
    }
    if let Err(e) = std::fs::rename(&tmp, &quar) {
        let _ = std::fs::rename(&live, &quar);
        let _ = std::fs::rename(&tmp, &live);
        return Err(io(e));
    }
    let exceptions = index::artist_exceptions(conn).unwrap_or_default();
    let db = (|| -> Result<(), AppError> {
        let (size, mtime) = mtime_of(&live);
        index::store(conn, s.volume_id, s.root_id, &s.live_rel, size, mtime, crate::tags::read::read_file(&live, &exceptions))?;
        let (qsize, qmtime) = mtime_of(&quar);
        index::store(conn, s.volume_id, s.root_id, &s.quar_rel, qsize, qmtime, crate::tags::read::read_file(&quar, &exceptions))?;
        conn.execute("UPDATE tracks SET status = 'quarantined' WHERE id = ?1", [s.quar_id])?;
        conn.execute("UPDATE quarantine SET size = ?2 WHERE track_id = ?1", params![s.quar_id, qsize])?;
        match &s.structure {
            Some((sz, mt, data, lead, tail)) => {
                conn.execute(
                    "INSERT OR REPLACE INTO structure (track_id, size, mtime, data, lead_silence_ms, tail_silence_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![s.live_id, sz, mt, data, lead, tail],
                )?;
            }
            None => {
                conn.execute("DELETE FROM structure WHERE track_id = ?1", [s.live_id])?;
            }
        }
        Ok(())
    })();
    db.map_err(|e| fail(s.live_id, "internal", e.to_string()))?;
    lib.notify_changed(true);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WAV 16 bits stéréo : `lead` trames de silence, `body` de son, `tail` de silence.
    fn samples(lead: usize, body: usize, tail: usize) -> Vec<i16> {
        let mut s = vec![0i16; lead * 2];
        let noise = crate::testdata::samples(body, 7);
        s.extend(noise.iter().map(|v| if *v == 0 { 1 } else { *v }));
        s.extend(vec![0i16; tail * 2]);
        s
    }

    #[test]
    fn wav_aiff_flac_coupes_au_bit_pres_avec_tags() {
        let dir = tempfile::tempdir().unwrap();
        let s = samples(44_100, 44_100, 22_050); // 1 s de silence, 1 s de son, 0,5 s de silence
        let wav = crate::testdata::write(dir.path(), "a.wav", &crate::testdata::wav_from_samples(&s));
        let flac = crate::testdata::write(dir.path(), "a.flac", &crate::testdata::flac_from_samples(&s));
        let aiff = dir.path().join("a.aiff");
        crate::convert::write_decoded(&wav, &aiff, true, 16).unwrap();
        for src in [&wav, &aiff, &flac] {
            // Tag sur l'original : il doit se retrouver dans le nouveau fichier.
            let ws = crate::tags::write::WriteSettings::default();
            let cur = crate::tags::read::read_file(src, &[]).unwrap();
            let ch = crate::tags::write::Changes { title: Some(Some("Titre silence".into())), ..Default::default() };
            crate::tags::write::write_tags(src, &cur.tags, &ch, &ws, &[]).unwrap();

            let d = detect_path(src, DEFAULT_THRESHOLD_DB).unwrap();
            assert!((d.lead_ms - 1000.0).abs() < 15.0, "{}: début {}", src.display(), d.lead_ms);
            assert!((d.tail_ms - 500.0).abs() < 15.0, "{}: fin {}", src.display(), d.tail_ms);
            assert!(!d.nothing && d.unsupported.is_none());

            let dst = dir.path().join(format!("out.{}", ext_of(src)));
            let (a, b) = write_cut(src, &dst, DEFAULT_THRESHOLD_DB).unwrap();
            assert_eq!(a, 44_100 - 441, "{}", src.display());
            assert_eq!(b, 88_200 + 441);
            let after = crate::tags::read::read_file(&dst, &[]).unwrap();
            assert_eq!(after.tags.title.as_deref(), Some("Titre silence"), "{}", src.display());
            assert!((after.duration_ms as f64 - 1020.0).abs() < 5.0, "{} : {}", src.display(), after.duration_ms);
        }
    }

    #[test]
    fn mp3_coupe_trame_par_trame_tags_gardes() {
        // Fausses trames MP3 (silence) : on vérifie la découpe et la conservation des octets.
        let mut bytes = b"ID3\x03\x00\x00\x00\x00\x00\x0A".to_vec();
        bytes.extend([0u8; 10]);
        let frames = crate::testdata::mp3_bytes();
        bytes.extend(&frames);
        bytes.extend(b"TAG");
        bytes.extend([0u8; 125]);
        let m = Mp3::parse(&bytes).unwrap();
        assert_eq!(m.head, 20);
        assert_eq!(m.frames.len(), 40);
        assert_eq!(m.tail, 20 + frames.len());
        let out = m.cut(&bytes, 5, 15);
        assert_eq!(&out[..20], &bytes[..20], "tag ID3v2 recopié");
        assert_eq!(&out[out.len() - 128..out.len() - 125], b"TAG", "tag ID3v1 recopié");
        assert_eq!(out.len(), 20 + 10 * 417 + 128);
        let (fa, fb) = m.frame_range(10 * 1152, 20 * 1152);
        assert_eq!((fa, fb), (10 - MP3_PRIMING_FRAMES, 21));
    }

    #[test]
    fn crc_lame() {
        // Valeur de référence du CRC-16/ARC.
        assert_eq!(crc16(0, b"123456789"), 0xBB3D);
    }

    #[test]
    fn rien_a_couper_ou_tout_silencieux() {
        let dir = tempfile::tempdir().unwrap();
        let s = samples(0, 44_100, 0);
        let wav = crate::testdata::write(dir.path(), "b.wav", &crate::testdata::wav_from_samples(&s));
        let d = detect_path(&wav, DEFAULT_THRESHOLD_DB).unwrap();
        assert!(d.nothing);
        let z = crate::testdata::write(dir.path(), "z.wav", &crate::testdata::wav_from_samples(&vec![0i16; 88_200]));
        assert!(detect_path(&z, DEFAULT_THRESHOLD_DB).unwrap().nothing);
        assert!(write_cut(&z, &dir.path().join("o.wav"), DEFAULT_THRESHOLD_DB).is_err());
    }

    #[test]
    fn remplace_original_en_quarantaine_ou_garde_les_deux() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("m");
        std::fs::create_dir_all(&music).unwrap();
        let s = samples(44_100, 44_100, 44_100);
        let bytes = crate::testdata::wav_from_samples(&s);
        crate::testdata::write(&music, "x.wav", &bytes);
        crate::testdata::write(&music, "y.wav", &bytes);
        let (lib, ids) = crate::library::edit::tests_support::library_on(&dir, &music);
        let conn = crate::db::open_worker(lib.db_path()).unwrap();
        let id_of = |name: &str| -> i64 { conn.query_row("SELECT id FROM tracks WHERE file_name = ?1", [name], |r| r.get(0)).unwrap() };
        let x = id_of("x.wav");
        let y = id_of("y.wav");
        assert_eq!(ids.len(), 2);

        // Remplacement : même fiche, original en quarantaine (octets intacts).
        let r = apply(&lib, &conn, x, DEFAULT_THRESHOLD_DB, false, "Sans silence").unwrap();
        assert_eq!(r.track_id, x);
        assert!(r.quarantined);
        assert!((r.removed_ms - 1980.0).abs() < 30.0, "{}", r.removed_ms);
        let new_len = std::fs::metadata(music.join("x.wav")).unwrap().len();
        assert!(new_len < bytes.len() as u64);
        let (qrel, status): (String, String) = conn
            .query_row("SELECT q.quar_rel, t.status FROM quarantine q JOIN tracks t ON t.id = q.track_id WHERE q.reason = 'silence'", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(status, "quarantined");
        let kept = std::fs::read(lib.mounts().values().next().unwrap().join(&qrel)).unwrap();
        assert_eq!(kept, bytes, "l'original est gardé intact en quarantaine");
        let dur: i64 = conn.query_row("SELECT duration_ms FROM tracks WHERE id = ?1", [x], |r| r.get(0)).unwrap();
        assert!((dur - 1020).abs() < 5, "{dur}");

        // Ctrl+Z : l'original revient à sa place, intact, sous la même fiche ; puis rétablir.
        let trimmed = std::fs::read(music.join("x.wav")).unwrap();
        let batch = crate::history::list(&conn, 1).unwrap().first().unwrap().id;
        let u = lib.apply_history(batch, true).unwrap();
        assert!(u.failures.is_empty(), "{:?}", u.failures);
        assert_eq!(std::fs::read(music.join("x.wav")).unwrap(), bytes, "original remis en place");
        assert_eq!(std::fs::read(lib.mounts().values().next().unwrap().join(&qrel)).unwrap(), trimmed, "version coupée en quarantaine");
        let dur: i64 = conn.query_row("SELECT duration_ms FROM tracks WHERE id = ?1", [x], |r| r.get(0)).unwrap();
        assert!((dur - 3000).abs() < 5, "{dur}");
        let redo = lib.apply_history(batch, false).unwrap();
        assert!(redo.failures.is_empty(), "{:?}", redo.failures);
        assert_eq!(std::fs::read(music.join("x.wav")).unwrap(), trimmed);

        // Garder les deux : l'original ne bouge pas.
        let r = apply(&lib, &conn, y, DEFAULT_THRESHOLD_DB, true, "Sans silence").unwrap();
        assert_ne!(r.track_id, y);
        assert_eq!(r.file_name, "y (Sans silence).wav");
        assert_eq!(std::fs::read(music.join("y.wav")).unwrap(), bytes);
        // Aucun fichier temporaire laissé.
        let leftovers: Vec<_> = std::fs::read_dir(&music).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(".djlm")).collect();
        assert!(leftovers.is_empty());
    }

    /// Essai sur les MP3 d'un dossier (copiés), à la main : `DJLM_MP3_DIR=dossier`.
    #[test]
    #[ignore]
    fn vrais_mp3_dossier() {
        let Ok(d) = std::env::var("DJLM_MP3_DIR") else { return };
        let dir = tempfile::tempdir().unwrap();
        let (mut tried, mut cut) = (0, 0);
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if ext_of(&p) != "mp3" || tried >= 150 {
                continue;
            }
            tried += 1;
            let Ok(det) = detect_path(&p, DEFAULT_THRESHOLD_DB) else { continue };
            if det.nothing {
                continue;
            }
            let src = dir.path().join("t.mp3");
            std::fs::copy(&p, &src).unwrap();
            let dst = dir.path().join("o.mp3");
            let _ = std::fs::remove_file(&dst);
            match write_cut(&src, &dst, DEFAULT_THRESHOLD_DB) {
                Ok((a, b)) => {
                    cut += 1;
                    let info = crate::tags::read::read_file(&dst, &[]).unwrap();
                    eprintln!("OK {:?} : début {:.0} ms fin {:.0} ms → gardé {a}..{b}, durée {} ms (avant {:.0})", p.file_name().unwrap(), det.lead_ms, det.tail_ms, info.duration_ms, det.duration_ms);
                }
                Err(e) => eprintln!("ÉCHEC {:?} : {e}", p.file_name().unwrap()),
            }
            if cut >= 6 {
                break;
            }
        }
        eprintln!("{tried} essayés, {cut} coupés");
    }

    /// Essai sur un vrai MP3 (copié), à la main : `DJLM_MP3=chemin cargo test -- --ignored vrai_mp3`.
    #[test]
    #[ignore]
    fn vrai_mp3() {
        let Ok(p) = std::env::var("DJLM_MP3") else { return };
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("t.mp3");
        std::fs::copy(&p, &src).unwrap();
        let d = detect_path(&src, DEFAULT_THRESHOLD_DB).unwrap();
        eprintln!("début {} ms, fin {} ms, garde {}..{} / {}", d.lead_ms, d.tail_ms, d.keep_start_ms, d.keep_end_ms, d.duration_ms);
        let dst = dir.path().join("o.mp3");
        let (a, b) = write_cut(&src, &dst, DEFAULT_THRESHOLD_DB).unwrap();
        let info = crate::tags::read::read_file(&dst, &[]).unwrap();
        eprintln!("gardé {a}..{b}, durée lue {} ms, titre {:?}", info.duration_ms, info.tags.title);
        assert_eq!(std::fs::read(&p).unwrap(), std::fs::read(&src).unwrap());
    }
}
