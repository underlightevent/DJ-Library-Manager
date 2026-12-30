//! Lecteur audio. Un fil dédié possède la sortie son (rodio / cpal) ; l'interface lui
//! envoie des ordres et reçoit l'état (« player:state ») environ 5 fois par seconde.
//! La sortie son n'est ouverte qu'à la première lecture : sans carte son, l'application
//! démarre quand même.

use std::num::NonZero;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rodio::source::SeekError;
use rodio::{ChannelCount, SampleRate, Source};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use super::decode::Decoder;

/// Traitement « Remaster » appliqué en direct pendant l'écoute (phase 7) : réglages
/// modifiables à tout moment, bascule avant / après au même volume perçu.
#[derive(Debug, Clone)]
pub struct Live {
    pub settings: crate::remaster::dsp::Settings,
    /// Gain avant le limiteur pour atteindre le volume cible.
    pub gain_db: f64,
    /// Vrai : son d'origine (« avant »), au même volume perçu que le résultat.
    pub bypass: bool,
    pub bypass_gain_db: f64,
    /// Augmenté à chaque changement de réglages (le traitement est alors reconstruit).
    pub version: u64,
}

pub type LiveHandle = Arc<Mutex<Live>>;

/// Source rodio alimentée par notre décodeur Symphonia.
struct FileSource {
    dec: Decoder,
    buf: Vec<f32>,
    pos: usize,
    done: bool,
    live: Option<LiveHandle>,
    processor: Option<(u64, crate::remaster::dsp::Processor)>,
    raw: Vec<f32>,
    /// Position dans le fichier (en trames), pour la coupe et les fondus de l'écoute Remaster.
    fpos: u64,
}

impl FileSource {
    fn new(dec: Decoder, live: Option<LiveHandle>) -> FileSource {
        // Traitement en direct : mono et stéréo seulement.
        let live = live.filter(|_| dec.channels <= 2);
        FileSource { dec, buf: Vec::new(), pos: 0, done: false, live, processor: None, raw: Vec::new(), fpos: 0 }
    }

    /// Bloc suivant, traité si un Remaster est en cours d'écoute.
    fn refill(&mut self) -> Result<bool, String> {
        let Some(live) = self.live.clone() else { return self.dec.next_block(&mut self.buf) };
        let st = live.lock().map(|l| l.clone()).map_err(|_| "état indisponible".to_string())?;
        let rate = self.dec.sample_rate;
        let ch = self.dec.channels.max(1) as usize;
        let trim = crate::remaster::dsp::Trim::new(&st.settings, rate);
        // Avant le début gardé : on saute directement au début.
        if self.fpos < trim.start {
            self.dec.seek_ms(trim.start * 1000 / rate.max(1) as u64)?;
            self.fpos = trim.start;
        }
        if trim.end.map(|e| self.fpos >= e).unwrap_or(false) {
            return Ok(false);
        }
        if !self.dec.next_block(&mut self.raw)? {
            return Ok(false);
        }
        // Partie gardée du bloc (fin de la coupe).
        let frames = (self.raw.len() / ch) as u64;
        if let Some(e) = trim.end {
            let keep = e.saturating_sub(self.fpos).min(frames) as usize;
            self.raw.truncate(keep * ch);
        }
        let k = self.fpos - trim.start;
        self.fpos += frames;
        let total = self.dec.duration_ms.map(|ms| ms * rate as u64 / 1000);
        let mut fade = crate::remaster::dsp::Fade::new(&st.settings, rate, trim.kept_len(total));
        fade.set_pos(k);
        if st.bypass {
            let g = 10f32.powf(st.bypass_gain_db as f32 / 20.0);
            self.buf.clear();
            self.buf.extend(self.raw.iter().map(|x| (x * g).clamp(-1.0, 1.0)));
            fade.apply(&mut self.buf, ch);
            return Ok(true);
        }
        let rebuild = self.processor.as_ref().map(|(v, _)| *v != st.version).unwrap_or(true);
        if rebuild {
            self.processor = Some((st.version, crate::remaster::dsp::Processor::new(&st.settings, self.dec.sample_rate, self.dec.channels, st.gain_db)));
        }
        if let Some((_, p)) = self.processor.as_mut() {
            p.process(&self.raw, &mut self.buf);
        }
        fade.apply(&mut self.buf, ch);
        Ok(true)
    }
}

impl Iterator for FileSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        while self.pos >= self.buf.len() {
            if self.done {
                return None;
            }
            self.pos = 0;
            match self.refill() {
                Ok(true) => {}
                Ok(false) => {
                    self.done = true;
                    return None;
                }
                Err(e) => {
                    log::warn!("Lecture interrompue : {e}");
                    self.done = true;
                    return None;
                }
            }
        }
        let s = self.buf[self.pos];
        self.pos += 1;
        Some(s)
    }
}

impl Source for FileSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        NonZero::new(self.dec.channels).unwrap_or(NonZero::<u16>::MIN)
    }
    fn sample_rate(&self) -> SampleRate {
        NonZero::new(self.dec.sample_rate).unwrap_or(NonZero::<u32>::MIN)
    }
    fn total_duration(&self) -> Option<Duration> {
        self.dec.duration_ms.map(Duration::from_millis)
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        self.dec
            .seek_ms(pos.as_millis() as u64)
            .map_err(|_| SeekError::NotSupported { underlying_source: "fichier" })?;
        self.buf.clear();
        self.pos = 0;
        self.done = false;
        self.fpos = pos.as_millis() as u64 * self.dec.sample_rate as u64 / 1000;
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub track_id: Option<i64>,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    /// Le morceau vient de se terminer (l'interface passe au suivant).
    pub ended: bool,
    pub error: Option<String>,
    /// Extrait d'un titre de l'écran Sorties (pas un fichier de la bibliothèque).
    pub external: Option<External>,
}

/// Ce que la barre du lecteur affiche pour un extrait.
#[derive(Debug, Clone, Default, Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct External {
    /// Identifiant choisi par l'interface (position dans la liste affichée).
    pub key: String,
    pub title: String,
    pub version: Option<String>,
    pub artists: Vec<String>,
    pub cover_url: Option<String>,
    /// « deezer » ou « apple »
    pub service: String,
}

/// Ce qu'il faut lire : un fichier, ou un son gardé en mémoire (avec son extension).
#[derive(Clone)]
pub enum Src {
    Path(PathBuf),
    Bytes(Vec<u8>, String),
    /// Essai d'un enchaînement entre deux morceaux (phase 8).
    Transition(Box<crate::prep::transition::Plan>),
    /// Boucle sans fin (passage suivi de quelques trames de suite pour le raccord).
    Loop(Vec<f32>, u32, u16),
}

/// Lecture en boucle d'un passage, avec le même fondu enchaîné aux raccords qu'à l'export,
/// jusqu'à l'arrêt.
pub struct LoopSource {
    data: Vec<f32>,
    ch: usize,
    rate: u32,
    /// Longueur de la boucle (trames).
    len: usize,
    xfade: usize,
    /// Trame courante dans la boucle, numéro du tour.
    k: usize,
    lap: u64,
    c: usize,
}

impl LoopSource {
    pub fn new(data: Vec<f32>, rate: u32, ch: u16, xfade: usize) -> LoopSource {
        let ch = ch.max(1) as usize;
        let len = (data.len() / ch).saturating_sub(xfade).max(1);
        LoopSource { data, ch, rate, len, xfade, k: 0, lap: 0, c: 0 }
    }
}

impl Iterator for LoopSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let i = self.k * self.ch + self.c;
        let mut v = self.data.get(i).copied().unwrap_or(0.0);
        // Début d'un nouveau tour : la suite du passage s'efface sous son début.
        if self.lap > 0 && self.k < self.xfade {
            let x = (self.k as f32 + 0.5) / self.xfade as f32 * std::f32::consts::FRAC_PI_2;
            let old = self.data.get((self.len + self.k) * self.ch + self.c).copied().unwrap_or(0.0);
            v = old * x.cos() + v * x.sin();
        }
        self.c += 1;
        if self.c == self.ch {
            self.c = 0;
            self.k += 1;
            if self.k >= self.len {
                self.k = 0;
                self.lap += 1;
            }
        }
        Some(v)
    }
}

impl Source for LoopSource {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        NonZero::new(self.ch as u16).unwrap_or(NonZero::<u16>::MIN)
    }
    fn sample_rate(&self) -> SampleRate {
        NonZero::new(self.rate).unwrap_or(NonZero::<u32>::MIN)
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), SeekError> {
        let f = (pos.as_secs_f64() * self.rate as f64) as usize;
        self.k = f % self.len;
        self.lap = (f / self.len) as u64;
        self.c = 0;
        Ok(())
    }
}

enum Cmd {
    Load { track_id: Option<i64>, src: Src, duration_ms: u64, autoplay: bool, external: Option<External>, live: Option<LiveHandle> },
    /// Reprend la lecture. Morceau terminé : il repart du début (`path` : son chemin actuel,
    /// s'il a été renommé ou déplacé pendant l'écoute).
    Play(Option<PathBuf>),
    Pause,
    Seek(u64),
    Volume(f32),
    Stop,
}

#[derive(Clone)]
pub struct PlayerHandle {
    tx: Sender<Cmd>,
    pub state: Arc<Mutex<PlayerState>>,
}

impl PlayerHandle {
    pub fn spawn(app: Option<AppHandle>) -> PlayerHandle {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(Mutex::new(PlayerState { volume: 0.8, ..Default::default() }));
        let st = state.clone();
        std::thread::Builder::new()
            .name("lecteur".into())
            .spawn(move || run(rx, st, app))
            .expect("impossible de démarrer le lecteur");
        PlayerHandle { tx, state }
    }

    pub fn load(&self, track_id: i64, path: PathBuf, duration_ms: u64, autoplay: bool) {
        let _ = self.tx.send(Cmd::Load { track_id: Some(track_id), src: Src::Path(path), duration_ms, autoplay, external: None, live: None });
    }
    /// Écoute d'un morceau avec le traitement Remaster en direct.
    pub fn load_live(&self, track_id: i64, path: PathBuf, duration_ms: u64, live: LiveHandle) {
        let _ = self.tx.send(Cmd::Load { track_id: Some(track_id), src: Src::Path(path), duration_ms, autoplay: true, external: None, live: Some(live) });
    }
    /// Essai d'un enchaînement (écoute seulement).
    pub fn load_transition(&self, plan: crate::prep::transition::Plan, external: External) {
        let _ = self.tx.send(Cmd::Load { track_id: None, src: Src::Transition(Box::new(plan)), duration_ms: 0, autoplay: true, external: Some(external), live: None });
    }
    /// Boucle sans fin (écoute d'un passage de DJ edit) ; `data` : passage + raccord.
    pub fn load_loop(&self, data: Vec<f32>, rate: u32, channels: u16, external: External) {
        let _ = self.tx.send(Cmd::Load { track_id: None, src: Src::Loop(data, rate, channels), duration_ms: 0, autoplay: true, external: Some(external), live: None });
    }
    /// Fichier d'écoute qui n'est pas un morceau de la bibliothèque (aperçu de DJ edit).
    pub fn load_external_file(&self, path: PathBuf, duration_ms: u64, external: External) {
        let _ = self.tx.send(Cmd::Load { track_id: None, src: Src::Path(path), duration_ms, autoplay: true, external: Some(external), live: None });
    }
    /// Extrait gardé en mémoire (`ext` : « mp3 » ou « m4a »).
    pub fn load_bytes(&self, bytes: Vec<u8>, ext: &str, external: External, autoplay: bool) {
        let _ = self.tx.send(Cmd::Load {
            track_id: None,
            src: Src::Bytes(bytes, ext.to_string()),
            duration_ms: 30_000,
            autoplay,
            external: Some(external),
            live: None,
        });
    }
    pub fn play(&self) {
        let _ = self.tx.send(Cmd::Play(None));
    }
    /// Lecture d'un morceau de la bibliothèque déjà terminé, à son emplacement actuel.
    pub fn replay(&self, path: Option<PathBuf>) {
        let _ = self.tx.send(Cmd::Play(path));
    }
    pub fn pause(&self) {
        let _ = self.tx.send(Cmd::Pause);
    }
    pub fn seek(&self, ms: u64) {
        let _ = self.tx.send(Cmd::Seek(ms));
    }
    pub fn set_volume(&self, v: f32) {
        let _ = self.tx.send(Cmd::Volume(v.clamp(0.0, 1.0)));
    }
    pub fn stop(&self) {
        let _ = self.tx.send(Cmd::Stop);
    }
    pub fn snapshot(&self) -> PlayerState {
        self.state.lock().map(|s| s.clone()).unwrap_or_default()
    }
}

/// File de lecture neuve, branchée sur la sortie (voir l'appel dans `run`).
fn fresh_player(mixer: &rodio::mixer::Mixer, volume: f32) -> rodio::Player {
    let p = rodio::Player::connect_new(mixer);
    p.set_volume(volume);
    p
}

fn run(rx: Receiver<Cmd>, state: Arc<Mutex<PlayerState>>, app: Option<AppHandle>) {
    let mut output: Option<rodio::MixerDeviceSink> = None;
    let mut player: Option<rodio::Player> = None;
    // Sortie ouverte : None = principale (par défaut), Some(nom) = casque (lecture continue).
    let mut out_dev: Option<String> = None;
    let emit = |s: &PlayerState| {
        if let Some(app) = &app {
            let _ = app.emit("player:state", s);
        }
    };
    let set = |f: &dyn Fn(&mut PlayerState)| -> PlayerState {
        let mut s = state.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut s);
        s.clone()
    };
    // Dernier son chargé : gardé pour le relancer une fois terminé (Play, ou clic sur l'onde).
    let mut last: Option<Cmd> = None;
    let mut todo: std::collections::VecDeque<Cmd> = Default::default();
    loop {
        let playing = player.as_ref().map(|p| !p.is_paused() && !p.empty()).unwrap_or(false);
        let timeout = if playing { Duration::from_millis(200) } else { Duration::from_secs(3600) };
        // Suite d'une relance : elle n'en déclenche pas une autre (fichier devenu illisible).
        let follow_up = !todo.is_empty();
        let next = match todo.pop_front() {
            Some(c) => Ok(c),
            None => rx.recv_timeout(timeout),
        };
        match next {
            Ok(cmd) => match cmd {
                Cmd::Load { track_id, src, duration_ms, autoplay, external, live } => {
                    last = match &src {
                        Src::Loop(..) => None, // sans fin : jamais terminée
                        _ => Some(Cmd::Load { track_id, src: src.clone(), duration_ms, autoplay: true, external: external.clone(), live: live.clone() }),
                    };
                    // Lecture continue active : la salle lui est réservée ; casque ou rien.
                    let want = match super::route::secondary_output() {
                        Ok(w) => w,
                        Err(()) => {
                            emit(&set(&|s| {
                                s.playing = false;
                                s.error = Some("continuous_active".into());
                            }));
                            continue;
                        }
                    };
                    if output.is_some() && out_dev != want {
                        if let Some(p) = &player {
                            p.clear();
                        }
                        player = None;
                        output = None;
                    }
                    if output.is_none() {
                        out_dev = want.clone();
                        match super::route::open(want.as_deref()).map(|(o, _)| o) {
                            Ok(mut o) => {
                                o.log_on_drop(false);
                                output = Some(o);
                            }
                            Err(e) => {
                                log::error!("Sortie son indisponible : {e}");
                                emit(&set(&|s| s.error = Some("audio_output".into())));
                                continue;
                            }
                        }
                    }
                    // Une file neuve pour chaque morceau : la conversion vers la sortie son se règle
                    // alors sur la fréquence et le nombre de voies de CE morceau. En gardant la
                    // même file, un morceau à 48 kHz après un morceau à 44,1 kHz était lu au ralenti.
                    if let Some(old) = player.take() {
                        old.stop();
                    }
                    let Some(o) = output.as_ref() else { continue };
                    player = Some(fresh_player(o.mixer(), state.lock().map(|s| s.volume).unwrap_or(0.8)));
                    let p = player.as_ref().expect("lecteur prêt");
                    if let Src::Loop(data, rate, ch) = src {
                        let len_ms = ((data.len() / ch.max(1) as usize).saturating_sub(crate::prep::djedit::XFADE)) as u64 * 1000 / rate.max(1) as u64;
                        p.append(LoopSource::new(data, rate, ch, crate::prep::djedit::XFADE));
                        p.play();
                        emit(&set(&|s| {
                            s.track_id = None;
                            s.external = external.clone();
                            s.playing = true;
                            s.position_ms = 0;
                            s.duration_ms = len_ms;
                            s.ended = false;
                            s.error = None;
                        }));
                        continue;
                    }
                    if let Src::Transition(plan) = src {
                        let dur = plan.total_ms as u64;
                        match crate::prep::transition::MixSource::new(*plan) {
                            Ok(mix) => {
                                p.append(mix);
                                p.play();
                                emit(&set(&|s| {
                                    s.track_id = None;
                                    s.external = external.clone();
                                    s.playing = true;
                                    s.position_ms = 0;
                                    s.duration_ms = dur;
                                    s.ended = false;
                                    s.error = None;
                                }));
                            }
                            Err(e) => {
                                log::warn!("Enchaînement impossible : {e}");
                                emit(&set(&|s| s.error = Some("unreadable".into())));
                            }
                        }
                        continue;
                    }
                    let (opened, what) = match src {
                        Src::Transition(_) | Src::Loop(..) => unreachable!(),
                        Src::Path(path) => (Decoder::open(&path), path.display().to_string()),
                        Src::Bytes(bytes, ext) => (Decoder::open_bytes(bytes, &ext), "extrait".to_string()),
                    };
                    match opened {
                        Ok(dec) => {
                            let dur = dec.duration_ms.filter(|d| *d > 0).unwrap_or(duration_ms);
                            p.append(FileSource::new(dec, live.clone()));
                            if autoplay {
                                p.play();
                            } else {
                                p.pause();
                            }
                            emit(&set(&|s| {
                                s.track_id = track_id;
                                s.external = external.clone();
                                s.playing = autoplay;
                                s.position_ms = 0;
                                s.duration_ms = dur;
                                s.ended = false;
                                s.error = None;
                            }));
                        }
                        Err(e) => {
                            log::warn!("Lecture impossible de {what} : {e}");
                            emit(&set(&|s| {
                                s.track_id = track_id;
                                s.external = external.clone();
                                s.playing = false;
                                s.error = Some("unreadable".into());
                            }));
                        }
                    }
                }
                Cmd::Play(path) => {
                    if player.as_ref().is_some_and(|p| !p.empty()) {
                        if let Some(p) = &player {
                            p.play();
                        }
                        emit(&set(&|s| s.playing = true));
                    } else if let Some(mut again) = last.take() {
                        // Terminé : la file du lecteur est vide, le son est rechargé depuis le début.
                        if let (Cmd::Load { src: src @ Src::Path(_), .. }, Some(p)) = (&mut again, path) {
                            *src = Src::Path(p);
                        }
                        todo.push_back(again);
                    }
                }
                Cmd::Pause => {
                    if let Some(p) = &player {
                        p.pause();
                    }
                    let pos = player.as_ref().map(|p| p.get_pos().as_millis() as u64).unwrap_or(0);
                    emit(&set(&|s| {
                        s.playing = false;
                        s.position_ms = pos;
                    }));
                }
                Cmd::Seek(ms) => {
                    if player.as_ref().is_none_or(|p| p.empty()) {
                        // Terminé : un clic sur l'onde relance le morceau à cet endroit.
                        if let Some(again) = last.take().filter(|_| !follow_up) {
                            todo.push_back(again);
                            todo.push_back(Cmd::Seek(ms));
                        }
                    } else if let Some(p) = &player {
                        if let Err(e) = p.try_seek(Duration::from_millis(ms)) {
                            log::warn!("Déplacement impossible : {e}");
                        }
                        let pos = p.get_pos().as_millis() as u64;
                        emit(&set(&|s| s.position_ms = pos));
                    }
                }
                Cmd::Volume(v) => {
                    if let Some(p) = &player {
                        p.set_volume(v);
                    }
                    emit(&set(&|s| s.volume = v));
                }
                Cmd::Stop => {
                    last = None;
                    if let Some(p) = &player {
                        p.clear();
                    }
                    emit(&set(&|s| {
                        s.playing = false;
                        s.track_id = None;
                        s.external = None;
                        s.position_ms = 0;
                    }));
                }
            },
            Err(RecvTimeoutError::Timeout) => {
                let Some(p) = &player else { continue };
                if p.empty() {
                    // Fin du morceau
                    emit(&set(&|s| {
                        if s.playing {
                            s.ended = true;
                        }
                        s.playing = false;
                        s.position_ms = s.duration_ms;
                    }));
                } else {
                    let pos = p.get_pos().as_millis() as u64;
                    emit(&set(&|s| {
                        s.position_ms = pos;
                        s.ended = false;
                    }));
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

#[cfg(test)]
mod replay_tests {
    use super::*;

    /// Vraie sortie son nécessaire (volume à zéro) : à lancer à la main.
    #[test]
    #[ignore]
    fn morceau_termine_relance() {
        let dir = tempfile::tempdir().unwrap();
        let p = crate::testdata::write(dir.path(), "a.mp3", &crate::testdata::mp3_bytes());
        let h = PlayerHandle::spawn(None);
        let wait = |ended: bool| {
            for _ in 0..100 {
                std::thread::sleep(Duration::from_millis(50));
                if h.snapshot().ended == ended && (ended || h.snapshot().playing) {
                    return true;
                }
            }
            false
        };
        h.set_volume(0.0);
        h.load(7, p.clone(), 1000, true);
        assert!(wait(true), "fin du morceau");
        assert_eq!(h.snapshot().track_id, Some(7), "il reste affiché");
        h.play();
        assert!(wait(false), "Play le relance");
        assert!(wait(true));
        // Renommé après la fin : relancé à son nouvel emplacement, par Play puis par l'onde.
        let q = dir.path().join("b.mp3");
        std::fs::rename(&p, &q).unwrap();
        h.replay(Some(q.clone()));
        assert!(wait(false));
        assert!(wait(true));
        h.seek(100);
        assert!(wait(false), "un clic sur l'onde le relance");
        assert!(wait(true));
        // Fichier disparu : une erreur, pas de boucle.
        std::fs::remove_file(&q).unwrap();
        h.seek(100);
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(h.snapshot().error.as_deref(), Some("unreadable"));
        assert!(!h.snapshot().playing);
    }
}

#[cfg(test)]
mod loop_tests {
    use super::*;

    #[test]
    fn boucle_sans_fin_et_sans_clic() {
        let x = crate::prep::djedit::XFADE;
        let data: Vec<f32> = (0..(2000 + x)).flat_map(|i| { let v = (i as f32 * 0.003).sin(); [v, v] }).collect();
        let src = LoopSource::new(data, 44_100, 2, x);
        let out: Vec<f32> = src.take(2000 * 2 * 5).collect();
        assert_eq!(out.len(), 20_000, "elle ne s'arrête pas d'elle-même");
        let step = out.chunks(2).map(|f| f[0]).collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!(step < 0.05, "{step}");
    }
}

#[cfg(test)]
mod speed_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// Son de test qui ne dit pas la longueur de ses blocs (comme un fichier décodé).
    struct Tone {
        rate: u32,
        ch: u16,
        left: usize,
        used: Arc<AtomicUsize>,
    }
    impl Iterator for Tone {
        type Item = f32;
        fn next(&mut self) -> Option<f32> {
            if self.left == 0 {
                return None;
            }
            self.left -= 1;
            self.used.fetch_add(1, Ordering::Relaxed);
            Some(0.1)
        }
    }
    impl Source for Tone {
        fn current_span_len(&self) -> Option<usize> {
            None
        }
        fn channels(&self) -> ChannelCount {
            NonZero::new(self.ch).unwrap()
        }
        fn sample_rate(&self) -> SampleRate {
            NonZero::new(self.rate).unwrap()
        }
        fn total_duration(&self) -> Option<Duration> {
            None
        }
    }

    fn tone(rate: u32, ch: u16, secs: f32, used: &Arc<AtomicUsize>) -> Tone {
        Tone { rate, ch, left: (rate as f32 * secs) as usize * ch as usize, used: used.clone() }
    }

    /// Échantillons de sortie (48 kHz stéréo) produits pendant que le son est lu en entier.
    fn output_samples(out: &mut impl Iterator<Item = f32>, used: &Arc<AtomicUsize>, total: usize) -> usize {
        let mut n = 0;
        while used.load(Ordering::Relaxed) < total && n < 10_000_000 {
            out.next();
            n += 1;
        }
        n
    }

    #[test]
    fn chaque_morceau_garde_sa_vitesse() {
        let (mixer, mut out) = rodio::mixer::mixer(NonZero::new(2).unwrap(), NonZero::new(48_000).unwrap());
        // Une demi-seconde à 48 kHz stéréo en sortie = 48 000 échantillons, quel que soit le fichier.
        let want = 48_000.0;
        let mut player = Some(fresh_player(&mixer, 1.0));
        for (rate, ch) in [(44_100, 2), (48_000, 2), (96_000, 2), (44_100, 1), (22_050, 2)] {
            if let Some(old) = player.take() {
                old.stop();
            }
            let p = fresh_player(&mixer, 1.0);
            let used = Arc::new(AtomicUsize::new(0));
            let t = tone(rate, ch, 0.5, &used);
            let total = t.left;
            p.append(t);
            let got = output_samples(&mut out, &used, total) as f64;
            assert!((got - want).abs() / want < 0.05, "{rate} Hz, {ch} voie(s) : {got} échantillons au lieu d'environ {want} (vitesse fausse)");
            player = Some(p);
        }
    }
}
