//! Contrôleur du Studio (lot E) : sorties audio, chargement des platines, tempo (calcul en
//! tâche de fond), transitions enregistrées, export audio. Le son est calculé par le
//! mélangeur (`studio::Desk`) sur le fil de la sortie : l'interface ne fait que le régler.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::studio::{stretch, Channels, Desk, Gesture, Grid, Track, RATE};
use crate::error::AppError;
use crate::library::Library;

/// Son de la salle, et son du casque (voies en pré-écoute) mis de côté pour l'autre sortie.
struct DeskSource {
    desk: Arc<Mutex<Desk>>,
    cue: Arc<Mutex<VecDeque<f32>>>,
    buf: Vec<f32>,
    cbuf: Vec<f32>,
    i: usize,
}

impl Iterator for DeskSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.i >= self.buf.len() {
            if let Ok(mut d) = self.desk.lock() {
                d.render(&mut self.buf, &mut self.cbuf);
            }
            if let Ok(mut q) = self.cue.lock() {
                if q.len() < RATE as usize {
                    q.extend(self.cbuf.iter().copied());
                }
            }
            self.i = 0;
        }
        let v = self.buf[self.i];
        self.i += 1;
        Some(v)
    }
}

impl rodio::Source for DeskSource {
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

struct CueSource {
    q: Arc<Mutex<VecDeque<f32>>>,
}

impl Iterator for CueSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        Some(self.q.lock().ok().and_then(|mut q| q.pop_front()).unwrap_or(0.0))
    }
}

impl rodio::Source for CueSource {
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

struct Outputs {
    _main: rodio::MixerDeviceSink,
    _main_player: rodio::Player,
    _cue: Option<(rodio::MixerDeviceSink, rodio::Player)>,
    /// Sortie de la salle utilisée : None = sortie principale, Some = casque (lecture continue).
    on_phones: bool,
}

/// Transition préparée : point de départ de la pré-écoute, réglages de départ.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Prepared {
    pub a_pos: f64,
    pub b_pos: f64,
    pub armed_at: f64,
    pub start: Channels,
    pub bars: u32,
}

/// Transition enregistrée (morceaux, points, tempo, gestes, note, commentaire).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Saved {
    pub prepared: Prepared,
    pub tempo_a: f64,
    pub tempo_b: f64,
    pub keylock: bool,
    pub gestures: Vec<Gesture>,
    pub sharp: bool,
    pub rating: u8,
    pub comment: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckState {
    pub id: Option<i64>,
    pub pos: f64,
    pub duration: f64,
    pub bpm_orig: Option<f64>,
    pub bpm: Option<f64>,
    pub tempo: f64,
    pub keylock: bool,
    pub playing: bool,
    pub cue: f64,
    pub looping: Option<(f64, f64)>,
    pub grid: Option<Grid>,
    pub grid_source: Option<String>,
    pub ch: super::studio::Channel,
    pub pfl: bool,
    /// Calcul du tempo en cours (tonalité gardée).
    pub stretching: bool,
    /// Analyse du BPM et de la tonalité en cours (chargement d'un morceau sans ces valeurs).
    pub analyzing: bool,
    pub key: Option<String>,
    pub bend: f64,
    pub exit: Option<f64>,
    pub entry: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudioState {
    pub a: DeckState,
    pub b: DeckState,
    pub xfader: f32,
    pub sharp: bool,
    pub master: f32,
    pub vu: [f32; 3],
    pub recording: bool,
    pub gestures: usize,
    pub armed: bool,
    /// Pré-écoute au casque possible (sortie casque choisie, pas de lecture continue).
    pub can_cue: bool,
    pub prepared: bool,
}

pub struct Studio {
    pub desk: Arc<Mutex<Desk>>,
    cue: Arc<Mutex<VecDeque<f32>>>,
    out: Mutex<Option<Outputs>>,
    lib: Arc<Library>,
    gen: [AtomicU64; 2],
    stretching: [Arc<Mutex<bool>>; 2],
    grid_src: Mutex<[Option<String>; 2]>,
    analyzing: [std::sync::atomic::AtomicBool; 2],
    prepared: Mutex<Option<Prepared>>,
}

fn setting(conn: &Connection, k: &str) -> Option<String> {
    crate::settings::get(conn, k).ok().flatten().filter(|v| !v.is_empty())
}

impl Studio {
    pub fn new(lib: Arc<Library>) -> Arc<Studio> {
        Arc::new(Studio {
            desk: Arc::new(Mutex::new(Desk::default())),
            cue: Arc::new(Mutex::new(VecDeque::new())),
            out: Mutex::new(None),
            lib,
            gen: [AtomicU64::new(0), AtomicU64::new(0)],
            stretching: [Arc::new(Mutex::new(false)), Arc::new(Mutex::new(false))],
            grid_src: Mutex::new([None, None]),
            analyzing: [std::sync::atomic::AtomicBool::new(false), std::sync::atomic::AtomicBool::new(false)],
            prepared: Mutex::new(None),
        })
    }

    /// Ouvre les sorties selon les priorités : pendant la lecture continue, le Studio ne joue
    /// que sur la sortie casque, sinon il refuse (« continuous_active »).
    fn ensure_output(&self) -> Result<(), AppError> {
        let phones_only = match super::route::secondary_output() {
            Ok(None) => false,
            Ok(Some(_)) => true,
            Err(()) => {
                *self.out.lock().map_err(|_| AppError::Poisoned)? = None;
                return Err(AppError::InvalidSetting("continuous_active".into()));
            }
        };
        let mut g = self.out.lock().map_err(|_| AppError::Poisoned)?;
        if g.as_ref().map(|o| o.on_phones == phones_only).unwrap_or(false) {
            return Ok(());
        }
        *g = None;
        let conn = crate::db::open_worker(self.lib.db_path())?;
        let phones = setting(&conn, "audio_headphone_output");
        let main_name = if phones_only { phones.clone() } else { setting(&conn, "audio_main_output") };
        let (main, _) = super::route::open(main_name.as_deref()).map_err(AppError::InvalidSetting)?;
        let p = rodio::Player::connect_new(main.mixer());
        p.append(DeskSource { desk: self.desk.clone(), cue: self.cue.clone(), buf: vec![0.0; 1024], cbuf: vec![0.0; 1024], i: 1024 });
        p.play();
        // Casque : pré-écoute, seulement hors lecture continue.
        let cue = if !phones_only {
            phones.and_then(|n| super::route::open(Some(&n)).ok()).map(|(s, _)| {
                let cp = rodio::Player::connect_new(s.mixer());
                cp.append(CueSource { q: self.cue.clone() });
                cp.play();
                (s, cp)
            })
        } else {
            None
        };
        *g = Some(Outputs { _main: main, _main_player: p, _cue: cue, on_phones: phones_only });
        Ok(())
    }

    fn idx(deck: char) -> usize {
        if deck == 'b' {
            1
        } else {
            0
        }
    }

    /// Charge un morceau : son en mémoire, grille (Rekordbox, sinon grille réglée à la main,
    /// sinon BPM du tag à caler), repères.
    pub fn load(self: &Arc<Self>, deck: char, id: i64) -> Result<(), AppError> {
        let conn = crate::db::open_worker(self.lib.db_path())?;
        let rows = crate::library::query::rows(&conn, &[id], &self.lib.mounts())?;
        let row = rows.first().ok_or_else(|| AppError::InvalidSetting("morceau inconnu".into()))?;
        let path = row.path.clone().ok_or_else(|| AppError::InvalidSetting("disque débranché".into()))?;
        let p = super::continuous::prepare(id, std::path::Path::new(&path), 1.0, None, None).map_err(AppError::InvalidSetting)?;
        let cues = crate::rekordbox::cues(&conn, id);
        let manual: Option<(f64, f64)> = conn.query_row("SELECT start, bpm FROM studio_grids WHERE track_id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        // Analyse déjà faite (écran Analyser, ou chargement précédent dans le Studio).
        let analysis: Option<(Option<f64>, Option<String>)> = conn
            .query_row("SELECT bpm, musical_key FROM analysis WHERE track_id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let (a_bpm, a_key) = analysis.clone().unwrap_or((None, None));
        let (grid, src) = if let Some(t) = cues.as_ref().and_then(|(t, _)| t.first()) {
            (Some(Grid { start: t.start, bpm: t.bpm, source: 0 }), "rekordbox")
        } else if let Some((s, b)) = manual {
            (Some(Grid { start: s, bpm: b, source: 1 }), "manual")
        } else if let Some(b) = row.bpm.filter(|b| *b > 0.0) {
            (Some(Grid { start: p.start as f64 / RATE as f64, bpm: b, source: 2 }), "tag")
        } else if let Some(b) = a_bpm.filter(|b| *b > 0.0) {
            (Some(Grid { start: p.start as f64 / RATE as f64, bpm: b, source: 2 }), "analysis")
        } else {
            (None, "none")
        };
        let key = row.key.clone().filter(|k| !k.is_empty()).or(a_key);
        let marks = cues.map(|c| c.1).unwrap_or_default();
        let t = Track {
            id,
            src: p.samples.clone(),
            grid,
            start: p.start,
            end: p.end,
            fade_in: marks.iter().find(|m| m.kind == 1).map(|m| m.start),
            fade_out: marks.iter().find(|m| m.kind == 2).map(|m| m.start),
            memory: marks.iter().filter(|m| m.kind == 0 && m.num < 0).map(|m| m.start).collect(),
            key: key.clone(),
        };
        let needs = (grid.is_none() || key.is_none()) && analysis.is_none();
        let start = p.start;
        if let Ok(mut g) = self.grid_src.lock() {
            g[Self::idx(deck)] = Some(src.into());
        }
        self.gen[Self::idx(deck)].fetch_add(1, Ordering::Relaxed);
        self.desk.lock().map_err(|_| AppError::Poisoned)?.deck(deck).load(t);
        // BPM ou tonalité inconnus : analyse automatique en tâche de fond. Le résultat est
        // affiché et gardé dans l'application (rien n'est écrit dans le fichier).
        if needs {
            let i = Self::idx(deck);
            self.analyzing[i].store(true, Ordering::Relaxed);
            let me = self.clone();
            std::thread::spawn(move || {
                let a = crate::djtools::analysis::analyze(std::path::Path::new(&path));
                if let Ok(a) = &a {
                    if let Ok(c) = crate::db::open_worker(me.lib.db_path()) {
                        let _ = c.execute(
                            "INSERT INTO analysis (track_id, size, mtime, bpm, musical_key, energy)
                             SELECT id, size, mtime, ?2, ?3, ?4 FROM tracks WHERE id = ?1
                             ON CONFLICT(track_id) DO UPDATE SET bpm = excluded.bpm, musical_key = excluded.musical_key, energy = excluded.energy, analyzed_at = unixepoch()",
                            rusqlite::params![id, a.bpm, a.key, a.energy],
                        );
                    }
                    if let Ok(mut d) = me.desk.lock() {
                        let dk = d.deck(deck);
                        if let Some(t) = dk.track.as_mut().filter(|t| t.id == id) {
                            if t.grid.is_none() {
                                if let Some(b) = a.bpm.filter(|b| *b > 0.0) {
                                    t.grid = Some(Grid { start: start as f64 / RATE as f64, bpm: b, source: 2 });
                                    if let Ok(mut g) = me.grid_src.lock() {
                                        g[i] = Some("analysis".into());
                                    }
                                }
                            }
                            if t.key.is_none() {
                                t.key = a.key.clone();
                            }
                        }
                    }
                } else if let Err(e) = &a {
                    log::info!("Studio : analyse impossible ({e})");
                }
                me.analyzing[i].store(false, Ordering::Relaxed);
            });
        }
        Ok(())
    }

    /// Recalcule le son de la platine au tempo voulu (en tâche de fond ; en attendant, la
    /// platine accélère l'ancien son).
    pub fn restretch(self: &Arc<Self>, deck: char) {
        let i = Self::idx(deck);
        let gen = self.gen[i].fetch_add(1, Ordering::Relaxed) + 1;
        let (src, tempo, keylock) = {
            let Ok(mut d) = self.desk.lock() else { return };
            let dk = d.deck(deck);
            let Some(t) = &dk.track else { return };
            (t.src.clone(), dk.tempo, dk.keylock)
        };
        let me = self.clone();
        let busy = self.stretching[i].clone();
        if let Ok(mut b) = busy.lock() {
            *b = true;
        }
        std::thread::spawn(move || {
            // Petite attente : un curseur qu'on bouge ne relance pas dix calculs.
            std::thread::sleep(std::time::Duration::from_millis(250));
            if me.gen[i].load(Ordering::Relaxed) != gen {
                return;
            }
            let out = stretch(&src, tempo, keylock);
            if me.gen[i].load(Ordering::Relaxed) != gen {
                return;
            }
            if let (Ok(buf), Ok(mut d)) = (out, me.desk.lock()) {
                let dk = d.deck(deck);
                if (dk.tempo - tempo).abs() < 1e-9 && dk.keylock == keylock {
                    dk.buf = Arc::new(buf);
                    dk.buf_tempo = tempo;
                }
            }
            if let Ok(mut b) = busy.lock() {
                *b = false;
            }
        });
    }

    pub fn deck_cmd(self: &Arc<Self>, deck: char, action: &str, value: Option<f64>) -> Result<(), AppError> {
        let needs_out = matches!(action, "play" | "toggle");
        if needs_out {
            self.ensure_output()?;
        }
        let mut restretch = false;
        {
            let mut d = self.desk.lock().map_err(|_| AppError::Poisoned)?;
            let dk = d.deck(deck);
            let beat = dk.track.as_ref().and_then(|t| t.grid).map(|g| 60.0 / g.bpm).unwrap_or(0.5);
            let dur = dk.track.as_ref().map(|t| t.seconds()).unwrap_or(0.0);
            match action {
                "play" => dk.playing = dk.track.is_some(),
                "pause" => dk.playing = false,
                "toggle" => dk.playing = !dk.playing && dk.track.is_some(),
                "cue" => {
                    dk.playing = false;
                    dk.pos = dk.cue;
                }
                "set_cue" => dk.cue = dk.pos,
                "seek" => dk.pos = value.unwrap_or(0.0).clamp(0.0, dur),
                "nudge" => dk.pos = (dk.pos + value.unwrap_or(0.01)).clamp(0.0, dur),
                "jump" => dk.pos = (dk.pos + value.unwrap_or(4.0) * beat).clamp(0.0, dur),
                "loop" => {
                    let n = value.unwrap_or(4.0).clamp(1.0, 32.0);
                    // Calée sur la grille : début au temps le plus proche.
                    let start = match dk.track.as_ref().and_then(|t| t.grid) {
                        Some(g) => g.start + ((dk.pos - g.start) / beat).floor() * beat,
                        None => dk.pos,
                    };
                    dk.looping = Some((start, start + n * beat));
                }
                "loop_off" => dk.looping = None,
                "tempo" => {
                    dk.tempo = value.unwrap_or(1.0).clamp(0.5, 1.5);
                    restretch = true;
                }
                "keylock" => {
                    dk.keylock = value.unwrap_or(1.0) > 0.5;
                    restretch = true;
                }
                "pfl" => dk.pfl = value.unwrap_or(0.0) > 0.5,
                // Recalage en direct : ±1 à ±8 % tant que le bouton est appuyé, 0 au relâché.
                "bend" => dk.bend = value.unwrap_or(0.0).clamp(-0.08, 0.08),
                "sync" => {
                    if !d.sync(deck) {
                        return Err(AppError::InvalidSetting("no_bpm".into()));
                    }
                    restretch = true;
                }
                _ => return Err(AppError::InvalidSetting(format!("action inconnue : {action}"))),
            }
        }
        if restretch {
            self.restretch(deck);
        }
        Ok(())
    }

    pub fn set(&self, ctl: &str, v: f32) -> Result<(), AppError> {
        let mut d = self.desk.lock().map_err(|_| AppError::Poisoned)?;
        match ctl {
            "curve" => d.sharp = v > 0.5,
            _ => d.set(ctl, v),
        }
        Ok(())
    }

    /// Prépare la transition (sync, pré-écoute de `bars` mesures, B armé).
    pub fn prepare(self: &Arc<Self>, bars: u32) -> Result<(), AppError> {
        let p = {
            let mut d = self.desk.lock().map_err(|_| AppError::Poisoned)?;
            if !d.prepare(bars) {
                return Err(AppError::InvalidSetting("two_tracks".into()));
            }
            d.a.ch = Default::default();
            d.b.ch = Default::default();
            Prepared { a_pos: d.a.pos, b_pos: d.b.pos, armed_at: d.armed_at.unwrap_or(0.0), start: Channels { a: d.a.ch, b: d.b.ch, xfader: d.xfader }, bars }
        };
        *self.prepared.lock().map_err(|_| AppError::Poisoned)? = Some(p);
        self.restretch('b');
        Ok(())
    }

    /// Rejoue depuis la pré-écoute (gestes compris) ; `record` : enregistrer les gestes.
    pub fn replay(&self, record: bool) -> Result<(), AppError> {
        self.ensure_output()?;
        let p = self.prepared.lock().map_err(|_| AppError::Poisoned)?.clone().ok_or_else(|| AppError::InvalidSetting("not_prepared".into()))?;
        let mut d = self.desk.lock().map_err(|_| AppError::Poisoned)?;
        d.recording = record;
        d.armed_at = Some(p.armed_at);
        d.replay_from(p.a_pos, p.b_pos, &p.start);
        Ok(())
    }

    pub fn stop(&self) {
        if let Ok(mut d) = self.desk.lock() {
            d.a.playing = false;
            d.b.playing = false;
            d.recording = false;
        }
    }

    pub fn state(&self) -> StudioState {
        let gs = self.grid_src.lock().map(|g| g.clone()).unwrap_or_default();
        let stretching = [self.stretching[0].lock().map(|b| *b).unwrap_or(false), self.stretching[1].lock().map(|b| *b).unwrap_or(false)];
        let analyzing = [self.analyzing[0].load(Ordering::Relaxed), self.analyzing[1].load(Ordering::Relaxed)];
        let can_cue = super::route::secondary_output().map(|o| o.is_none()).unwrap_or(false)
            && crate::db::open_worker(self.lib.db_path()).ok().and_then(|c| setting(&c, "audio_headphone_output")).is_some();
        let prepared = self.prepared.lock().map(|p| p.is_some()).unwrap_or(false);
        let mut d = match self.desk.lock() {
            Ok(d) => d,
            Err(p) => p.into_inner(),
        };
        let vu = d.take_vu();
        let ds = |dk: &super::studio::Deck, i: usize| DeckState {
            id: dk.track.as_ref().map(|t| t.id),
            pos: dk.pos,
            duration: dk.track.as_ref().map(|t| t.seconds()).unwrap_or(0.0),
            bpm_orig: dk.track.as_ref().and_then(|t| t.grid).map(|g| g.bpm),
            bpm: dk.bpm(),
            tempo: dk.tempo,
            keylock: dk.keylock,
            playing: dk.playing,
            cue: dk.cue,
            looping: dk.looping,
            grid: dk.track.as_ref().and_then(|t| t.grid),
            grid_source: gs[i].clone(),
            ch: dk.ch,
            pfl: dk.pfl,
            stretching: stretching[i],
            analyzing: analyzing[i],
            key: dk.track.as_ref().and_then(|t| t.key.clone()),
            bend: dk.bend,
            exit: dk.track.as_ref().map(|t| t.exit_point()),
            entry: dk.track.as_ref().map(|t| t.entry_point()),
        };
        StudioState {
            a: ds(&d.a, 0),
            b: ds(&d.b, 1),
            xfader: d.xfader,
            sharp: d.sharp,
            master: d.master,
            vu,
            recording: d.recording,
            gestures: d.gestures.len(),
            armed: d.armed_at.is_some(),
            can_cue,
            prepared,
        }
    }

    /// Forme d'onde en couleurs de la platine : toutes les 10 ms, crête puis rouge, vert, bleu
    /// (graves, médiums, aigus), chacun de 0 à 255.
    pub fn waveform(&self, deck: char) -> Vec<u8> {
        let src = {
            let Ok(mut d) = self.desk.lock() else { return vec![] };
            let Some(t) = &d.deck(deck).track else { return vec![] };
            t.src.clone()
        };
        rgb_waveform(&src, RATE)
    }

    /// Grille réglée à la main (gardée dans l'application, jamais envoyée à Rekordbox).
    pub fn set_grid(&self, deck: char, start: f64, bpm: f64) -> Result<(), AppError> {
        let id = {
            let mut d = self.desk.lock().map_err(|_| AppError::Poisoned)?;
            let dk = d.deck(deck);
            let Some(t) = &mut dk.track else { return Err(AppError::InvalidSetting("no_track".into())) };
            t.grid = Some(Grid { start, bpm, source: 1 });
            t.id
        };
        crate::db::open_worker(self.lib.db_path())?.execute(
            "INSERT INTO studio_grids (track_id, start, bpm) VALUES (?1, ?2, ?3) ON CONFLICT(track_id) DO UPDATE SET start = excluded.start, bpm = excluded.bpm",
            params![id, start, bpm],
        )?;
        if let Ok(mut g) = self.grid_src.lock() {
            g[Self::idx(deck)] = Some("manual".into());
        }
        Ok(())
    }

    /// Enregistre la transition en cours ; renvoie son identifiant.
    pub fn save(&self, rating: u8, comment: &str) -> Result<i64, AppError> {
        let p = self.prepared.lock().map_err(|_| AppError::Poisoned)?.clone().ok_or_else(|| AppError::InvalidSetting("not_prepared".into()))?;
        let (a, b, s) = {
            let d = self.desk.lock().map_err(|_| AppError::Poisoned)?;
            let (Some(ta), Some(tb)) = (&d.a.track, &d.b.track) else { return Err(AppError::InvalidSetting("two_tracks".into())) };
            (ta.id, tb.id, Saved { prepared: p, tempo_a: d.a.tempo, tempo_b: d.b.tempo, keylock: d.b.keylock, gestures: d.gestures.clone(), sharp: d.sharp, rating: rating.min(5), comment: comment.to_string() })
        };
        let conn = crate::db::open_worker(self.lib.db_path())?;
        conn.execute(
            "INSERT INTO studio_transitions (uid, a_id, b_id, data, updated_at) VALUES (lower(hex(randomblob(12))), ?1, ?2, ?3, unixepoch())",
            params![a, b, serde_json::to_string(&s).unwrap_or_default()],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// Rouvre une transition enregistrée (les deux morceaux, les points, les gestes).
    pub fn open(self: &Arc<Self>, id: i64) -> Result<(), AppError> {
        let conn = crate::db::open_worker(self.lib.db_path())?;
        let (a, b, data): (i64, i64, String) = conn.query_row("SELECT a_id, b_id, data FROM studio_transitions WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let s: Saved = serde_json::from_str(&data).unwrap_or_default();
        self.load('a', a)?;
        self.load('b', b)?;
        {
            let mut d = self.desk.lock().map_err(|_| AppError::Poisoned)?;
            d.a.tempo = s.tempo_a.max(0.5);
            d.b.tempo = s.tempo_b.max(0.5);
            d.b.keylock = s.keylock;
            d.gestures = s.gestures.clone();
            d.sharp = s.sharp;
            d.recording = false;
        }
        *self.prepared.lock().map_err(|_| AppError::Poisoned)? = Some(s.prepared);
        self.restretch('a');
        self.restretch('b');
        Ok(())
    }
}

/// Rendu hors temps réel d'une transition enregistrée : pré-écoute, transition (gestes), puis
/// 8 mesures. Même calcul que l'écoute : deux exports donnent le même son.
pub fn render_transition(a: Track, b: Track, s: &Saved) -> Result<Vec<f32>, String> {
    let mut d = Desk::default();
    d.a.load(a.clone());
    d.b.load(b.clone());
    for (dk, t, tempo) in [(&mut d.a, &a, s.tempo_a), (&mut d.b, &b, s.tempo_b)] {
        dk.tempo = tempo.max(0.5);
        dk.keylock = s.keylock;
        dk.buf = Arc::new(stretch(&t.src, dk.tempo, s.keylock)?);
        dk.buf_tempo = dk.tempo;
    }
    d.gestures = s.gestures.clone();
    d.sharp = s.sharp;
    d.armed_at = Some(s.prepared.armed_at);
    d.replay_from(s.prepared.a_pos, s.prepared.b_pos, &s.prepared.start);
    let bar = a.grid.map(|g| 4.0 * 60.0 / (g.bpm * s.tempo_a.max(0.5))).unwrap_or(2.0);
    let pre = (s.prepared.armed_at - s.prepared.a_pos).max(0.0) / s.tempo_a.max(0.5);
    let last = s.gestures.last().map(|g| g.t as f64 / RATE as f64).unwrap_or(0.0);
    let secs = (pre + 16.0 * bar).max(last) + 8.0 * bar;
    let n = (secs * RATE as f64) as usize;
    let mut out = vec![0.0; n * 2];
    let mut cue = vec![0.0; 2];
    for chunk in out.chunks_mut(2048) {
        cue.resize(chunk.len(), 0.0);
        d.render(chunk, &mut cue);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clicks(bpm: f64) -> Track {
        let n = 60 * RATE as usize;
        let mut v = vec![0.0f32; n * 2];
        let beat = 60.0 / bpm;
        let mut t = 0.1;
        while t < 60.0 {
            let i = (t * RATE as f64) as usize;
            for k in 0..60 {
                if i + k < n {
                    v[(i + k) * 2] = 0.8;
                    v[(i + k) * 2 + 1] = -0.8;
                }
            }
            t += beat;
        }
        Track { id: 1, src: Arc::new(v), grid: Some(Grid { start: 0.1, bpm, source: 0 }), start: 0, end: n, fade_in: None, fade_out: Some(30.0), memory: vec![], key: None }
    }

    #[test]
    fn export_identique_d_un_rendu_a_l_autre() {
        let a = clicks(124.0);
        let b = clicks(122.0);
        let mut d = Desk::default();
        d.a.load(a.clone());
        d.b.load(b.clone());
        assert!(d.prepare(4));
        let s = Saved {
            prepared: Prepared { a_pos: d.a.pos, b_pos: d.b.pos, armed_at: d.armed_at.unwrap(), start: Channels { a: d.a.ch, b: d.b.ch, xfader: -1.0 }, bars: 4 },
            tempo_a: 1.0,
            tempo_b: d.b.tempo,
            keylock: true,
            gestures: vec![Gesture { t: 44_100 * 6, ctl: "xfader".into(), v: 0.0 }, Gesture { t: 44_100 * 9, ctl: "xfader".into(), v: 1.0 }],
            ..Default::default()
        };
        let r1 = render_transition(a.clone(), b.clone(), &s).unwrap();
        let r2 = render_transition(a, b, &s).unwrap();
        assert!(!r1.is_empty());
        assert_eq!(r1, r2, "même contenu audio");
        assert!(r1.iter().all(|x| x.abs() <= 1.0));
    }
}

/// Forme d'onde en couleurs (comme les logiciels DJ) d'un son stéréo entrelacé.
/// Pour chaque tranche de 10 ms : la crête (hauteur), puis la part des graves (rouge, sous
/// 200 Hz), des médiums (vert) et des aigus (bleu, au-dessus de 2,5 kHz). Un kick est rouge,
/// une voix verte, des charlestons bleus ; un passage chargé tire vers le blanc.
pub fn rgb_waveform(src: &[f32], rate: u32) -> Vec<u8> {
    let step = (rate / 100) as usize;
    let a = |f: f32| 1.0 - (-2.0 * std::f32::consts::PI * f / rate as f32).exp();
    let (al, ah) = (a(200.0), a(2500.0));
    let (mut lp_l, mut lp_h) = (0.0f32, 0.0f32);
    let mut out = Vec::with_capacity(src.len() / (step * 2) * 4 + 4);
    for chunk in src.chunks(step * 2) {
        let (mut peak, mut el, mut em, mut eh) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        for fr in chunk.chunks(2) {
            let x = if fr.len() == 2 { (fr[0] + fr[1]) * 0.5 } else { fr[0] };
            peak = peak.max(fr.iter().fold(0.0f32, |m, v| m.max(v.abs())));
            lp_l += al * (x - lp_l);
            lp_h += ah * (x - lp_h);
            let (lo, mid, hi) = (lp_l, lp_h - lp_l, x - lp_h);
            el += lo * lo;
            em += mid * mid;
            eh += hi * hi;
        }
        // Les aigus et les médiums portent naturellement moins d'énergie : on les rééquilibre.
        let (l, m, h) = (el.sqrt(), em.sqrt() * 1.6, eh.sqrt() * 3.0);
        let top = l.max(m).max(h);
        let c = |v: f32| if top > 1e-9 { (30.0 + 225.0 * (v / top).powf(1.6)).round().min(255.0) as u8 } else { 30 };
        out.extend_from_slice(&[(peak * 255.0).min(255.0) as u8, c(l), c(m), c(h)]);
    }
    out
}

#[cfg(test)]
mod rgb_tests {
    use super::rgb_waveform;

    fn tone(freq: f32) -> Vec<f32> {
        let rate = 44100.0;
        (0..44100).flat_map(|i| {
            let v = 0.8 * (2.0 * std::f32::consts::PI * freq * i as f32 / rate).sin();
            [v, v]
        }).collect()
    }

    fn mean_rgb(w: &[u8]) -> [f32; 3] {
        let n = (w.len() / 4) as f32;
        let mut s = [0.0; 3];
        // On saute le début (filtres qui démarrent).
        for px in w.chunks(4).skip(10) {
            for k in 0..3 {
                s[k] += px[k + 1] as f32;
            }
        }
        s.map(|v| v / (n - 10.0))
    }

    #[test]
    fn bass_is_red_mids_green_highs_blue() {
        let [r, g, b] = mean_rgb(&rgb_waveform(&tone(60.0), 44100));
        assert!(r > g && r > b, "graves {r} {g} {b}");
        let [r, g, b] = mean_rgb(&rgb_waveform(&tone(900.0), 44100));
        assert!(g > r && g > b, "médiums {r} {g} {b}");
        let [r, g, b] = mean_rgb(&rgb_waveform(&tone(8000.0), 44100));
        assert!(b > r && b > g, "aigus {r} {g} {b}");
    }

    #[test]
    fn four_bytes_per_10_ms_and_peak_kept() {
        let w = rgb_waveform(&tone(440.0), 44100);
        assert_eq!(w.len(), 100 * 4);
        assert!(w.chunks(4).skip(1).all(|p| p[0] >= 200), "crête");
        assert!(rgb_waveform(&vec![0.0; 882], 44100).chunks(4).all(|p| p[0] == 0));
    }
}
