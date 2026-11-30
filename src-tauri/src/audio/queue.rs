//! Contrôleur de la lecture continue (lot C2) : la file, la préparation du morceau suivant,
//! la sortie principale, la mise en veille empêchée, l'historique. Il tourne sur son propre
//! fil ; l'interface ne fait que lui envoyer des demandes : une interface figée n'arrête
//! jamais le son.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use super::continuous::{loudness_gain, prepare, Event, Mixer, MixerSource, Prepared};
use crate::error::AppError;
use crate::library::Library;

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct QueueStatus {
    pub active: bool,
    pub current: Option<i64>,
    /// Morceau suivant déjà préparé (décodé en mémoire).
    pub next: Option<i64>,
    pub next_ready: bool,
    /// Morceaux à venir, dans l'ordre (le suivant en premier).
    pub queue: Vec<i64>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub fade_ms: u32,
    /// « fade », « filter », « echo », « cut ».
    pub kind: String,
    pub match_bpm: bool,
    /// Vitesse de lecture du morceau en cours (1 = tempo d'origine ; autre pendant un calage).
    pub rate: f64,
    /// Morceaux sautés (illisibles ou manquants) : identifiant et raison.
    pub skipped: Vec<(i64, String)>,
    /// Sortie principale utilisée.
    pub output: String,
    pub stopping: bool,
}

enum Ctl {
    Start(Vec<i64>),
    Add(Vec<i64>, Option<usize>),
    Remove(usize),
    Move(usize, usize),
    Skip,
    Stop,
    Fade(u32),
    /// Type de transition et calage des tempos.
    Options(String, bool),
}

struct Inner {
    status: QueueStatus,
    /// File d'attente (sans le morceau en cours ni le suivant déjà préparé).
    pending: Vec<i64>,
}

pub struct Continuous {
    tx: Sender<Ctl>,
    inner: Arc<Mutex<Inner>>,
    active: Arc<AtomicBool>,
}

impl Continuous {
    pub fn spawn(lib: Arc<Library>, app: Option<AppHandle>) -> Arc<Continuous> {
        let (tx, rx) = channel();
        let inner = Arc::new(Mutex::new(Inner { status: QueueStatus::default(), pending: vec![] }));
        let active = Arc::new(AtomicBool::new(false));
        let me = Arc::new(Continuous { tx, inner: inner.clone(), active: active.clone() });
        std::thread::Builder::new()
            .name("lecture-continue".into())
            .spawn(move || run(rx, inner, active, lib, app))
            .ok();
        me
    }

    pub fn active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    pub fn status(&self) -> QueueStatus {
        self.inner.lock().map(|i| i.status.clone()).unwrap_or_default()
    }

    fn send(&self, c: Ctl) -> Result<(), AppError> {
        self.tx.send(c).map_err(|_| AppError::InvalidSetting("lecture continue indisponible".into()))
    }
    pub fn start(&self, ids: Vec<i64>) -> Result<(), AppError> {
        self.send(Ctl::Start(ids))
    }
    /// `at` : position dans la file à venir (0 = lire ensuite), `None` = à la fin.
    pub fn add(&self, ids: Vec<i64>, at: Option<usize>) -> Result<(), AppError> {
        self.send(Ctl::Add(ids, at))
    }
    pub fn remove(&self, index: usize) -> Result<(), AppError> {
        self.send(Ctl::Remove(index))
    }
    pub fn move_item(&self, from: usize, to: usize) -> Result<(), AppError> {
        self.send(Ctl::Move(from, to))
    }
    pub fn skip(&self) -> Result<(), AppError> {
        self.send(Ctl::Skip)
    }
    pub fn stop(&self) -> Result<(), AppError> {
        self.send(Ctl::Stop)
    }
    pub fn set_fade(&self, ms: u32) -> Result<(), AppError> {
        self.send(Ctl::Fade(ms))
    }
    pub fn set_options(&self, kind: String, match_bpm: bool) -> Result<(), AppError> {
        self.send(Ctl::Options(kind, match_bpm))
    }
}

/// Empêche la mise en veille de l'ordinateur pendant la lecture.
struct NoSleep {
    #[cfg(target_os = "macos")]
    child: Option<std::process::Child>,
}

impl NoSleep {
    fn on() -> NoSleep {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
            SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED);
        }
        #[cfg(target_os = "macos")]
        {
            let child = std::process::Command::new("caffeinate").args(["-i", "-w", &std::process::id().to_string()]).spawn().ok();
            return NoSleep { child };
        }
        #[allow(unreachable_code)]
        NoSleep {
            #[cfg(target_os = "macos")]
            child: None,
        }
    }
}

impl Drop for NoSleep {
    fn drop(&mut self) {
        #[cfg(windows)]
        unsafe {
            use windows_sys::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS};
            SetThreadExecutionState(ES_CONTINUOUS);
        }
        #[cfg(target_os = "macos")]
        if let Some(c) = &mut self.child {
            let _ = c.kill();
        }
    }
}

fn setting(conn: &rusqlite::Connection, key: &str) -> Option<String> {
    crate::settings::get(conn, key).ok().flatten()
}

/// Prépare un morceau (décodage complet en mémoire) : chemin, gain, repères de fondu Rekordbox.
fn load(lib: &Library, id: i64) -> Result<Prepared, String> {
    let conn = crate::db::open_worker(lib.db_path()).map_err(|e| e.to_string())?;
    let rows = crate::library::query::rows(&conn, &[id], &lib.mounts()).map_err(|e| e.to_string())?;
    let row = rows.first().ok_or("morceau inconnu")?;
    let path = row.path.clone().ok_or("disque débranché")?;
    if !std::path::Path::new(&path).exists() {
        return Err("fichier introuvable".into());
    }
    let target: f64 = setting(&conn, "continuous_target").and_then(|v| v.parse().ok()).unwrap_or(-9.0);
    let gain = loudness_gain(row.lufs, target);
    let (fin, fout) = crate::rekordbox::fade_marks(&conn, id);
    let mut p = prepare(id, std::path::Path::new(&path), gain, fin, fout)?;
    // BPM : tag, sinon analyse (pour caler les tempos pendant la transition).
    p.bpm = row.bpm.filter(|b| *b > 0.0).or_else(|| {
        conn.query_row("SELECT bpm FROM analysis WHERE track_id = ?1", [id], |r| r.get::<_, Option<f64>>(0)).ok().flatten().filter(|b| *b > 0.0)
    });
    Ok(p)
}

/// Préparation en cours du suivant : identifiant et résultat (quand il est prêt).
type Loading = Option<(i64, Option<Result<Prepared, String>>)>;

fn run(rx: Receiver<Ctl>, inner: Arc<Mutex<Inner>>, active: Arc<AtomicBool>, lib: Arc<Library>, app: Option<AppHandle>) {
    let emit = |ev: &str, payload: serde_json::Value| {
        if let Some(a) = &app {
            let _ = a.emit(ev, payload);
        }
    };
    let mixer = Arc::new(Mutex::new(Mixer::new(6000)));
    let mut sink: Option<rodio::MixerDeviceSink> = None;
    let mut _player: Option<rodio::Player> = None;
    let mut no_sleep: Option<NoSleep> = None;
    // Préparation en cours du suivant : (identifiant, résultat attendu).
    let loading: Arc<Mutex<Loading>> = Arc::new(Mutex::new(None));
    let output_lost = Arc::new(AtomicBool::new(false));
    let mut last_emit = Instant::now();

    let open_output = |mixer: &Arc<Mutex<Mixer>>, lost: &Arc<AtomicBool>, name: Option<String>| -> Result<(rodio::MixerDeviceSink, rodio::Player, String, bool), String> {
        let (mut s, fell_back) = super::route::open_watched(name.as_deref(), Some(lost.clone()))?;
        s.log_on_drop(false);
        let p = rodio::Player::connect_new(s.mixer());
        p.append(MixerSource::new(mixer.clone()));
        p.play();
        Ok((s, p, name.filter(|_| !fell_back).unwrap_or_default(), fell_back))
    };

    loop {
        let is_active = active.load(Ordering::Relaxed);
        match rx.recv_timeout(Duration::from_millis(if is_active { 100 } else { 1000 })) {
            Ok(Ctl::Start(ids)) => {
                let conn = crate::db::open_worker(lib.db_path()).ok();
                let fade = conn.as_ref().and_then(|c| setting(c, "continuous_fade")).and_then(|v| v.parse::<u32>().ok()).unwrap_or(6) * 1000;
                let out_name = conn.as_ref().and_then(|c| setting(c, "audio_main_output")).filter(|s| !s.is_empty());
                let phones = conn.as_ref().and_then(|c| setting(c, "audio_headphone_output")).filter(|s| !s.is_empty());
                super::route::set_headphone(phones);
                let kind = conn.as_ref().and_then(|c| setting(c, "continuous_transition")).unwrap_or_else(|| "fade".into());
                let match_bpm = conn.as_ref().and_then(|c| setting(c, "continuous_match_bpm")).map(|v| v != "false").unwrap_or(true);
                if let Ok(mut m) = mixer.lock() {
                    *m = Mixer::new(fade);
                    m.kind = super::continuous::Kind::parse(&kind);
                    m.match_bpm = match_bpm;
                }
                match open_output(&mixer, &output_lost, out_name) {
                    Ok((s, p, name, fell_back)) => {
                        sink = Some(s);
                        _player = Some(p);
                        if fell_back {
                            emit("continuous:notice", serde_json::json!({ "kind": "fallback" }));
                        }
                        super::route::set_continuous(true);
                        active.store(true, Ordering::Relaxed);
                        no_sleep = Some(NoSleep::on());
                        if let Ok(mut i) = inner.lock() {
                            i.pending = ids;
                            i.status = QueueStatus { active: true, fade_ms: fade, output: name, kind: kind.clone(), match_bpm, rate: 1.0, ..Default::default() };
                        }
                        log::info!("Lecture continue : départ");
                    }
                    Err(e) => {
                        log::error!("Lecture continue : sortie son indisponible : {e}");
                        emit("continuous:notice", serde_json::json!({ "kind": "no_output" }));
                    }
                }
            }
            Ok(Ctl::Add(ids, at)) => {
                if let Ok(mut i) = inner.lock() {
                    let at = at.unwrap_or(i.pending.len()).min(i.pending.len());
                    i.pending.splice(at..at, ids);
                }
            }
            Ok(Ctl::Remove(index)) => {
                if let Ok(mut i) = inner.lock() {
                    if index < i.pending.len() {
                        i.pending.remove(index);
                    }
                }
            }
            Ok(Ctl::Move(from, to)) => {
                if let Ok(mut i) = inner.lock() {
                    if from < i.pending.len() {
                        let x = i.pending.remove(from);
                        let to = to.min(i.pending.len());
                        i.pending.insert(to, x);
                    }
                }
            }
            Ok(Ctl::Skip) => {
                if let Ok(mut m) = mixer.lock() {
                    if m.has_next() {
                        m.skip();
                    }
                }
            }
            Ok(Ctl::Stop) => {
                if let Ok(mut m) = mixer.lock() {
                    m.stop(3000);
                }
                if let Ok(mut i) = inner.lock() {
                    i.status.stopping = true;
                }
            }
            Ok(Ctl::Options(kind, match_bpm)) => {
                if let Ok(mut m) = mixer.lock() {
                    m.kind = super::continuous::Kind::parse(&kind);
                    m.match_bpm = match_bpm;
                }
                if let Ok(mut i) = inner.lock() {
                    i.status.kind = kind;
                    i.status.match_bpm = match_bpm;
                }
            }
            Ok(Ctl::Fade(ms)) => {
                if let Ok(mut m) = mixer.lock() {
                    m.set_fade_ms(ms);
                }
                if let Ok(mut i) = inner.lock() {
                    i.status.fade_ms = ms;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if !active.load(Ordering::Relaxed) {
            continue;
        }

        // Sortie perdue (carte son débranchée) : bascule sur la sortie par défaut.
        if output_lost.swap(false, Ordering::Relaxed) {
            if let Ok((s, p, _, _)) = open_output(&mixer, &output_lost, None) {
                sink = Some(s);
                _player = Some(p);
                emit("continuous:notice", serde_json::json!({ "kind": "fallback" }));
            }
        }

        // Le suivant : préparé dès que possible (décodé en mémoire, bien avant son départ).
        let need_next = mixer.lock().map(|m| !m.has_next()).unwrap_or(false);
        if need_next {
            let mut l = loading.lock().unwrap_or_else(|p| p.into_inner());
            match l.take() {
                None => {
                    let next = inner.lock().ok().and_then(|mut i| if i.pending.is_empty() { None } else { Some(i.pending.remove(0)) });
                    if let Some(id) = next {
                        *l = Some((id, None));
                        if let Ok(mut i) = inner.lock() {
                            i.status.next = Some(id);
                        }
                        let slot = loading.clone();
                        let lib = lib.clone();
                        std::thread::spawn(move || {
                            let r = load(&lib, id);
                            if let Ok(mut s) = slot.lock() {
                                *s = Some((id, Some(r)));
                            }
                        });
                    }
                }
                Some((id, None)) => *l = Some((id, None)),
                Some((id, Some(Ok(p)))) => {
                    if let Ok(mut m) = mixer.lock() {
                        m.set_next(Some(p));
                    }
                    if let Ok(mut i) = inner.lock() {
                        i.status.next = Some(id);
                    }
                }
                Some((id, Some(Err(e)))) => {
                    // Illisible ou manquant : sauté, signalé, journalisé ; le suivant est préparé.
                    log::warn!("Lecture continue : morceau {id} sauté ({e})");
                    emit("continuous:notice", serde_json::json!({ "kind": "skipped", "id": id, "reason": e }));
                    if let Ok(mut i) = inner.lock() {
                        i.status.skipped.push((id, e));
                        i.status.next = None;
                    }
                }
            }
        }

        // Événements du mélangeur.
        let events: Vec<Event> = mixer.lock().map(|mut m| std::iter::from_fn(|| m.pop_event()).collect()).unwrap_or_default();
        for e in events {
            match e {
                Event::Started(id) => {
                    if let Ok(mut i) = inner.lock() {
                        i.status.current = Some(id);
                        if i.status.next == Some(id) {
                            i.status.next = None;
                        }
                    }
                    // Historique de la soirée.
                    if let Ok(c) = crate::db::open_worker(lib.db_path()) {
                        let _ = c.execute(
                            "INSERT OR IGNORE INTO plays (track_id, played_at, source) VALUES (?1, strftime('%Y-%m-%d %H:%M:%S', 'now', 'localtime'), 'continuous')",
                            [id],
                        );
                    }
                    emit("continuous:started", serde_json::json!({ "id": id }));
                }
                Event::Finished(_) => {}
                Event::Starved => log::warn!("Lecture continue : plus rien à lire"),
                Event::Stopped => {
                    active.store(false, Ordering::Relaxed);
                    super::route::set_continuous(false);
                    _player = None;
                    sink = None;
                    no_sleep = None;
                    if let Ok(mut i) = inner.lock() {
                        i.pending.clear();
                        i.status = QueueStatus::default();
                    }
                    if let Ok(mut l) = loading.lock() {
                        *l = None;
                    }
                    log::info!("Lecture continue : arrêt");
                }
            }
        }
        let _ = &sink;
        let _ = &no_sleep;

        // État pour l'interface, deux fois par seconde.
        if last_emit.elapsed() >= Duration::from_millis(500) {
            last_emit = Instant::now();
            let pos = mixer.lock().ok().and_then(|m| m.position());
            let st = inner.lock().ok().map(|mut i| {
                if let Some((id, p, d)) = pos {
                    i.status.current = Some(id);
                    i.status.position_ms = p;
                    i.status.duration_ms = d;
                }
                i.status.next_ready = mixer.lock().map(|m| m.has_next()).unwrap_or(false);
                i.status.rate = mixer.lock().map(|m| m.current_rate()).unwrap_or(1.0);
                i.status.queue = i.status.next.into_iter().chain(i.pending.iter().copied()).collect();
                i.status.active = active.load(Ordering::Relaxed);
                i.status.clone()
            });
            if let Some(st) = st {
                emit("continuous:state", serde_json::to_value(&st).unwrap_or_default());
            }
        }
    }
}
