//! Cœur de l'application. L'interface n'appelle que les commandes ci-dessous.
//!
//! Modules prévus par le cahier des charges (ajoutés phase par phase) :
//! library, tags, rename, online, artwork, duplicates, quality, audio,
//! history, rekordbox.

mod artwork;
mod audio;
mod convert;
mod db;
mod diagnostics;
mod dragout;
mod duplicates;
mod error;
mod history;
mod library;
mod playlists;
mod quality;
mod rekordbox;
mod online;
mod open_with;
mod rename;
mod settings;
mod tags;
mod tasks;
mod update;
mod util;
mod watch;
mod djtools;
mod exports;
mod search;
mod remaster;
mod prep;
#[cfg(test)]
mod testdata;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use serde::Serialize;
use tauri::{Manager, State};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

use error::{AppError, ErrorInfo};
use library::edit::{EditReport, Source};
use library::query::{Query, TrackRow};
use tags::write::Changes;
use library::{Library, RootInfo, VolumeStatus};
use tasks::{TaskInfo, Tasks};

pub const LOG_FILE_NAME: &str = "noise";

/// État partagé du cœur. Si la base n'a pas pu s'ouvrir, l'application démarre
/// quand même et l'interface affiche l'erreur au lieu de planter.
pub struct AppState {
    db: Mutex<Option<Connection>>,
    db_path: PathBuf,
    db_error: Option<ErrorInfo>,
    log_dir: PathBuf,
    library: Option<Arc<Library>>,
    tasks: Arc<Tasks>,
    player: audio::player::PlayerHandle,
    online: Option<Arc<online::Online>>,
    /// Lecture continue (lot C2).
    continuous: Option<Arc<audio::queue::Continuous>>,
    /// Studio (lot E).
    studio: Option<Arc<audio::studio_ctl::Studio>>,
}

impl AppState {
    fn with_db<T>(&self, f: impl FnOnce(&Connection) -> Result<T, AppError>) -> Result<T, AppError> {
        let guard = self.db.lock().map_err(|_| AppError::Poisoned)?;
        match guard.as_ref() {
            Some(conn) => f(conn),
            None => Err(AppError::DatabaseUnavailable),
        }
    }

    fn library(&self) -> Result<&Arc<Library>, AppError> {
        self.library.as_ref().ok_or(AppError::DatabaseUnavailable)
    }
}

#[derive(Serialize)]
struct StartupStatus {
    version: &'static str,
    platform: &'static str,
    database_ok: bool,
    database_error: Option<ErrorInfo>,
}

#[tauri::command]
fn startup_status(state: State<'_, AppState>) -> StartupStatus {
    StartupStatus {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        database_ok: state.db_error.is_none(),
        database_error: state.db_error.clone(),
    }
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<BTreeMap<String, String>, AppError> {
    state.with_db(settings::get_all)
}

#[tauri::command]
fn set_setting(state: State<'_, AppState>, key: String, value: String) -> Result<(), AppError> {
    state.with_db(|conn| settings::set(conn, &key, &value))?;
    log::info!("Réglage modifié : {key} = {value}");
    // Formes d'onde dès l'indexation : le calcul démarre aussitôt l'option activée.
    if key == "waveform_on_index" && value == "true" {
        if let Ok(lib) = state.library() {
            lib.resume_background();
            lib.spawn_waveforms();
        }
    }
    Ok(())
}

/// Permet à l'interface d'écrire dans le journal local.
#[tauri::command]
fn log_message(level: String, message: String) {
    let message: String = message.chars().take(4000).collect();
    match level.as_str() {
        "error" => log::error!(target: "interface", "{message}"),
        "warn" => log::warn!(target: "interface", "{message}"),
        _ => log::info!(target: "interface", "{message}"),
    }
}

#[tauri::command]
fn diagnostic_report(state: State<'_, AppState>) -> String {
    let db_version = state.with_db(db::current_version).ok();
    diagnostics::report(&diagnostics::Inputs {
        app_version: env!("CARGO_PKG_VERSION"),
        db_path: &state.db_path,
        db_version,
        db_latest: db::latest_version(),
        db_error: state.db_error.as_ref().map(|e| e.detail.clone()),
        log_file: &state.log_dir.join(format!("{LOG_FILE_NAME}.log")),
    })
}

/// « Signaler un bug » : ouvre la messagerie de l'utilisateur avec un message prérempli
/// vers l'adresse des bugs (rien n'est envoyé sans lui). Rend le lien utilisé.
#[tauri::command]
fn bug_report_open(app: tauri::AppHandle, subject: String, body: String) -> Result<String, AppError> {
    use tauri_plugin_opener::OpenerExt;
    let url = diagnostics::bug_mailto(&subject, &body);
    app.opener().open_url(url.clone(), None::<&str>).map_err(|e| AppError::Io(std::io::Error::other(e.to_string())))?;
    Ok(url)
}

#[tauri::command]
fn bug_report_email() -> &'static str {
    diagnostics::BUG_EMAIL
}

// ---------- Bibliothèque ----------

#[tauri::command]
async fn library_add_root(state: State<'_, AppState>, path: String, kind: Option<String>) -> Result<i64, AppError> {
    state.library()?.add_root(std::path::Path::new(&path), kind.as_deref().unwrap_or("library"))
}

/// Lecture d'un fichier texte choisi par l'utilisateur (import d'un profil). 1 Mo au plus.
#[tauri::command]
async fn text_file_read(path: String) -> Result<String, AppError> {
    let meta = std::fs::metadata(&path)?;
    if meta.len() > 1_000_000 {
        return Err(AppError::InvalidSetting("fichier trop gros".into()));
    }
    Ok(std::fs::read_to_string(&path)?)
}

/// Écriture d'un fichier texte à l'emplacement choisi par l'utilisateur (export d'un profil).
#[tauri::command]
async fn text_file_write(path: String, content: String) -> Result<(), AppError> {
    write_export(&path, &content)
}

/// Service cloud probable d'un dossier (pour préremplir le choix).
#[tauri::command]
fn cloud_detect(path: String) -> String {
    library::cloud::detect_provider(std::path::Path::new(&path)).to_string()
}

#[tauri::command]
async fn library_add_cloud_root(state: State<'_, AppState>, path: String, provider: String) -> Result<i64, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.add_cloud_root(std::path::Path::new(&path), &provider)).await
}

/// État de la bibliothèque partagée ; `now` : synchronise d'abord.
#[tauri::command]
async fn cloud_sync(state: State<'_, AppState>, now: bool) -> Result<library::cloud::SyncStatus, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        if now {
            return Ok(lib.sync_shared());
        }
        Ok(lib.sync_status.lock().map(|s| s.clone()).unwrap_or_default())
    })
    .await
}

#[tauri::command]
async fn library_remove_root(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    state.library()?.remove_root(id)
}

#[tauri::command]
async fn library_roots(state: State<'_, AppState>) -> Result<Vec<RootInfo>, AppError> {
    state.library()?.roots()
}

#[tauri::command]
async fn library_volumes(state: State<'_, AppState>) -> Result<Vec<VolumeStatus>, AppError> {
    state.library()?.volumes()
}

#[tauri::command]
async fn library_rescan(state: State<'_, AppState>) -> Result<(), AppError> {
    let lib = state.library()?;
    lib.refresh_mounts()?;
    lib.resume_background();
    lib.spawn_scan(None);
    Ok(())
}

#[tauri::command]
async fn library_query(state: State<'_, AppState>, query: Query) -> Result<Vec<i64>, AppError> {
    state.with_db(|c| library::query::ids(c, &query))
}

/// Recherche universelle (lot B1), sections locales : bibliothèque et liste de téléchargement.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct UniversalLocal {
    library: Vec<i64>,
    library_total: usize,
    wishlist: Vec<watch::WishItem>,
}

#[tauri::command]
async fn universal_local(state: State<'_, AppState>, text: String) -> Result<UniversalLocal, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let ids = library::query::ids(&conn, &Query { search: text.clone(), ..Default::default() })?;
        Ok(UniversalLocal { library_total: ids.len(), library: ids.into_iter().take(8).collect(), wishlist: library::universal::wishlist_hits(&conn, &text)? })
    })
    .await
}

/// Recherche universelle, section en ligne : « deezer » ou « itunes ».
#[tauri::command]
async fn universal_online(state: State<'_, AppState>, text: String, source: String) -> Result<library::universal::OnlineResults, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let found = match source.as_str() {
            "itunes" => library::universal::itunes(&online.http, &text),
            _ => library::universal::deezer(&online.http, &text),
        };
        match found {
            Ok(f) => Ok(library::universal::OnlineResults { hits: library::universal::hits(&conn, f)?, offline: false }),
            Err(online::http::NetError::Offline) => Ok(library::universal::OnlineResults { hits: vec![], offline: true }),
            Err(e) => {
                log::warn!("Recherche universelle ({source}) : {e}");
                Ok(library::universal::OnlineResults { hits: vec![], offline: false })
            }
        }
    })
    .await
}

// ---------- Lecture continue (lot C2) ----------

static QUIT_CONFIRMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl AppState {
    fn continuous(&self) -> Result<&Arc<audio::queue::Continuous>, AppError> {
        self.continuous.as_ref().ok_or(AppError::DatabaseUnavailable)
    }
}

#[tauri::command]
fn continuous_start(state: State<'_, AppState>, ids: Vec<i64>) -> Result<(), AppError> {
    if ids.is_empty() {
        return Ok(());
    }
    // La salle est réservée à la lecture continue : le lecteur s'arrête.
    state.player.stop();
    state.continuous()?.start(ids)
}

#[tauri::command]
fn continuous_add(state: State<'_, AppState>, ids: Vec<i64>, at: Option<usize>) -> Result<(), AppError> {
    state.continuous()?.add(ids, at)
}

#[tauri::command]
fn continuous_remove(state: State<'_, AppState>, index: usize) -> Result<(), AppError> {
    state.continuous()?.remove(index)
}

#[tauri::command]
fn continuous_move(state: State<'_, AppState>, from: usize, to: usize) -> Result<(), AppError> {
    state.continuous()?.move_item(from, to)
}

#[tauri::command]
fn continuous_skip(state: State<'_, AppState>) -> Result<(), AppError> {
    state.continuous()?.skip()
}

#[tauri::command]
fn continuous_stop(state: State<'_, AppState>) -> Result<(), AppError> {
    state.continuous()?.stop()
}

#[tauri::command]
fn continuous_fade(state: State<'_, AppState>, ms: u32) -> Result<(), AppError> {
    state.continuous()?.set_fade(ms.min(12_000))
}

#[tauri::command]
fn continuous_options(state: State<'_, AppState>, kind: String, match_bpm: bool) -> Result<(), AppError> {
    let kind = if ["fade", "filter", "echo", "cut"].contains(&kind.as_str()) { kind } else { "fade".into() };
    state.continuous()?.set_options(kind, match_bpm)
}

#[tauri::command]
fn continuous_status(state: State<'_, AppState>) -> Result<audio::queue::QueueStatus, AppError> {
    Ok(state.continuous()?.status())
}

/// Sorties audio de l'ordinateur (réglages de la lecture continue).
#[tauri::command]
async fn audio_outputs() -> Result<Vec<String>, AppError> {
    blocking(|| Ok(audio::route::output_names())).await
}

/// Sortie casque choisie (le lecteur, les extraits et le Studio y passent pendant la lecture continue).
#[tauri::command]
fn audio_set_headphone(name: Option<String>) {
    audio::route::set_headphone(name);
}

/// Quitter malgré la lecture continue (après confirmation).
#[tauri::command]
fn app_quit_confirmed(app: tauri::AppHandle) {
    QUIT_CONFIRMED.store(true, std::sync::atomic::Ordering::Relaxed);
    app.exit(0);
}

// ---------- Studio (lot E) ----------

impl AppState {
    fn studio(&self) -> Result<&Arc<audio::studio_ctl::Studio>, AppError> {
        self.studio.as_ref().ok_or(AppError::DatabaseUnavailable)
    }
}

fn deck_of(d: &str) -> char {
    if d == "b" {
        'b'
    } else {
        'a'
    }
}

#[tauri::command]
async fn studio_load(state: State<'_, AppState>, deck: String, id: i64) -> Result<(), AppError> {
    let s = state.studio()?.clone();
    blocking(move || s.load(deck_of(&deck), id)).await
}

#[tauri::command]
fn studio_deck(state: State<'_, AppState>, deck: String, action: String, value: Option<f64>) -> Result<(), AppError> {
    state.studio()?.deck_cmd(deck_of(&deck), &action, value)
}

#[tauri::command]
fn studio_set(state: State<'_, AppState>, ctl: String, value: f32) -> Result<(), AppError> {
    state.studio()?.set(&ctl, value)
}

#[tauri::command]
fn studio_prepare(state: State<'_, AppState>, bars: u32) -> Result<(), AppError> {
    state.studio()?.prepare(bars.clamp(1, 32))
}

#[tauri::command]
fn studio_replay(state: State<'_, AppState>, record: bool) -> Result<(), AppError> {
    state.studio()?.replay(record)
}

#[tauri::command]
fn studio_stop(state: State<'_, AppState>) -> Result<(), AppError> {
    state.studio()?.stop();
    Ok(())
}

#[tauri::command]
fn studio_state(state: State<'_, AppState>) -> Result<audio::studio_ctl::StudioState, AppError> {
    Ok(state.studio()?.state())
}

#[tauri::command]
fn studio_waveform(state: State<'_, AppState>, deck: String) -> Result<Vec<u8>, AppError> {
    Ok(state.studio()?.waveform(deck_of(&deck)))
}

#[tauri::command]
fn studio_grid(state: State<'_, AppState>, deck: String, start: f64, bpm: f64) -> Result<(), AppError> {
    if !(40.0..=250.0).contains(&bpm) {
        return Err(AppError::InvalidSetting("bpm".into()));
    }
    state.studio()?.set_grid(deck_of(&deck), start, bpm)
}

#[tauri::command]
fn studio_save(state: State<'_, AppState>, rating: u8, comment: String) -> Result<i64, AppError> {
    state.studio()?.save(rating, &comment)
}

#[tauri::command]
async fn studio_open(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let s = state.studio()?.clone();
    blocking(move || s.open(id)).await
}

/// Transitions enregistrées d'un morceau (comme morceau A ou B).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TransitionInfo {
    id: i64,
    a_id: i64,
    b_id: i64,
    a_title: String,
    b_title: String,
    rating: u8,
    comment: String,
    updated_at: i64,
}

#[tauri::command]
async fn studio_transitions(state: State<'_, AppState>, track_id: i64) -> Result<Vec<TransitionInfo>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let mut st = conn.prepare(
            "SELECT s.id, s.a_id, s.b_id, s.data, s.updated_at,
                    coalesce(a.main_artist || ' – ', '') || coalesce(a.title, a.file_name), coalesce(b.main_artist || ' – ', '') || coalesce(b.title, b.file_name)
             FROM studio_transitions s JOIN tracks a ON a.id = s.a_id JOIN tracks b ON b.id = s.b_id
             WHERE s.a_id = ?1 OR s.b_id = ?1 ORDER BY s.updated_at DESC",
        )?;
        let rows = st.query_map([track_id], |r| {
            let data: String = r.get(3)?;
            let s: audio::studio_ctl::Saved = serde_json::from_str(&data).unwrap_or_default();
            Ok(TransitionInfo { id: r.get(0)?, a_id: r.get(1)?, b_id: r.get(2)?, updated_at: r.get(4)?, a_title: r.get(5)?, b_title: r.get(6)?, rating: s.rating, comment: s.comment })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    })
    .await
}

/// Rendu audio d'une transition enregistrée en AIFF (par défaut) ou WAV, 24 bits, dans le dossier choisi.
#[tauri::command]
async fn studio_export(state: State<'_, AppState>, id: i64, path: String) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let (a, b, data): (i64, i64, String) = conn.query_row("SELECT a_id, b_id, data FROM studio_transitions WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let s: audio::studio_ctl::Saved = serde_json::from_str(&data).unwrap_or_default();
        let studio = audio::studio_ctl::Studio::new(lib.clone());
        studio.load('a', a)?;
        studio.load('b', b)?;
        let (ta, tb) = {
            let mut d = studio.desk.lock().map_err(|_| AppError::Poisoned)?;
            (d.deck('a').track.clone(), d.deck('b').track.clone())
        };
        let (Some(ta), Some(tb)) = (ta, tb) else { return Err(AppError::InvalidSetting("two_tracks".into())) };
        let out = audio::studio_ctl::render_transition(ta, tb, &s).map_err(AppError::InvalidSetting)?;
        let dest = std::path::PathBuf::from(&path);
        // Jamais par-dessus un fichier existant (les fichiers d'origine ne sont pas touchés).
        if dest.exists() {
            return Err(AppError::InvalidSetting("exists".into()));
        }
        let aiff = dest.extension().map(|e| e.eq_ignore_ascii_case("aiff") || e.eq_ignore_ascii_case("aif")).unwrap_or(false);
        // AIFF (format de référence) : rendu WAV temporaire, recopié sans perte puis vérifié.
        let wav = if aiff { dest.with_extension("djlm-rendu.wav") } else { dest.clone() };
        let mut w = remaster::engine::Wav24::create(&wav, audio::studio::RATE, 2)?;
        w.write(&out)?;
        w.finish()?;
        if aiff {
            let r = convert::transcode_exact(&wav, &dest, "aiff");
            let _ = std::fs::remove_file(&wav);
            r.map_err(AppError::InvalidSetting)?;
        }
        Ok(())
    })
    .await
}

// ---------- Import de playlists externes (lot D1) ----------

/// Suivre une playlist importée (nouveaux morceaux ajoutés à la playlist locale) ou ne plus
/// la suivre (`playlist_id` absent).
#[tauri::command]
async fn import_follow(state: State<'_, AppState>, source: String, name: String, playlist_id: Option<i64>, known: Vec<i64>) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || library::plimport::set_followed(&db::open_worker(lib.db_path())?, &source, &name, playlist_id, &known)).await
}

#[tauri::command]
async fn import_followed(state: State<'_, AppState>) -> Result<Vec<library::plimport::Followed>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || Ok(library::plimport::followed(&db::open_worker(lib.db_path())?))).await
}

/// Lien de playlist (Deezer, YouTube, Spotify, Apple Music), liste collée, fichier
/// CSV / TXT / M3U, ou playlist d'un compte de streaming lié (`service` + `playlist_id`).
#[tauri::command]
async fn playlist_import(
    state: State<'_, AppState>,
    url: Option<String>,
    text: Option<String>,
    path: Option<String>,
    service: Option<String>,
    playlist_id: Option<String>,
) -> Result<library::plimport::ImportResult, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        if let (Some(s), Some(id)) = (service.as_deref(), playlist_id.as_deref()) {
            return library::plimport::from_account(&conn, &online.http, s, id);
        }
        if let Some(u) = url.filter(|u| !u.trim().is_empty()) {
            return library::plimport::from_link(&conn, &online.http, &u);
        }
        if let Some(p) = path {
            let pb = std::path::PathBuf::from(&p);
            let meta = std::fs::metadata(&pb)?;
            if meta.len() > 5_000_000 {
                return Err(AppError::InvalidSetting("fichier trop gros".into()));
            }
            let bytes = std::fs::read(&pb)?;
            let txt = String::from_utf8_lossy(&bytes).trim_start_matches('\u{feff}').to_string();
            let ext = pb.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
            let name = pb.file_stem().and_then(|s| s.to_str()).unwrap_or("Import").to_string();
            let (service, lines) = match ext.as_str() {
                "csv" => ("csv", library::plimport::parse_csv(&txt)),
                "m3u" | "m3u8" => ("m3u", library::plimport::parse_m3u(&txt)),
                _ => ("text", library::plimport::parse_text(&txt)),
            };
            return library::plimport::finish(&conn, service, &format!("file:{p}"), name, lines);
        }
        let t = text.unwrap_or_default();
        library::plimport::finish(&conn, "text", "", "Liste collée".into(), library::plimport::parse_text(&t))
    })
    .await
}

/// Clé API Google (YouTube Data) dans le trousseau du système ; vide : retirée.
#[tauri::command]
fn youtube_key_set(key: String) -> Result<(), AppError> {
    online::key_set("youtube_api_key", key.trim())
}

#[tauri::command]
fn youtube_key_status() -> bool {
    online::key_get("youtube_api_key").is_some()
}

/// Recherche en langage courant (lot B2) : filtres reconnus dans une phrase.
#[tauri::command]
async fn natural_parse(state: State<'_, AppState>, text: String) -> Result<library::natural::Parsed, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        library::natural::parse(&conn, &text, lib.db_path().parent())
    })
    .await
}

/// Appariement d'un morceau extérieur (lot B1).
#[tauri::command]
async fn match_external(state: State<'_, AppState>, ext: library::matching::Ext) -> Result<library::matching::Match, AppError> {
    let lib = state.library()?.clone();
    blocking(move || library::matching::match_ext(&db::open_worker(lib.db_path())?, &ext)).await
}

/// Compteurs des filtres rapides (lot A4).
#[tauri::command]
async fn library_facets(state: State<'_, AppState>, query: Query) -> Result<library::query::Facets, AppError> {
    let lib = state.library()?.clone();
    blocking(move || library::query::facets(&db::open_worker(lib.db_path())?, &query)).await
}

/// Langues des morceaux choisis (lot A4).
#[tauri::command]
async fn tracks_set_languages(state: State<'_, AppState>, ids: Vec<i64>, languages: Vec<String>, mode: String) -> Result<usize, AppError> {
    let n = state.with_db(|c| library::query::set_languages(c, &ids, &languages, &mode))?;
    state.library()?.notify_changed(true);
    Ok(n)
}

/// « Vouliez-vous dire… » : correction proposée quand rien ne répond exactement (lot A2).
#[tauri::command]
async fn library_suggest(state: State<'_, AppState>, text: String) -> Result<Option<String>, AppError> {
    state.with_db(|c| Ok(search::index(c)?.search(&text).suggestion))
}

/// Nom latin saisi à la main (verrouillé), ou vide : retour au calcul automatique.
#[tauri::command]
async fn track_set_latin(state: State<'_, AppState>, id: i64, value: Option<String>) -> Result<(), AppError> {
    state.with_db(|c| search::set_latin(c, id, value.as_deref()))?;
    state.library()?.notify_changed(true);
    Ok(())
}

/// « Générer les noms latins » pour les morceaux choisis.
#[tauri::command]
async fn latin_generate(state: State<'_, AppState>, ids: Vec<i64>) -> Result<online::LatinReport, AppError> {
    let o = state.online()?.clone();
    blocking(move || o.generate_latin(&ids)).await
}

#[tauri::command]
async fn library_rows(state: State<'_, AppState>, ids: Vec<i64>) -> Result<Vec<TrackRow>, AppError> {
    let mounts = state.library()?.mounts();
    let ids: Vec<i64> = ids.into_iter().take(1000).collect();
    state.with_db(|c| library::query::rows(c, &ids, &mounts))
}

#[tauri::command]
async fn library_genres(state: State<'_, AppState>) -> Result<Vec<String>, AppError> {
    state.with_db(library::query::genres)
}

// ---------- Édition, historique, pochettes ----------

/// Lance un travail long hors du fil principal (l'interface ne se fige jamais).
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T, AppError> + Send + 'static) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| AppError::Io(std::io::Error::other(e.to_string())))?
}

#[tauri::command]
async fn tracks_edit(state: State<'_, AppState>, ids: Vec<i64>, changes: Changes) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let task = (ids.len() > 3).then(|| lib.tasks.start("tasks.edit", None));
        let r = lib.edit(&ids, changes, Source::Manual, "history.editTags", task.as_ref());
        if let Some(t) = task {
            t.finish();
        }
        r
    })
    .await
}

/// Changements différents pour chaque morceau, en un seul lot (échanger artiste et titre…).
#[tauri::command]
async fn tracks_edit_each(state: State<'_, AppState>, items: Vec<(i64, Changes)>, label: String) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    let label = if label.starts_with("history.") { label } else { "history.editTags".to_string() };
    blocking(move || lib.edit_each(items, Source::Manual, &label, None)).await
}

/// Artistes ayant perdu un « s » (défaut des versions 0.9.37 à 0.9.45) : propositions, sans rien écrire.
#[tauri::command]
async fn artists_repair_list(state: State<'_, AppState>) -> Result<Vec<library::artist_repair::ArtistFix>, AppError> {
    state.with_db(library::artist_repair::candidates)
}

#[tauri::command]
async fn tracks_set_lock(state: State<'_, AppState>, ids: Vec<i64>, field: String, locked: bool) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.set_lock(&ids, &field, locked)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct HistoryResult {
    report: EditReport,
    label: Option<String>,
}

#[tauri::command]
async fn history_list(state: State<'_, AppState>) -> Result<Vec<history::BatchInfo>, AppError> {
    state.with_db(|c| history::list(c, 200))
}

/// Annule le lot `batch` (ou le dernier) ; `redo` : rétablit le prochain lot annulé.
#[tauri::command]
async fn history_apply(state: State<'_, AppState>, batch: Option<i64>, redo: bool) -> Result<HistoryResult, AppError> {
    let lib = state.library()?.clone();
    let target = match batch {
        Some(b) => Some(b),
        None => state.with_db(|c| if redo { history::next_redoable(c) } else { history::last_undoable(c) })?,
    };
    let Some(b) = target else {
        return Ok(HistoryResult { report: EditReport::default(), label: None });
    };
    let label = state.with_db(|c| history::batch_label(c, b))?.map(|(l, _)| l);
    let report = blocking(move || lib.apply_history(b, !redo)).await?;
    Ok(HistoryResult { report, label })
}

/// Pochette d'un morceau, réduite pour l'affichage (adresse « data: »).
#[tauri::command]
async fn track_cover(state: State<'_, AppState>, id: i64, size: Option<u32>) -> Result<Option<String>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let size = size.unwrap_or(600);
        let conn = db::open_worker(lib.db_path())?;
        // Vignettes du tableau (0.9.42) : gardées sur le disque de l'ordinateur, pour ne pas
        // relire le fichier audio à chaque défilement. Un fichier par morceau et par taille ; son
        // en-tête (taille et date du fichier audio) dit si la pochette a changé depuis.
        let small = size <= 200;
        let (fsize, mtime, status): (i64, i64, String) =
            conn.query_row("SELECT size, mtime, status FROM tracks WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
        let mut header = Vec::with_capacity(16);
        header.extend_from_slice(&fsize.to_le_bytes());
        header.extend_from_slice(&mtime.to_le_bytes());
        let cached = lib.db_path().parent().map(|p| p.join("thumbs").join(format!("{id}-{size}.bin"))).unwrap_or_default();
        if small {
            if let Ok(bytes) = std::fs::read(&cached) {
                if bytes.len() >= 16 && bytes[..16] == header[..] {
                    let jpg = &bytes[16..];
                    return Ok((!jpg.is_empty()).then(|| format!("data:image/jpeg;base64,{}", util::b64_encode(jpg))));
                }
            }
            // Fichier cloud pas encore téléchargé : on ne le fait pas télécharger pour une vignette.
            if status == "cloud" {
                return Ok(None);
            }
        }
        let Some(path) = lib.track_path(&conn, id)? else { return Ok(None) };
        let cover = tags::write::current_cover(&path).ok().flatten();
        let thumb = cover.map(|c| artwork::thumbnail(&c.data, size).unwrap_or(c.data));
        if small {
            // Aucune pochette : en-tête seul (pas de nouvelle lecture du fichier au prochain défilement).
            if let Some(dir) = cached.parent() {
                if std::fs::create_dir_all(dir).is_ok() {
                    let mut data = header;
                    data.extend_from_slice(thumb.as_deref().unwrap_or(&[]));
                    let tmp = cached.with_extension("part");
                    if std::fs::write(&tmp, &data).is_ok() {
                        let _ = std::fs::rename(&tmp, &cached);
                    }
                }
            }
        }
        Ok(thumb.map(|t| format!("data:image/jpeg;base64,{}", util::b64_encode(&t))))
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PreparedCover {
    cover: tags::write::CoverData,
    width: u32,
    height: u32,
    not_square: bool,
    preview: String,
}

/// Prépare une pochette (fichier choisi, glissé ou image collée) : carré, redimensionné, JPEG.
#[tauri::command]
async fn cover_prepare(
    state: State<'_, AppState>,
    path: Option<String>,
    data: Option<String>,
    edit: Option<artwork::Edit>,
) -> Result<PreparedCover, AppError> {
    let size: u32 = state.with_db(settings::get_all)?.get("cover_size").and_then(|s| s.parse().ok()).unwrap_or(1000);
    blocking(move || {
        let bytes = match (path, data) {
            (Some(p), _) => std::fs::read(p)?,
            (None, Some(d)) => util::b64_decode(&d).map_err(AppError::InvalidSetting)?,
            _ => return Err(AppError::InvalidSetting("aucune image".into())),
        };
        let p = artwork::prepare_with(&bytes, size, edit).map_err(|e| AppError::Artwork(e.to_string()))?;
        let preview = format!("data:image/jpeg;base64,{}", util::b64_encode(&p.cover.data));
        Ok(PreparedCover { cover: p.cover, width: p.width, height: p.height, not_square: p.not_square, preview })
    })
    .await
}

// ---------- Dossiers, sauvegardes ----------

#[tauri::command]
async fn folders_list(state: State<'_, AppState>, volume_id: i64, rel: String) -> Result<Vec<library::folders::DirInfo>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.list_dirs(volume_id, &rel)).await
}

#[tauri::command]
async fn folder_create(state: State<'_, AppState>, volume_id: i64, parent: String, name: String) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.create_dir(volume_id, &parent, &name)).await
}

#[tauri::command]
async fn folder_move(state: State<'_, AppState>, volume_id: i64, from: String, to: String) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.move_dir(volume_id, &from, &to)).await
}

#[tauri::command]
async fn tracks_move_preview(state: State<'_, AppState>, ids: Vec<i64>, volume_id: i64, target: String) -> Result<Vec<rename::PlanItem>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.move_tracks_preview(&ids, volume_id, &target)).await
}

#[tauri::command]
async fn tracks_move(state: State<'_, AppState>, ids: Vec<i64>, volume_id: i64, target: String) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.move_tracks(&ids, volume_id, &target)).await
}

/// Affiche le fichier (ou le dossier) dans l'Explorateur ou le Finder.
#[tauri::command]
async fn reveal(app: tauri::AppHandle, state: State<'_, AppState>, id: Option<i64>, volume_id: Option<i64>, rel: Option<String>) -> Result<(), AppError> {
    use tauri_plugin_opener::OpenerExt;
    let lib = state.library()?.clone();
    let path = match (id, volume_id, rel) {
        (Some(id), _, _) => {
            let conn = db::open_worker(lib.db_path())?;
            lib.track_path(&conn, id)?.ok_or(AppError::Offline)?
        }
        (None, Some(v), Some(r)) => {
            let m = lib.mounts().get(&v).cloned().ok_or(AppError::Offline)?;
            library::volumes::join_rel(&m, &r)
        }
        _ => return Err(AppError::InvalidSetting("rien à afficher".into())),
    };
    app.opener().reveal_item_in_dir(&path).map_err(|e| AppError::Io(std::io::Error::other(e.to_string())))
}

/// Pendant un glissement : le pointeur est-il sorti vers une autre application ?
#[tauri::command]
async fn drag_over_other() -> Option<bool> {
    dragout::over_other_app()
}

/// Glisse les fichiers des morceaux hors de l'application : le système les copie (D-953).
#[tauri::command]
async fn drag_out(window: tauri::WebviewWindow, state: State<'_, AppState>, ids: Vec<i64>) -> Result<dragout::DragOut, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let paths = ids.iter().map(|id| lib.track_path(&conn, *id)).collect::<Result<Vec<_>, _>>()?;
        let (files, missing) = dragout::available(paths);
        if files.is_empty() {
            return Err(AppError::Offline);
        }
        let count = files.len();
        dragout::run(&window, files)?;
        Ok(dragout::DragOut { count, missing })
    })
    .await
}

#[tauri::command]
async fn database_export(state: State<'_, AppState>, path: String) -> Result<(), AppError> {
    state.with_db(|c| db::export(c, std::path::Path::new(&path)))
}

/// Vérifie la base choisie ; elle remplacera l'actuelle au prochain démarrage.
#[tauri::command]
async fn database_import(state: State<'_, AppState>, path: String) -> Result<(), AppError> {
    let data_dir = state.db_path.parent().map(|p| p.to_path_buf()).ok_or(AppError::DatabaseUnavailable)?;
    db::stage_import(&data_dir, std::path::Path::new(&path))
}

// ---------- Recherche en ligne ----------

impl AppState {
    fn online(&self) -> Result<&Arc<online::Online>, AppError> {
        self.online.as_ref().ok_or(AppError::DatabaseUnavailable)
    }
}

#[tauri::command]
async fn online_search(state: State<'_, AppState>, ids: Vec<i64>, force: bool) -> Result<online::Queued, AppError> {
    state.online()?.enqueue(&ids, force)
}

#[tauri::command]
async fn online_status(state: State<'_, AppState>) -> Result<online::OnlineStatus, AppError> {
    let o = state.online()?.clone();
    blocking(move || o.status()).await
}

#[tauri::command]
async fn online_results(state: State<'_, AppState>, status: String) -> Result<Vec<online::ResultRow>, AppError> {
    let o = state.online()?.clone();
    blocking(move || o.results(&status, 500)).await
}

#[tauri::command]
async fn online_accept(
    state: State<'_, AppState>,
    track_id: i64,
    candidate: online::model::Candidate,
    fields: Vec<String>,
    cover_url: Option<String>,
    cover: Option<tags::write::CoverData>,
) -> Result<EditReport, AppError> {
    let o = state.online()?.clone();
    blocking(move || o.accept(track_id, &candidate, &fields, cover_url.as_deref(), cover, None)).await
}

#[tauri::command]
async fn online_accept_many(state: State<'_, AppState>, items: Vec<online::AcceptItem>) -> Result<EditReport, AppError> {
    let o = state.online()?.clone();
    blocking(move || o.accept_many(&items)).await
}

#[tauri::command]
async fn online_unreject(state: State<'_, AppState>, track_id: i64) -> Result<(), AppError> {
    let o = state.online()?.clone();
    blocking(move || o.unreject(track_id)).await
}

#[tauri::command]
async fn online_reject(state: State<'_, AppState>, track_id: i64) -> Result<(), AppError> {
    let o = state.online()?.clone();
    blocking(move || o.reject(track_id)).await
}

#[tauri::command]
async fn online_manual_search(state: State<'_, AppState>, track_id: i64, artist: String, title: String) -> Result<Vec<online::model::Candidate>, AppError> {
    let o = state.online()?.clone();
    blocking(move || o.manual_search(track_id, &artist, &title)).await
}

/// Image d'un fichier local (pour l'éditeur de recadrage), 30 Mo au plus.
#[tauri::command]
async fn image_data(path: String) -> Result<String, AppError> {
    blocking(move || {
        let meta = std::fs::metadata(&path)?;
        if meta.len() > 30 * 1024 * 1024 {
            return Err(AppError::Artwork("image trop lourde".into()));
        }
        let bytes = std::fs::read(&path)?;
        Ok(format!("data:image/*;base64,{}", util::b64_encode(&bytes)))
    })
    .await
}

/// Image d'une adresse web (copiée depuis un navigateur), en base64, pour en faire la pochette.
#[tauri::command]
async fn cover_from_url(state: State<'_, AppState>, url: String) -> Result<String, AppError> {
    let o = state.online()?.clone();
    blocking(move || {
        let bytes = o.fetch_web_image(&url).map_err(AppError::Network)?;
        Ok(util::b64_encode(&bytes))
    })
    .await
}

/// Image d'une pochette en ligne en taille réelle (pour l'éditeur de recadrage).
#[tauri::command]
async fn online_cover_fetch(state: State<'_, AppState>, url: String, source: String) -> Result<String, AppError> {
    let o = state.online()?.clone();
    blocking(move || {
        let bytes = o.fetch_cover_bytes(&url, &source).map_err(|e| AppError::Network(e.to_string()))?;
        Ok(format!("data:image/jpeg;base64,{}", util::b64_encode(&bytes)))
    })
    .await
}

#[tauri::command]
async fn online_cover_previews(state: State<'_, AppState>, candidates: Vec<online::model::Candidate>) -> Result<Vec<online::CoverPreview>, AppError> {
    let o = state.online()?.clone();
    blocking(move || Ok(o.cover_previews(&candidates))).await
}

/// « Libérer de l'espace » (0.9.40) : remet les morceaux des dossiers cloud « en ligne
/// seulement ». Les morceaux hors dossier cloud et celui en cours de lecture sont laissés.
/// Renvoie le nombre de morceaux libérés.
#[tauri::command]
async fn cloud_free(state: State<'_, AppState>, ids: Vec<i64>) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    let playing = state.player.snapshot().track_id;
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let mut n = 0;
        for id in ids {
            if Some(id) == playing {
                continue;
            }
            let in_cloud: bool = conn
                .query_row("SELECT r.cloud IS NOT NULL FROM tracks t JOIN roots r ON r.id = t.root_id WHERE t.id = ?1 AND t.status = 'ok'", [id], |r| r.get(0))
                .unwrap_or(false);
            if !in_cloud {
                continue;
            }
            let Some(path) = lib.track_path(&conn, id)? else { continue };
            match library::cloud::free_up(&path) {
                Ok(()) => n += 1,
                Err(e) => log::warn!("Libérer l'espace de {} : {e}", path.display()),
            }
        }
        Ok(n)
    })
    .await
}

/// Jeton personnel Discogs (0.9.40) : rangé dans le trousseau du système, vide pour l'effacer.
#[tauri::command]
async fn discogs_key_set(value: String) -> Result<(), AppError> {
    blocking(move || online::key_set(watch::sources::DISCOGS_KEY, &value)).await
}

#[tauri::command]
async fn discogs_key_status() -> Result<bool, AppError> {
    blocking(|| Ok(online::key_get(watch::sources::DISCOGS_KEY).is_some())).await
}

/// Clés AcoustID : rangées dans le trousseau du système, jamais dans la base ni dans le code.
#[tauri::command]
async fn online_set_key(name: String, value: String) -> Result<(), AppError> {
    if name != "acoustid_client" && name != "acoustid_user" {
        return Err(AppError::InvalidSetting(name));
    }
    blocking(move || online::key_set(&name, &value)).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeyStatus {
    client: bool,
    user: bool,
}

#[tauri::command]
async fn online_key_status() -> Result<KeyStatus, AppError> {
    blocking(|| Ok(KeyStatus { client: online::key_get("acoustid_client").is_some(), user: online::key_get("acoustid_user").is_some() })).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConnectionTest {
    musicbrainz: String,
    acoustid: String,
}

/// « Tester la connexion » : une requête MusicBrainz et, s'il y a une clé, une requête AcoustID.
#[tauri::command]
async fn online_test(state: State<'_, AppState>) -> Result<ConnectionTest, AppError> {
    let o = state.online()?.clone();
    let contact = state.with_db(|c| Ok(online::load_settings(c).contact))?;
    blocking(move || {
        o.http.set_contact(&contact);
        let mb = match online::musicbrainz::search(&o.http, "Daft Punk", "One More Time", 1) {
            Ok(_) => "ok".to_string(),
            Err(e) => e.to_string(),
        };
        let ac = match online::key_get("acoustid_client") {
            None => "no_key".to_string(),
            Some(k) => {
                // Vraie empreinte d'un son synthétique : une clé valide donne « ok » (sans résultat).
                let fp = online::fingerprint::synthetic();
                match online::acoustid::lookup(&o.http, &k, online::key_get("acoustid_user").as_deref(), &fp.encoded, fp.duration_s) {
                    Ok(_) => "ok".to_string(),
                    Err(online::http::NetError::Bad(_, m)) if m.starts_with("acoustid:") => m.trim_start_matches("acoustid:").to_string(),
                    Err(e) => e.to_string(),
                }
            }
        };
        Ok(ConnectionTest { musicbrainz: mb, acoustid: ac })
    })
    .await
}

/// Journal des appels : nombre maximal d'appels réels par fenêtre, par source.
#[tauri::command]
async fn online_call_stats(state: State<'_, AppState>) -> Result<Vec<(String, i64, i64)>, AppError> {
    state.with_db(|c| {
        let mut out = Vec::new();
        for (src, window) in [("musicbrainz", 1000), ("coverartarchive", 1000), ("acoustid", 1000), ("deezer", 5000), ("itunes", 60_000)] {
            let total: i64 = c.query_row("SELECT count(*) FROM online_calls WHERE source = ?1 AND cached = 0", [src], |r| r.get(0))?;
            out.push((src.to_string(), total, online::http::max_calls_in_window(c, src, window)?));
        }
        Ok(out)
    })
}

#[tauri::command]
async fn inbox_list(state: State<'_, AppState>) -> Result<Vec<(i64, String, Option<String>)>, AppError> {
    state.with_db(|c| {
        // Avec le verdict du contrôle qualité automatique (vide tant qu'il n'est pas fait).
        let mut st = c.prepare(
            "SELECT i.track_id, i.state, (SELECT q.verdict FROM quality q WHERE q.track_id = i.track_id)
             FROM inbox_items i ORDER BY i.added_at DESC",
        )?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    })
}

/// « Ranger… » : déplace les morceaux traités de l'Inbox vers un dossier de la bibliothèque.
#[tauri::command]
async fn inbox_file(state: State<'_, AppState>, ids: Vec<i64>, volume_id: i64, target: String) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let r = lib.move_tracks(&ids, volume_id, &target)?;
        let conn = db::open_worker(lib.db_path())?;
        // Un fichier qui n'a pas pu être déplacé reste dans l'Inbox.
        for id in ids.iter().filter(|i| !r.failures.iter().any(|f| f.track_id == **i)) {
            conn.execute("DELETE FROM inbox_items WHERE track_id = ?1 AND state = 'done'", [id])?;
        }
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('inbox_last_target', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [format!("{volume_id}|{target}")],
        )?;
        Ok(r)
    })
    .await
}

// ---------- Lecteur et forme d'onde ----------

/// Fichiers audio ouverts depuis l'ordinateur (double-clic, « Ouvrir avec »), en attente.
#[tauri::command]
fn opened_files_take() -> Vec<String> {
    open_with::take()
}

/// Ce qu'a donné l'ouverture d'un fichier : le morceau de la bibliothèque, sinon une lecture directe.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenedFile {
    id: Option<i64>,
    title: String,
}

/// Lit un fichier ouvert depuis l'ordinateur. Dans la bibliothèque : l'interface le lance
/// comme d'habitude. Sinon : lecture directe (le fichier n'est ni modifié ni ajouté).
#[tauri::command]
async fn open_file_play(state: State<'_, AppState>, path: String) -> Result<OpenedFile, AppError> {
    let lib = state.library().ok().cloned();
    let player = state.player.clone();
    blocking(move || {
        let p = PathBuf::from(&path);
        if !p.is_file() || !tags::is_audio_path(&p) {
            return Err(AppError::InvalidSetting("not_audio".into()));
        }
        if let Some(lib) = &lib {
            let conn = db::open_worker(lib.db_path())?;
            if let Some(id) = open_with::library_id(lib, &conn, &p) {
                return Ok(OpenedFile { id: Some(id), title: String::new() });
            }
        }
        let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let info = tags::read::read_file(&p, &[]).ok();
        let (title, version, artists, ms) = match &info {
            Some(i) => (i.tags.title.clone().unwrap_or_else(|| stem.clone()), i.tags.version.clone(), i.tags.artists.clone(), i.duration_ms),
            None => (stem.clone(), None, vec![], 0),
        };
        let ext = audio::player::External { key: path.clone(), title: title.clone(), version, artists, cover_url: None, service: "file".into() };
        player.load_external_file(p, ms, ext);
        Ok(OpenedFile { id: None, title })
    })
    .await
}

/// Ouvre les réglages « Applications par défaut » de Windows.
#[tauri::command]
fn open_default_apps() -> bool {
    open_with::open_default_apps()
}

#[tauri::command]
async fn similar_play(state: State<'_, AppState>, id: i64) -> Result<Vec<i64>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let online: Vec<i64> = lib.mounts().keys().copied().collect();
        prep::similar::play_list(&db::open_worker(lib.db_path())?, id, &online, 40)
    })
    .await
}

#[tauri::command]
async fn player_load(state: State<'_, AppState>, id: i64, autoplay: bool) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    let player = state.player.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let Some(path) = lib.track_path(&conn, id)? else { return Err(AppError::InvalidSetting("disque déconnecté".into())) };
        let duration: i64 = conn.query_row("SELECT coalesce(duration_ms, 0) FROM tracks WHERE id = ?1", [id], |r| r.get(0))?;
        player.load(id, path, duration.max(0) as u64, autoplay);
        Ok(())
    })
    .await
}

#[tauri::command]
fn player_command(state: State<'_, AppState>, action: String, value: Option<f64>) {
    let p = &state.player;
    match action.as_str() {
        "play" => {
            // Morceau terminé : relu à son emplacement actuel (il a pu être renommé entre-temps).
            let snap = p.snapshot();
            let path = snap.track_id.filter(|_| snap.ended).and_then(|id| {
                let lib = state.library().ok()?;
                lib.track_path(&db::open_worker(lib.db_path()).ok()?, id).ok().flatten()
            });
            p.replay(path)
        }
        "pause" => p.pause(),
        "stop" => p.stop(),
        "seek" => p.seek(value.unwrap_or(0.0).max(0.0) as u64),
        "volume" => p.set_volume(value.unwrap_or(0.8) as f32),
        _ => {}
    }
}

#[tauri::command]
fn player_state(state: State<'_, AppState>) -> audio::player::PlayerState {
    state.player.snapshot()
}

/// Forme d'onde (1 000 valeurs de 0 à 255), calculée à la première demande puis gardée en cache.
#[tauri::command]
async fn waveform(state: State<'_, AppState>, id: i64) -> Result<Option<Vec<u8>>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        if let Some(w) = audio::waveform::cached(&conn, id)? {
            return Ok(Some(w));
        }
        let Some(path) = lib.track_path(&conn, id)? else { return Ok(None) };
        match audio::waveform::compute(&path) {
            Ok(w) => {
                audio::waveform::store(&conn, id, &w)?;
                Ok(Some(w))
            }
            Err(e) => {
                log::warn!("Forme d'onde impossible pour {} : {e}", path.display());
                Ok(None)
            }
        }
    })
    .await
}

// ---------- Renommage, nettoyage, tags depuis le nom ----------

#[tauri::command]
async fn rename_preview(
    state: State<'_, AppState>,
    ids: Vec<i64>,
    template: String,
    on_conflict: rename::OnConflict,
) -> Result<Vec<rename::PlanItem>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        rename::plan(&lib, &conn, &ids, &template, on_conflict)
    })
    .await
}

#[tauri::command]
async fn rename_apply(
    state: State<'_, AppState>,
    ids: Vec<i64>,
    template: String,
    on_conflict: rename::OnConflict,
) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.rename(&ids, &template, on_conflict)).await
}

#[tauri::command]
async fn rename_validate(template: String) -> Result<Option<String>, AppError> {
    Ok(rename::template::validate(&template).err().map(|e| e.to_string()))
}

#[tauri::command]
async fn clean_preview(state: State<'_, AppState>, ids: Vec<i64>, rules: rename::clean::CleanRules) -> Result<Vec<rename::ops::TagPreview>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.clean_preview(&ids, &rules)).await
}

#[tauri::command]
async fn clean_apply(state: State<'_, AppState>, ids: Vec<i64>, rules: rename::clean::CleanRules) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let p = lib.clean_preview(&ids, &rules)?;
        lib.apply_previews(p, "history.clean")
    })
    .await
}

#[tauri::command]
async fn parse_preview(state: State<'_, AppState>, ids: Vec<i64>, pattern: String, overwrite: bool) -> Result<Vec<rename::ops::TagPreview>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.parse_preview(&ids, &pattern, overwrite)).await
}

#[tauri::command]
async fn parse_apply(state: State<'_, AppState>, ids: Vec<i64>, pattern: String, overwrite: bool) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let p = lib.parse_preview(&ids, &pattern, overwrite)?;
        lib.apply_previews(p, "history.parseFilename")
    })
    .await
}

// ---------- Doublons, quarantaine, contrôle qualité (phase 3) ----------

static DUPLICATES_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static QUALITY_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Lance la recherche des doublons en tâche de fond (empreintes calculées si besoin).
#[tauri::command]
async fn duplicates_find(state: State<'_, AppState>, deep: Option<bool>) -> Result<bool, AppError> {
    let lib = state.library()?.clone();
    let Some(running) = crate::util::take(&DUPLICATES_RUNNING) else { return Ok(false) };
    std::thread::spawn(move || {
        let deep = deep.unwrap_or(false);
        let task = lib.tasks.start(if deep { "tasks.duplicatesDeep" } else { "tasks.duplicates" }, None);
        match duplicates::find(&lib, Some(&task), deep) {
            Ok(_) => task.finish(),
            Err(AppError::Cancelled) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        drop(running);
        lib.notify_changed(true);
    });
    Ok(true)
}

/// WAV : réécrit RIFF INFO pour qu'il dise la même chose que l'ID3 (Rekordbox lit RIFF INFO).
#[tauri::command]
async fn tracks_sync_wav(state: State<'_, AppState>, ids: Vec<i64>) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let task = (ids.len() > 3).then(|| lib.tasks.start("tasks.edit", None));
        let changes = Changes { sync_wav: true, ..Default::default() };
        let r = lib.edit(&ids, changes, Source::Automatic, "history.syncWav", task.as_ref());
        if let Some(t) = task {
            t.finish();
        }
        r
    })
    .await
}

/// Titre de chaque morceau tel qu'il doit être écrit avec les réglages actuels.
fn title_format_items(conn: &rusqlite::Connection) -> Result<Vec<(i64, String)>, AppError> {
    let ws = library::edit::write_settings(conn);
    let mut stmt = conn.prepare(
        "SELECT id, title, version, main_artist FROM tracks
         WHERE title IS NOT NULL AND title != '' AND status NOT IN ('missing', 'unreadable', 'quarantined')
         ORDER BY id",
    )?;
    let rows = stmt.query_map([], |r| {
        let (id, title, version, artist): (i64, String, Option<String>, Option<String>) = (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?);
        Ok((id, tags::text::full_title(&title, version.as_deref(), artist.as_deref(), ws.version_in_title, ws.artist_in_title)))
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

/// Aperçu : nombre de morceaux concernés et quelques exemples du titre écrit.
#[tauri::command]
async fn title_format_preview(state: State<'_, AppState>) -> Result<(usize, Vec<String>), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let items = title_format_items(&db::open_worker(lib.db_path())?)?;
        Ok((items.len(), items.iter().take(3).map(|(_, t)| t.clone()).collect()))
    })
    .await
}

/// Réécrit le champ titre de tous les fichiers selon la présentation choisie dans les réglages
/// (un seul lot d'historique : Ctrl+Z remet les titres d'avant).
#[tauri::command]
async fn title_format_apply(state: State<'_, AppState>) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let items = title_format_items(&db::open_worker(lib.db_path())?)?;
        let task = lib.tasks.start("tasks.titleFormat", None);
        let items = items.into_iter().map(|(id, raw)| (id, Changes { raw_title: Some(raw), ..Default::default() })).collect();
        let r = lib.edit_each(items, Source::Automatic, "history.titleFormat", Some(&task));
        task.finish();
        r
    })
    .await
}

#[tauri::command]
async fn duplicates_count(state: State<'_, AppState>) -> Result<i64, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        duplicates::prune(&conn)?;
        Ok(conn.query_row("SELECT count(*) FROM duplicate_groups", [], |r| r.get(0))?)
    })
    .await
}

#[tauri::command]
async fn duplicates_list(state: State<'_, AppState>) -> Result<Vec<duplicates::Group>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        duplicates::list(&conn, &lib.mounts())
    })
    .await
}

#[tauri::command]
async fn duplicates_set_keeper(state: State<'_, AppState>, group: i64, track: i64) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || duplicates::set_keeper(&db::open_worker(lib.db_path())?, group, track)).await
}

#[tauri::command]
async fn duplicates_not_duplicates(state: State<'_, AppState>, group: i64) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        duplicates::not_duplicates(&db::open_worker(lib.db_path())?, group)?;
        lib.notify_changed(true);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn duplicates_plan(state: State<'_, AppState>, requests: Vec<duplicates::ResolveRequest>) -> Result<Vec<duplicates::ResolvePlan>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let mounts = lib.mounts();
        requests.iter().map(|r| duplicates::plan(&conn, &mounts, r)).collect()
    })
    .await
}

#[tauri::command]
async fn duplicates_resolve(state: State<'_, AppState>, requests: Vec<duplicates::ResolveRequest>) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let task = (requests.len() > 1).then(|| lib.tasks.start("tasks.duplicatesResolve", None));
        let r = duplicates::resolve(&lib, &requests, task.as_ref());
        if let Some(t) = task {
            t.finish();
        }
        r
    })
    .await
}

#[tauri::command]
async fn quarantine_tracks(state: State<'_, AppState>, ids: Vec<i64>) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.quarantine(&ids, "manual")).await
}

#[tauri::command]
async fn quarantine_list(state: State<'_, AppState>) -> Result<Vec<library::quarantine::QuarantineItem>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.quarantine_list()).await
}

#[tauri::command]
async fn missing_list(state: State<'_, AppState>) -> Result<Vec<library::quarantine::MissingItem>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.missing_list()).await
}

#[tauri::command]
async fn missing_forget(state: State<'_, AppState>, ids: Vec<i64>) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.missing_forget(&ids)).await
}

#[tauri::command]
async fn quarantine_restore(state: State<'_, AppState>, ids: Vec<i64>) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.quarantine_restore(&ids)).await
}

#[tauri::command]
async fn quarantine_summary(state: State<'_, AppState>, ids: Option<Vec<i64>>) -> Result<library::quarantine::QuarantineSummary, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.quarantine_summary(ids.as_deref())).await
}

/// Envoie les fichiers à la corbeille du système. L'interface a d'abord demandé
/// confirmation en affichant leur nombre et leur taille.
#[tauri::command]
async fn quarantine_empty(state: State<'_, AppState>, ids: Option<Vec<i64>>) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || lib.quarantine_empty(ids.as_deref())).await
}

/// Analyse qualité en tâche de fond : tous les morceaux pas encore analysés, ou ceux demandés.
#[tauri::command]
async fn quality_analyze(state: State<'_, AppState>, ids: Option<Vec<i64>>) -> Result<bool, AppError> {
    let lib = state.library()?.clone();
    let Some(running) = crate::util::take(&QUALITY_RUNNING) else { return Ok(false) };
    std::thread::spawn(move || {
        let task = lib.tasks.start("tasks.quality", None);
        match quality::run(&lib, ids, &task) {
            Ok(_) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        drop(running);
    });
    Ok(true)
}

#[tauri::command]
async fn quality_info(state: State<'_, AppState>, id: i64) -> Result<Option<quality::QualityInfo>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || quality::info(&db::open_worker(lib.db_path())?, id)).await
}

/// Spectrogramme d'un morceau (image « data: »), calculé à la demande.
#[tauri::command]
async fn quality_spectrogram(state: State<'_, AppState>, id: i64) -> Result<String, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let path = lib.track_path(&conn, id)?.ok_or(AppError::Offline)?;
        let png = quality::spectrogram_png(&path).map_err(|e| AppError::Io(std::io::Error::other(e)))?;
        Ok(format!("data:image/png;base64,{}", util::b64_encode(&png)))
    })
    .await
}

#[tauri::command]
async fn health_report(state: State<'_, AppState>) -> Result<quality::HealthReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || quality::health(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn relocate_preview(state: State<'_, AppState>, dir: String) -> Result<Vec<quality::Relocation>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let task = lib.tasks.start("tasks.relocate", None);
        let r = quality::relocate_preview(&lib, std::path::Path::new(&dir), Some(&task));
        task.finish();
        r
    })
    .await
}

#[tauri::command]
async fn relocate_apply(state: State<'_, AppState>, items: Vec<quality::Relocation>) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    blocking(move || quality::relocate_apply(&lib, &items)).await
}

// ---------- Rekordbox, playlists, conversion, mises à jour (phase 4) ----------

/// Écrit un fichier exporté à l'endroit choisi par l'utilisateur (la fenêtre « Enregistrer
/// sous » a déjà demandé confirmation si le fichier existait).
fn write_export(path: &str, content: &str) -> Result<(), AppError> {
    let p = std::path::Path::new(path);
    let tmp = p.with_extension("djlm-tmp");
    std::fs::write(&tmp, content.as_bytes())?;
    if let Err(e) = std::fs::rename(&tmp, p) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    log::info!("Fichier exporté : {path}");
    Ok(())
}

fn all_track_ids(conn: &rusqlite::Connection) -> Result<Vec<i64>, AppError> {
    library::query::ids(conn, &Query::default())
}

#[tauri::command]
async fn rekordbox_import(state: State<'_, AppState>, path: String) -> Result<rekordbox::ImportReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || rekordbox::import(&lib, std::path::Path::new(&path))).await
}

#[tauri::command]
async fn rekordbox_status(state: State<'_, AppState>) -> Result<rekordbox::Status, AppError> {
    let lib = state.library()?.clone();
    blocking(move || rekordbox::status(&db::open_worker(lib.db_path())?)).await
}

/// Vide la liste « À recharger » (après « Reload Tag » dans Rekordbox).
#[tauri::command]
async fn rekordbox_reload_clear(state: State<'_, AppState>, ids: Option<Vec<i64>>) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        rekordbox::clear_reload(&db::open_worker(lib.db_path())?, ids.as_deref())?;
        lib.notify_changed(true);
        Ok(())
    })
    .await
}

/// Export Serato : une crate par disque (dossier `_Serato_` du disque).
#[tauri::command]
async fn export_serato(state: State<'_, AppState>, ids: Vec<i64>, name: String) -> Result<exports::SeratoResult, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let rows = rekordbox::export_rows(&conn, &lib.mounts(), &ids)?;
        exports::serato(&conn, &rows, &name)
    })
    .await
}

/// Export Traktor : playlist NML à l'emplacement choisi. Renvoie le nombre de morceaux.
#[tauri::command]
async fn export_traktor(state: State<'_, AppState>, ids: Vec<i64>, name: String, path: String) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let rows = rekordbox::export_rows(&conn, &lib.mounts(), &ids)?;
        write_export(&path, &exports::traktor_nml(&rows, &name))?;
        Ok(rows.iter().filter(|r| r.path.is_some()).count())
    })
    .await
}

/// Export VirtualDJ : playlist M3U dans son dossier « Playlists » (code `vdj_missing` si
/// VirtualDJ n'est pas trouvé). Renvoie le fichier écrit.
#[tauri::command]
async fn export_virtualdj(state: State<'_, AppState>, ids: Vec<i64>, name: String) -> Result<String, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let dir = exports::virtualdj_dir().ok_or_else(|| AppError::InvalidSetting("vdj_missing".into()))?;
        let conn = db::open_worker(lib.db_path())?;
        let (text, _) = rekordbox::m3u(&conn, &lib.mounts(), &ids)?;
        let w = exports::safe_write(&conn, &dir.join(format!("{}.m3u", exports::file_name(&name))), text.as_bytes())?;
        Ok(w.to_string_lossy().to_string())
    })
    .await
}

/// Playlist M3U8 des morceaux donnés (sans `ids` : la liste « À recharger »).
#[tauri::command]
async fn export_m3u(state: State<'_, AppState>, ids: Option<Vec<i64>>, path: String) -> Result<(usize, usize), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let ids = match ids {
            Some(v) => v,
            None => rekordbox::reload_ids(&conn)?,
        };
        let (text, skipped) = rekordbox::m3u(&conn, &lib.mounts(), &ids)?;
        write_export(&path, &text)?;
        Ok((ids.len().saturating_sub(skipped), skipped))
    })
    .await
}

#[tauri::command]
async fn rekordbox_journal_export(state: State<'_, AppState>, path: String, only_rekordbox: bool) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || write_export(&path, &rekordbox::journal_csv(&db::open_worker(lib.db_path())?, only_rekordbox)?)).await
}

/// Export XML vers Rekordbox : morceaux choisis (toute la bibliothèque sans `ids`) et playlists.
#[tauri::command]
async fn rekordbox_export_xml(state: State<'_, AppState>, ids: Option<Vec<i64>>, playlist_ids: Vec<i64>, path: String) -> Result<(usize, usize), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let ids = match ids {
            Some(v) => v,
            None => all_track_ids(&conn)?,
        };
        let all = settings::get_all(&conn)?;
        let set_cues = all.get("rb_export_set_cues").map(|v| v == "true").unwrap_or(false);
        let mut extra = rekordbox::ExtraMarks::new();
        let mut pls = Vec::new();
        for pid in playlist_ids {
            let p = playlists::get(&conn, pid)?;
            let tids = playlists::track_ids(&conn, &p)?;
            // Sets : repères d'enchaînement (début du mélange, entrée du morceau suivant).
            if set_cues && p.kind == "set" {
                let short = |id: i64| prep::commands::short_title(&conn, id);
                for (id, ms, name) in prep::transition::set_marks(&conn, pid, &tids, &short) {
                    extra.entry(id).or_default().push((ms, name));
                }
            }
            pls.push(rekordbox::ExportPlaylist { ids: tids, name: p.name });
        }
        let ws = library::edit::write_settings(&conn);
        let extras = rekordbox::XmlExtras {
            cues: all.get("rb_export_cues").map(|v| v != "off").unwrap_or(false),
            hot_cues: all.get("rb_export_cues").map(|v| v == "memory_hot").unwrap_or(false),
            tags_in_comment: all.get("rb_export_tags_comment").map(|v| v == "true").unwrap_or(false),
        };
        let (xml, n, skipped) = rekordbox::export_xml(&conn, &lib.mounts(), &ids, &pls, ws.version_in_title, ws.artist_in_title, extras, &extra)?;
        write_export(&path, &xml)?;
        Ok((n, skipped))
    })
    .await
}

#[tauri::command]
async fn playlists_list(state: State<'_, AppState>) -> Result<Vec<playlists::PlaylistInfo>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || playlists::list(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn playlist_create(state: State<'_, AppState>, name: String, rules: Option<playlists::Rules>, ids: Option<Vec<i64>>) -> Result<i64, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let id = playlists::create(&conn, &name, rules.as_ref())?;
        if let Some(ids) = ids {
            playlists::add_tracks(&conn, id, &ids)?;
        }
        lib.notify_changed(true);
        Ok(id)
    })
    .await
}

/// Titres qui respectent les règles, pour une playlist sur mesure (ne modifie rien).
#[tauri::command]
async fn playlist_find(state: State<'_, AppState>, rules: playlists::Rules, options: playlists::FindOptions) -> Result<playlists::Found, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        playlists::find(&conn, &rules, &options)
    })
    .await
}

#[tauri::command]
async fn playlist_update(state: State<'_, AppState>, id: i64, name: Option<String>, rules: Option<playlists::Rules>) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        playlists::update(&db::open_worker(lib.db_path())?, id, name.as_deref(), rules.as_ref())?;
        lib.notify_changed(true);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn playlist_delete(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        playlists::delete(&db::open_worker(lib.db_path())?, id)?;
        lib.notify_changed(true);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn playlist_add(state: State<'_, AppState>, id: i64, ids: Vec<i64>) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let n = playlists::add_tracks(&db::open_worker(lib.db_path())?, id, &ids)?;
        lib.notify_changed(true);
        Ok(n)
    })
    .await
}

/// Ajoute (ou déplace) des morceaux à un endroit d'une playlist ou d'un set (vue partagée).
#[tauri::command]
async fn playlist_insert(state: State<'_, AppState>, id: i64, ids: Vec<i64>, at: Option<usize>, move_existing: bool) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let n = playlists::insert_at(&db::open_worker(lib.db_path())?, id, &ids, at, move_existing)?;
        lib.notify_changed(true);
        Ok(n)
    })
    .await
}

#[tauri::command]
async fn playlist_remove(state: State<'_, AppState>, id: i64, ids: Vec<i64>) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        playlists::remove_tracks(&db::open_worker(lib.db_path())?, id, &ids)?;
        lib.notify_changed(true);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn playlist_track_ids(state: State<'_, AppState>, id: i64) -> Result<Vec<i64>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let p = playlists::get(&conn, id)?;
        playlists::track_ids(&conn, &p)
    })
    .await
}

#[tauri::command]
async fn convert_preview(state: State<'_, AppState>, ids: Vec<i64>, target: Option<convert::Target>) -> Result<Vec<convert::ConvertItem>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || convert::plan(&lib, &ids, &target.unwrap_or_default())).await
}

#[tauri::command]
async fn convert_apply(state: State<'_, AppState>, ids: Vec<i64>, target: Option<convert::Target>) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let task = lib.tasks.start("tasks.convert", None);
        let r = convert::convert(&lib, &ids, &target.unwrap_or_default(), Some(&task));
        task.finish();
        r
    })
    .await
}

/// Ouvre la page de téléchargement dans le navigateur (seulement les pages du projet).
#[tauri::command]
async fn open_release_page(app: tauri::AppHandle, url: String) -> Result<(), AppError> {
    use tauri_plugin_opener::OpenerExt;
    if !update::allowed_page(&url) {
        return Err(AppError::InvalidSetting("adresse refusée".into()));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| AppError::Io(std::io::Error::other(e.to_string())))
}

// ---------- Veille musicale (phase 5) ----------

/// Vérifie que la source de veille est activée dans les réglages (désactivées par défaut).
fn watch_enabled(conn: &rusqlite::Connection, source: &str) -> Result<(), AppError> {
    let key = format!("watch_{source}");
    if settings::get(conn, &key)?.as_deref() == Some("true") {
        Ok(())
    } else {
        Err(AppError::InvalidSetting(format!("source désactivée : {source}")))
    }
}

#[tauri::command]
async fn watch_chart(state: State<'_, AppState>, source: String, country: String, genre: i64, kind: String, limit: u32) -> Result<Vec<watch::Item>, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        watch_enabled(&conn, &source)?;
        let mut items = match source.as_str() {
            "apple" => watch::sources::apple_chart(&online.http, &country, &kind, limit)?,
            "deezer" => watch::sources::deezer_chart(&online.http, genre, &kind)?,
            _ => return Err(AppError::InvalidSetting(source)),
        };
        watch::mark(&conn, &mut items)?;
        Ok(items)
    })
    .await
}

#[tauri::command]
async fn watch_genres(state: State<'_, AppState>) -> Result<Vec<watch::sources::Genre>, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || {
        watch_enabled(&db::open_worker(lib.db_path())?, "deezer")?;
        Ok(watch::sources::deezer_genres(&online.http)?)
    })
    .await
}

#[tauri::command]
async fn watch_releases(state: State<'_, AppState>, labels: Vec<String>, country: Option<String>, days: u32) -> Result<Vec<watch::Item>, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        watch_enabled(&conn, "musicbrainz")?;
        let mut items = watch::sources::musicbrainz_releases(&online.http, &labels, country.as_deref(), days, &db::today())?;
        // Discogs (0.9.40, si un jeton est enregistré) : complète les sorties par label.
        if country.is_none() && !labels.is_empty() {
            if let Some(token) = online::key_get(watch::sources::DISCOGS_KEY) {
                match watch::sources::discogs_releases(&online.http, &token, &labels, days, &db::today()) {
                    Ok(more) => {
                        let mut seen: std::collections::HashSet<String> = items.iter().map(|i| watch::match_key(&i.artists, &i.title)).collect();
                        items.extend(more.into_iter().filter(|i| seen.insert(watch::match_key(&i.artists, &i.title))));
                    }
                    Err(e) => log::warn!("Discogs : {e}"),
                }
            }
        }
        watch::mark(&conn, &mut items)?;
        Ok(items)
    })
    .await
}

/// Adresse d'un extrait de 30 s pour écouter un titre (au clic sur ▶ seulement).
#[tauri::command]
async fn watch_preview(state: State<'_, AppState>, item: watch::Item, key: String) -> Result<Option<watch::preview::Preview>, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    let player = state.player.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let service = settings::get(&conn, "watch_preview")?.unwrap_or_else(|| "deezer".into());
        if service == "off" {
            return Err(AppError::InvalidSetting("extraits désactivés".into()));
        }
        let Some(p) = watch::preview::find(&online.http, &item, &service)? else { return Ok(None) };
        // Lecture dans le lecteur de l'application : le son reste en mémoire, jamais sur le disque.
        let (bytes, ext) = watch::preview::download(&online.http, &p)?;
        player.load_bytes(
            bytes,
            ext,
            audio::player::External {
                key,
                title: item.title.clone(),
                version: item.version.clone(),
                artists: item.artists.clone(),
                cover_url: item.cover_url.clone(),
                service: p.service.clone(),
            },
            true,
        );
        Ok(Some(p))
    })
    .await
}

#[tauri::command]
async fn wishlist_list(state: State<'_, AppState>) -> Result<Vec<watch::WishItem>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || watch::wishlist_list(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn wishlist_count(state: State<'_, AppState>) -> Result<i64, AppError> {
    let lib = state.library()?.clone();
    blocking(move || watch::wishlist_count(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn wishlist_add(state: State<'_, AppState>, items: Vec<watch::Item>) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    blocking(move || watch::wishlist_add(&db::open_worker(lib.db_path())?, &items)).await
}

#[tauri::command]
async fn wishlist_set_ignored(state: State<'_, AppState>, ids: Vec<i64>, ignored: bool) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || watch::wishlist_set_ignored(&db::open_worker(lib.db_path())?, &ids, ignored)).await
}

/// Retire (`removed` vrai) ou remet (annulation) des envies.
#[tauri::command]
async fn wishlist_remove(state: State<'_, AppState>, ids: Vec<i64>, removed: bool) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || watch::wishlist_remove(&db::open_worker(lib.db_path())?, &ids, removed)).await
}

#[tauri::command]
async fn wishlist_export_csv(state: State<'_, AppState>, path: String) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || write_export(&path, &watch::wishlist_csv(&db::open_worker(lib.db_path())?)?)).await
}

/// Ouvre une page (boutique, source, Spotify) dans le navigateur : adresses connues seulement.
#[tauri::command]
async fn watch_open_url(app: tauri::AppHandle, url: String) -> Result<(), AppError> {
    use tauri_plugin_opener::OpenerExt;
    if !watch::allowed_url(&url) {
        return Err(AppError::InvalidSetting("adresse refusée".into()));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| AppError::Io(std::io::Error::other(e.to_string())))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SpotifyStatus {
    client_id: String,
    user: String,
    redirect: &'static str,
}

#[tauri::command]
async fn spotify_status(state: State<'_, AppState>) -> Result<SpotifyStatus, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let linked = online::key_get("spotify_refresh").is_some();
        Ok(SpotifyStatus {
            client_id: settings::get(&conn, "spotify_client_id")?.unwrap_or_default(),
            user: if linked { settings::get(&conn, "spotify_user")?.unwrap_or_default() } else { String::new() },
            redirect: watch::spotify::REDIRECT,
        })
    })
    .await
}

/// Lie le compte Spotify : ouvre la page de connexion dans le navigateur et attend le retour.
#[tauri::command]
async fn spotify_connect(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, AppError> {
    use tauri_plugin_opener::OpenerExt;
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        watch::spotify::connect(&online.http, &conn, |url| app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string()))
    })
    .await
}

/// Compte Tidal (0.9.37) : même principe que Spotify.
#[tauri::command]
async fn tidal_status(state: State<'_, AppState>) -> Result<SpotifyStatus, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let linked = online::key_get(watch::tidal::KEY_REFRESH).is_some();
        Ok(SpotifyStatus {
            client_id: settings::get(&conn, "tidal_client_id")?.unwrap_or_default(),
            user: if linked { settings::get(&conn, "tidal_user")?.unwrap_or_default() } else { String::new() },
            redirect: watch::spotify::REDIRECT,
        })
    })
    .await
}

#[tauri::command]
async fn tidal_connect(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, AppError> {
    use tauri_plugin_opener::OpenerExt;
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        watch::tidal::connect(&online.http, &conn, |url| app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string()))
    })
    .await
}

/// Comptes SoundCloud et YouTube (0.9.38, D-921) : même principe que Tidal.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccountStatus {
    client_id: String,
    user: String,
    has_secret: bool,
    redirect: &'static str,
}

fn account_service(service: &str) -> Result<&'static watch::accounts::Service, AppError> {
    watch::accounts::service(service).ok_or_else(|| AppError::InvalidSetting(format!("service inconnu : {service}")))
}

#[tauri::command]
async fn account_status(state: State<'_, AppState>, service: String) -> Result<AccountStatus, AppError> {
    let s = account_service(&service)?;
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let linked = online::key_get(&watch::accounts::key_refresh(s)).is_some();
        Ok(AccountStatus {
            client_id: settings::get(&conn, &format!("{}_client_id", s.id))?.unwrap_or_default(),
            user: if linked { settings::get(&conn, &format!("{}_user", s.id))?.unwrap_or_default() } else { String::new() },
            has_secret: online::key_get(&watch::accounts::key_secret(s)).is_some(),
            redirect: watch::spotify::REDIRECT,
        })
    })
    .await
}

/// Secret client du compte développeur : rangé dans le trousseau, jamais renvoyé à l'interface.
#[tauri::command]
async fn account_set_secret(service: String, secret: String) -> Result<(), AppError> {
    let s = account_service(&service)?;
    blocking(move || online::key_set(&watch::accounts::key_secret(s), &secret)).await
}

#[tauri::command]
async fn account_connect(app: tauri::AppHandle, state: State<'_, AppState>, service: String) -> Result<String, AppError> {
    use tauri_plugin_opener::OpenerExt;
    let s = account_service(&service)?;
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        watch::accounts::connect(&online.http, &conn, s, |url| app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string()))
    })
    .await
}

#[tauri::command]
async fn account_disconnect(state: State<'_, AppState>, service: String) -> Result<(), AppError> {
    let s = account_service(&service)?;
    let lib = state.library()?.clone();
    blocking(move || watch::accounts::disconnect(&db::open_worker(lib.db_path())?, s)).await
}

#[tauri::command]
async fn account_playlists(state: State<'_, AppState>, service: String) -> Result<Vec<watch::accounts::Playlist>, AppError> {
    let s = account_service(&service)?;
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || watch::accounts::playlists(&online.http, &db::open_worker(lib.db_path())?, s)).await
}

/// Compte de streaming lié, pour choisir une playlist à importer.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LinkedAccount {
    service: &'static str,
    name: &'static str,
    user: String,
}

/// Comptes de streaming liés (Spotify, Tidal, SoundCloud, YouTube).
#[tauri::command]
async fn streaming_accounts(state: State<'_, AppState>) -> Result<Vec<LinkedAccount>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let list = [
            ("spotify", "Spotify", "spotify_refresh".to_string()),
            ("tidal", "Tidal", watch::tidal::KEY_REFRESH.to_string()),
            ("soundcloud", "SoundCloud", watch::accounts::key_refresh(&watch::accounts::SOUNDCLOUD)),
            ("youtube", "YouTube", watch::accounts::key_refresh(&watch::accounts::YOUTUBE)),
        ];
        let mut out = Vec::new();
        for (service, name, key) in list {
            if online::key_get(&key).is_some() {
                out.push(LinkedAccount { service, name, user: settings::get(&conn, &format!("{service}_user"))?.unwrap_or_default() });
            }
        }
        Ok(out)
    })
    .await
}

/// Playlists d'un compte lié, sous une forme commune (identifiant, nom, nombre de morceaux).
#[tauri::command]
async fn streaming_playlists(state: State<'_, AppState>, service: String) -> Result<Vec<watch::accounts::Playlist>, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        use watch::accounts::Playlist;
        Ok(match service.as_str() {
            "spotify" => watch::spotify::playlists(&online.http, &conn)?.into_iter().map(|p| Playlist { id: p.id, name: p.name, count: p.tracks as u32 }).collect(),
            "tidal" => watch::tidal::playlists(&online.http, &conn)?.into_iter().map(|p| Playlist { id: p.id, name: p.name, count: p.count }).collect(),
            other => watch::accounts::playlists(&online.http, &conn, account_service(other)?)?,
        })
    })
    .await
}

#[tauri::command]
async fn tidal_disconnect(state: State<'_, AppState>) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || watch::tidal::disconnect(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn tidal_playlists(state: State<'_, AppState>) -> Result<Vec<watch::tidal::Playlist>, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || watch::tidal::playlists(&online.http, &db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn spotify_disconnect(state: State<'_, AppState>) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || watch::spotify::disconnect(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn spotify_playlists(state: State<'_, AppState>) -> Result<Vec<watch::spotify::Playlist>, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || watch::spotify::playlists(&online.http, &db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn spotify_create_playlist(state: State<'_, AppState>, name: String) -> Result<watch::spotify::Playlist, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || watch::spotify::create_playlist(&online.http, &db::open_worker(lib.db_path())?, &name)).await
}

/// Cherche les envies `ids` sur Spotify (aperçu avant ajout).
#[tauri::command]
async fn spotify_find(state: State<'_, AppState>, ids: Vec<i64>) -> Result<Vec<watch::spotify::Match>, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let wishes: Vec<(i64, watch::Item)> =
            watch::wishlist_list(&conn)?.into_iter().filter(|w| ids.contains(&w.id)).map(|w| (w.id, w.item)).collect();
        watch::spotify::find(&online.http, &conn, &wishes)
    })
    .await
}

#[tauri::command]
async fn spotify_add(state: State<'_, AppState>, playlist_id: String, uris: Vec<String>) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    blocking(move || watch::spotify::add(&online.http, &db::open_worker(lib.db_path())?, &playlist_id, &uris)).await
}

// ---------- Outils du DJ (phase 6) ----------

static LOUDNESS_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static ANALYSIS_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[tauri::command]
async fn tags_list(state: State<'_, AppState>) -> Result<Vec<djtools::UserTag>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || djtools::tags_list(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn tag_create(state: State<'_, AppState>, name: String, color: String) -> Result<i64, AppError> {
    let lib = state.library()?.clone();
    blocking(move || djtools::tag_create(&db::open_worker(lib.db_path())?, &name, &color)).await
}

#[tauri::command]
async fn tag_update(state: State<'_, AppState>, id: i64, name: String, color: String) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        djtools::tag_update(&db::open_worker(lib.db_path())?, id, &name, &color)?;
        lib.notify_changed(true);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn tag_delete(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        djtools::tag_delete(&db::open_worker(lib.db_path())?, id)?;
        lib.notify_changed(true);
        Ok(())
    })
    .await
}

#[tauri::command]
async fn tag_apply(state: State<'_, AppState>, tag: i64, ids: Vec<i64>, on: bool) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let n = djtools::tag_apply(&db::open_worker(lib.db_path())?, tag, &ids, on)?;
        lib.notify_changed(true);
        Ok(n)
    })
    .await
}

#[tauri::command]
async fn stats_get(state: State<'_, AppState>) -> Result<djtools::Stats, AppError> {
    let lib = state.library()?.clone();
    blocking(move || djtools::stats(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn set_create(state: State<'_, AppState>, name: String) -> Result<i64, AppError> {
    let lib = state.library()?.clone();
    blocking(move || playlists::create_set(&db::open_worker(lib.db_path())?, &name)).await
}

#[tauri::command]
async fn set_tracks(state: State<'_, AppState>, id: i64) -> Result<Vec<djtools::SetTrack>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || djtools::set_tracks(&db::open_worker(lib.db_path())?, id)).await
}

#[tauri::command]
async fn set_move(state: State<'_, AppState>, id: i64, track: i64, to: usize) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || djtools::set_move(&db::open_worker(lib.db_path())?, id, track, to)).await
}

#[tauri::command]
async fn set_suggestions(state: State<'_, AppState>, after: i64, exclude: Vec<i64>, bpm_range: f64) -> Result<Vec<djtools::Suggestion>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || djtools::suggestions(&db::open_worker(lib.db_path())?, after, &exclude, bpm_range.clamp(1.0, 20.0), 30)).await
}

#[tauri::command]
async fn history_import(state: State<'_, AppState>, path: String) -> Result<djtools::HistoryReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let r = djtools::import_history(&db::open_worker(lib.db_path())?, &lib.mounts(), std::path::Path::new(&path))?;
        lib.notify_changed(true);
        Ok(r)
    })
    .await
}

#[tauri::command]
async fn history_clear(state: State<'_, AppState>) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        db::open_worker(lib.db_path())?.execute("DELETE FROM plays", [])?;
        lib.notify_changed(true);
        Ok(())
    })
    .await
}

/// Sauvegarde de la bibliothèque vers `dest` (tâche suivie dans le panneau des tâches).
#[tauri::command]
async fn backup_run(state: State<'_, AppState>, dest: String) -> Result<djtools::backup::CopyReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let task = lib.tasks.start("tasks.backup", None);
        let r = djtools::backup::backup(&lib, &conn, std::path::Path::new(&dest), Some(&task));
        match &r {
            Ok(_) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        if r.as_ref().map(|x| !x.cancelled).unwrap_or(false) {
            settings::set(&conn, "backup_last", &db::today())?;
        }
        r
    })
    .await
}

/// Copie vers une clé USB (ou tout autre dossier), avec playlist M3U8.
#[tauri::command]
async fn usb_copy(state: State<'_, AppState>, ids: Vec<i64>, dest: String, layout: djtools::backup::Layout, name: String, m3u: bool) -> Result<djtools::backup::CopyReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let task = lib.tasks.start("tasks.usbCopy", None);
        let r = djtools::backup::copy_to(&lib, &conn, &ids, std::path::Path::new(&dest), layout, &name, m3u, Some(&task));
        match &r {
            Ok(_) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        r
    })
    .await
}

/// Mesure du volume perçu en tâche de fond (tous les morceaux non mesurés, ou `ids`).
#[tauri::command]
async fn loudness_run(state: State<'_, AppState>, ids: Option<Vec<i64>>) -> Result<bool, AppError> {
    let lib = state.library()?.clone();
    let Some(running) = crate::util::take(&LOUDNESS_RUNNING) else { return Ok(false) };
    std::thread::spawn(move || {
        let task = lib.tasks.start("tasks.loudness", None);
        let res = db::open_worker(lib.db_path()).and_then(|conn| djtools::loudness::run(&lib, &conn, ids.as_deref(), Some(&task)));
        match res {
            Ok(_) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        drop(running);
    });
    Ok(true)
}

/// Analyse BPM / tonalité / énergie en tâche de fond (morceaux sans BPM ou tonalité, ou `ids`).
#[tauri::command]
async fn analysis_run(state: State<'_, AppState>, ids: Option<Vec<i64>>) -> Result<bool, AppError> {
    let lib = state.library()?.clone();
    let Some(running) = crate::util::take(&ANALYSIS_RUNNING) else { return Ok(false) };
    std::thread::spawn(move || {
        let task = lib.tasks.start("tasks.analysis", None);
        let res = db::open_worker(lib.db_path()).and_then(|conn| djtools::analysis::run(&lib, &conn, ids.as_deref(), Some(&task)));
        match res {
            Ok(_) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        drop(running);
    });
    Ok(true)
}

#[tauri::command]
async fn analysis_proposals(state: State<'_, AppState>) -> Result<Vec<djtools::analysis::Proposal>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || djtools::analysis::proposals(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
async fn analysis_apply(state: State<'_, AppState>, ids: Vec<i64>) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let task = (ids.len() > 3).then(|| lib.tasks.start("tasks.edit", None));
        let r = djtools::analysis::apply(&lib, &conn, &ids, task.as_ref());
        if let Some(t) = task {
            t.finish();
        }
        r
    })
    .await
}

/// Aperçu de la réparation des dates abîmées (morceaux `ids`, sinon toute la bibliothèque).
#[tauri::command]
async fn dates_plan(state: State<'_, AppState>, ids: Option<Vec<i64>>) -> Result<Vec<djtools::dates::RepairItem>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let ids = match ids {
            Some(v) => v,
            None => all_track_ids(&conn)?,
        };
        djtools::dates::plan(&lib, &conn, &ids)
    })
    .await
}

#[tauri::command]
async fn dates_apply(state: State<'_, AppState>, ids: Vec<i64>) -> Result<EditReport, AppError> {
    let lib = state.library()?.clone();
    blocking(move || djtools::dates::apply(&lib, &db::open_worker(lib.db_path())?, &ids)).await
}

// ---------- Remaster (phase 7) ----------

/// Écoute en cours avec le traitement en direct (réglages modifiables, bascule A/B).
static REMASTER_LIVE: Mutex<Option<audio::player::LiveHandle>> = Mutex::new(None);
static REMASTER_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn remaster_path(lib: &library::Library, id: i64) -> Result<PathBuf, AppError> {
    let conn = db::open_worker(lib.db_path())?;
    lib.track_path(&conn, id)?.ok_or(AppError::Offline)
}

#[tauri::command]
async fn remaster_get(state: State<'_, AppState>, id: i64) -> Result<Option<remaster::dsp::Settings>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || remaster::engine::load_settings(&db::open_worker(lib.db_path())?, id)).await
}

#[tauri::command]
fn remaster_default() -> remaster::dsp::Settings {
    remaster::dsp::Settings::default()
}

/// Réglages automatiques (analyse du morceau) pour un préréglage.
#[tauri::command]
async fn remaster_auto(state: State<'_, AppState>, id: i64, preset: String) -> Result<remaster::dsp::Settings, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let path = remaster_path(&lib, id)?;
        let m = remaster::engine::measure(&path).map_err(|e| AppError::Io(std::io::Error::other(e)))?;
        Ok(remaster::engine::auto_settings(&m, &preset))
    })
    .await
}

/// Spectre (24 bandes) : d'origine si `settings` est absent, sinon traité.
#[tauri::command]
async fn remaster_spectrum(state: State<'_, AppState>, id: i64, settings: remaster::dsp::Settings) -> Result<remaster::engine::Compare, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let path = remaster_path(&lib, id)?;
        remaster::engine::compare(&path, &settings).map_err(|e| AppError::Io(std::io::Error::other(e)))
    })
    .await
}

/// Calcule le gain du volume cible et les volumes avant / après ; met à jour l'écoute en cours.
#[tauri::command]
async fn remaster_level(state: State<'_, AppState>, id: i64, settings: remaster::dsp::Settings) -> Result<remaster::engine::Prepared, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let path = remaster_path(&lib, id)?;
        let p = remaster::engine::prepare(&path, &settings.clamped()).map_err(|e| AppError::Io(std::io::Error::other(e)))?;
        if let Ok(guard) = REMASTER_LIVE.lock() {
            if let Some(live) = guard.as_ref() {
                if let Ok(mut l) = live.lock() {
                    l.settings = settings.clamped();
                    l.gain_db = p.gain_db;
                    l.bypass_gain_db = p.after_lufs - p.before_lufs;
                    l.version += 1;
                }
            }
        }
        Ok(p)
    })
    .await
}

/// Écoute du morceau avec le traitement en direct, dans le lecteur du bas.
#[tauri::command]
async fn remaster_listen(state: State<'_, AppState>, id: i64, settings: remaster::dsp::Settings) -> Result<remaster::engine::Prepared, AppError> {
    let lib = state.library()?.clone();
    let player = state.player.clone();
    blocking(move || {
        let path = remaster_path(&lib, id)?;
        let s = settings.clamped();
        let p = remaster::engine::prepare(&path, &s).map_err(|e| AppError::Io(std::io::Error::other(e)))?;
        let live: audio::player::LiveHandle = std::sync::Arc::new(Mutex::new(audio::player::Live {
            settings: s.clone(),
            gain_db: p.gain_db,
            bypass: false,
            bypass_gain_db: p.after_lufs - p.before_lufs,
            version: 1,
        }));
        if let Ok(mut g) = REMASTER_LIVE.lock() {
            *g = Some(live.clone());
        }
        let conn = db::open_worker(lib.db_path())?;
        let duration: i64 = conn.query_row("SELECT coalesce(duration_ms, 0) FROM tracks WHERE id = ?1", [id], |r| r.get(0))?;
        let start_ms = (s.start_s * 1000.0) as u64;
        player.load_live(id, path, duration.max(0) as u64, live);
        if start_ms > 0 {
            player.seek(start_ms);
        }
        Ok(p)
    })
    .await
}

/// Réglages changés pendant l'écoute (sans recalcul du volume : voir `remaster_level`).
#[tauri::command]
fn remaster_update(settings: remaster::dsp::Settings) {
    if let Ok(guard) = REMASTER_LIVE.lock() {
        if let Some(live) = guard.as_ref() {
            if let Ok(mut l) = live.lock() {
                l.settings = settings.clamped();
                l.version += 1;
            }
        }
    }
}

/// Bascule avant (son d'origine, même volume perçu) / après.
#[tauri::command]
fn remaster_ab(bypass: bool) {
    if let Ok(guard) = REMASTER_LIVE.lock() {
        if let Some(live) = guard.as_ref() {
            if let Ok(mut l) = live.lock() {
                l.bypass = bypass;
            }
        }
    }
}

/// Export du morceau traité dans un nouveau WAV (tâche suivie, annulable par Ctrl+Z).
#[tauri::command]
async fn remaster_export(state: State<'_, AppState>, id: i64, settings: remaster::dsp::Settings, format: Option<String>) -> Result<remaster::engine::ExportResult, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let task = lib.tasks.start("tasks.remaster", None);
        let batch = history::begin_batch(&conn, "history.remaster", None)?;
        let format = format.unwrap_or_else(|| prep::derive::DEFAULT_FORMAT.into());
        let r = remaster::engine::export_as(&lib, &conn, id, &settings, &format, batch, Some(&task));
        match &r {
            Ok(_) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        let _ = history::drop_if_empty(&conn, batch);
        match &r {
            Ok(x) => lib.notify_created(&[x.track_id]),
            Err(_) => lib.notify_changed(true),
        }
        r
    })
    .await
}

/// Remaster en lot (préréglage appliqué à chaque morceau), en tâche de fond.
#[tauri::command]
async fn remaster_batch(state: State<'_, AppState>, ids: Vec<i64>, preset: String, settings: Option<remaster::dsp::Settings>, format: Option<String>) -> Result<bool, AppError> {
    let format = format.unwrap_or_else(|| prep::derive::DEFAULT_FORMAT.into());
    let lib = state.library()?.clone();
    let Some(running) = crate::util::take(&REMASTER_RUNNING) else { return Ok(false) };
    std::thread::spawn(move || {
        let task = lib.tasks.start("tasks.remasterBatch", None);
        task.set_total(ids.len() as u64);
        let res = (|| -> Result<(), AppError> {
            let conn = db::open_worker(lib.db_path())?;
            let batch = history::begin_batch(&conn, "history.remaster", None)?;
            for (i, id) in ids.iter().enumerate() {
                if task.is_cancelled() {
                    break;
                }
                let one = (|| -> Result<(), AppError> {
                    let path = remaster_path(&lib, *id)?;
                    // Préréglage de l'utilisateur : ses réglages tels quels (sans la coupe, propre à chaque morceau).
                    let s = match settings.as_ref() {
                        Some(st) => remaster::dsp::Settings { start_s: 0.0, end_s: 0.0, ..st.clone() }.clamped(),
                        None => {
                            let m = remaster::engine::measure(&path).map_err(|e| AppError::Io(std::io::Error::other(e)))?;
                            remaster::engine::auto_settings(&m, &preset)
                        }
                    };
                    remaster::engine::export_as(&lib, &conn, *id, &s, &format, batch, Some(&task))?;
                    Ok(())
                })();
                if let Err(e) = one {
                    log::warn!("Remaster impossible (morceau {id}) : {e}");
                }
                task.progress(i as u64 + 1);
                lib.notify_changed(false);
            }
            history::drop_if_empty(&conn, batch)?;
            Ok(())
        })();
        match res {
            Ok(()) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        lib.notify_changed(true);
        drop(running);
    });
    Ok(true)
}

#[tauri::command]
async fn update_check(app: tauri::AppHandle) -> Result<update::UpdateInfo, AppError> {
    let mut info = blocking(update::check).await?;
    if info.newer {
        info.signed = signed_update(&app).await.is_some();
    }
    Ok(info)
}

/// Mise à jour signée publiée avec la version (fichier latest.json, D-909). `None` si la version
/// publiée n'en a pas : l'ancienne méthode (installateur vérifié par empreinte) prend le relais.
async fn signed_update(app: &tauri::AppHandle) -> Option<tauri_plugin_updater::Update> {
    use tauri_plugin_updater::UpdaterExt;
    let updater = app.updater().map_err(|e| log::info!("Mise à jour signée indisponible : {e}")).ok()?;
    updater.check().await.map_err(|e| log::info!("Mise à jour signée introuvable : {e}")).ok().flatten()
}

/// Télécharge la mise à jour signée (signature vérifiée par Tauri avec la clé publique intégrée),
/// l'installe puis relance l'application. Annulable pendant le téléchargement.
async fn install_signed(app: &tauri::AppHandle, tasks: &Arc<Tasks>, up: tauri_plugin_updater::Update) -> Result<(), AppError> {
    let task = tasks.start("tasks.update", Some(format!("v{}", up.version)));
    let mut done = 0u64;
    let res = {
        let dl = up.download(
            |n, total| {
                if done == 0 {
                    if let Some(t) = total {
                        task.set_total(t);
                    }
                }
                done += n as u64;
                task.progress(done);
            },
            || {},
        );
        let cancel = async {
            while !task.is_cancelled() {
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        };
        tokio::select! {
            r = dl => Some(r),
            _ = cancel => None,
        }
    };
    let bytes = match res {
        Some(Ok(b)) => b,
        Some(Err(e)) => {
            task.fail(e.to_string());
            return Err(AppError::Network(e.to_string()));
        }
        None => {
            task.finish();
            return Err(AppError::Cancelled);
        }
    };
    task.finish();
    log::info!("Mise à jour signée v{} : installation", up.version);
    QUIT_CONFIRMED.store(true, std::sync::atomic::Ordering::Relaxed);
    if let Err(e) = up.install(bytes) {
        QUIT_CONFIRMED.store(false, std::sync::atomic::Ordering::Relaxed);
        return Err(AppError::Network(e.to_string()));
    }
    app.restart();
}

/// Télécharge l'installateur de la dernière version (Windows), vérifie son empreinte, le lance
/// puis ferme l'application pour qu'il puisse la remplacer. Refusé pendant la lecture continue.
#[tauri::command]
async fn update_install(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    if state.continuous.as_ref().map(|c| c.active()).unwrap_or(false) {
        return Err(AppError::InvalidSetting("continuous_active".into()));
    }
    if let Some(up) = signed_update(&app).await {
        return install_signed(&app, &state.tasks, up).await;
    }
    let tasks = state.tasks.clone();
    let path = blocking(move || {
        let info = update::check()?;
        if !info.newer {
            return Err(AppError::InvalidSetting("up_to_date".into()));
        }
        let Some(inst) = info.installer else { return Err(AppError::InvalidSetting("no_installer".into())) };
        let task = tasks.start("tasks.update", Some(inst.name.clone()));
        match update::download(&inst, &task) {
            Ok(p) => {
                task.finish();
                Ok(p)
            }
            Err(e) => {
                task.fail(e.to_string());
                Err(e)
            }
        }
    })
    .await?;
    log::info!("Mise à jour : lancement de {}", path.display());
    std::process::Command::new(&path).spawn()?;
    QUIT_CONFIRMED.store(true, std::sync::atomic::Ordering::Relaxed);
    app.exit(0);
    Ok(())
}

#[tauri::command]
fn tasks_list(state: State<'_, AppState>) -> Vec<TaskInfo> {
    state.tasks.list()
}

#[tauri::command]
fn task_cancel(state: State<'_, AppState>, id: u64) {
    state.tasks.cancel(id);
}

/// Sous Windows : pas de fenêtre « Insérez un disque » quand un lecteur vide est interrogé.
fn quiet_drive_errors() {
    #[cfg(windows)]
    // SAFETY : simple réglage du mode d'erreur du processus.
    unsafe {
        windows_sys::Win32::System::Diagnostics::Debug::SetErrorMode(
            windows_sys::Win32::System::Diagnostics::Debug::SEM_FAILCRITICALERRORS,
        );
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    quiet_drive_errors();
    tauri::Builder::default()
        // Une seule fenêtre : un fichier ouvert pendant que l'application tourne lui est transmis.
        .plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            open_with::received(app, open_with::audio_args(argv, Some(std::path::Path::new(&cwd))));
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir { file_name: Some(LOG_FILE_NAME.into()) }),
                ])
                .level(log::LevelFilter::Info)
                // Les bibliothèques audio écrivent une ligne par fichier : on ne garde que leurs erreurs.
                .filter(|m| {
                    let t = m.target();
                    !(t.starts_with("symphonia") || t.starts_with("lofty")) || m.level() <= log::Level::Error
                })
                .timezone_strategy(tauri_plugin_log::TimezoneStrategy::UseLocal)
                .max_file_size(2_000_000)
                .rotation_strategy(RotationStrategy::KeepSome(5))
                .build(),
        )
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            #[allow(unused_mut)]
            let mut data_dir = app.path().app_data_dir()?;
            // Essais de développement : base séparée, pour ne jamais toucher à celle de l'utilisateur.
            #[cfg(debug_assertions)]
            if let Ok(dir) = std::env::var("DJLM_DEV_DATA_DIR") {
                data_dir = PathBuf::from(dir);
            }
            let log_dir = app.path().app_log_dir()?;
            log::info!("Démarrage de Noise {}", env!("CARGO_PKG_VERSION"));
            // Fichiers audio passés au lancement (double-clic sur un fichier, « Ouvrir avec »).
            open_with::received(app.handle(), open_with::audio_args(std::env::args(), None));

            let default_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                log::error!("Erreur fatale : {info}");
                default_hook(info);
            }));

            let tasks = Tasks::new(Some(app.handle().clone()));
            let (db, db_path, db_error) = match db::open(&data_dir) {
                Ok((conn, path)) => (Some(conn), path, None),
                Err(e) => {
                    log::error!("Impossible d'ouvrir la base de données : {e}");
                    (None, data_dir.join("library.sqlite"), Some(ErrorInfo::from(&e)))
                }
            };
            if let Some(Ok(Some(t))) = db.as_ref().map(|c| settings::get(c, "char_replacements")) {
                rename::template::set_user_replacements(&t);
            }
            let library = db.as_ref().map(|_| Library::new(db_path.clone(), tasks.clone(), Some(app.handle().clone())));
            if let Some(lib) = &library {
                let lib = lib.clone();
                // Détection des disques puis indexation incrémentale, sans bloquer l'ouverture.
                std::thread::spawn(move || {
                    if let Err(e) = lib.refresh_mounts() {
                        log::warn!("Détection des disques : {e}");
                    }
                    if let Err(e) = db::open_worker(lib.db_path()).and_then(|c| history::prune(&c)) {
                        log::warn!("Nettoyage de l'historique : {e}");
                    }
                    // Index de recherche préparé d'avance : la première recherche est immédiate.
                    if let Err(e) = db::open_worker(lib.db_path()).and_then(|c| search::index(&c).map(|_| ())) {
                        log::warn!("Index de recherche : {e}");
                    }
                    let data_dir = lib.db_path().parent().map(|p| p.to_path_buf());
                    if let Some(dir) = data_dir {
                        if let Err(e) = db::open_worker(lib.db_path()).and_then(|c| db::daily_backup(&c, &dir)) {
                            log::warn!("Sauvegarde quotidienne : {e}");
                        }
                    }
                    // Réservé aux essais automatiques de développement : ajoute un dossier au démarrage.
                    #[cfg(debug_assertions)]
                    if let Ok(dir) = std::env::var("DJLM_DEV_ADD_ROOT") {
                        if let Err(e) = lib.add_root(std::path::Path::new(&dir), "library") {
                            log::warn!("DJLM_DEV_ADD_ROOT : {e}");
                        }
                    }
                    lib.restart_watcher();
                    lib.spawn_scan(None);
                    lib.start_monitor();
                    lib.start_shared_sync();
                    prep::downloads::spawn(lib.clone());
                });
            }
            let player = audio::player::PlayerHandle::spawn(Some(app.handle().clone()));
            let online = library.as_ref().map(|lib| online::Online::new(lib.clone(), data_dir.clone(), Some(app.handle().clone())));
            if let Some(o) = &online {
                o.start_worker();
                o.start_follow();
            }
            let continuous = library.as_ref().map(|lib| audio::queue::Continuous::spawn(lib.clone(), Some(app.handle().clone())));
            let studio = library.as_ref().map(|lib| audio::studio_ctl::Studio::new(lib.clone()));
            app.manage(AppState { db: Mutex::new(db), db_path, db_error, log_dir, library, tasks, player, online, continuous, studio });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            startup_status,
            get_settings,
            set_setting,
            log_message,
            diagnostic_report,
            bug_report_open,
            bug_report_email,
            library_add_root,
            library_remove_root,
            library_roots,
            library_volumes,
            library_rescan,
            library_query,
            library_suggest,
            library_facets,
            universal_local,
            universal_online,
            match_external,
            natural_parse,
            studio_load,
            studio_deck,
            studio_set,
            studio_prepare,
            studio_replay,
            studio_stop,
            studio_state,
            studio_waveform,
            studio_grid,
            studio_save,
            studio_open,
            studio_transitions,
            studio_export,
            playlist_import,
            discogs_key_set,
            cloud_free,
            discogs_key_status,
            import_follow,
            import_followed,
            streaming_accounts,
            streaming_playlists,
            youtube_key_set,
            youtube_key_status,
            continuous_start,
            continuous_add,
            continuous_remove,
            continuous_move,
            continuous_skip,
            continuous_stop,
            continuous_fade,
            continuous_status,
            continuous_options,
            audio_outputs,
            audio_set_headphone,
            app_quit_confirmed,
            tracks_set_languages,
            track_set_latin,
            latin_generate,
            library_rows,
            library_genres,
            tracks_edit,
            tracks_edit_each,
            artists_repair_list,
            tracks_set_lock,
            history_list,
            history_apply,
            track_cover,
            cover_prepare,
            online_search,
            online_status,
            online_results,
            drag_out,
            drag_over_other,
            online_accept,
            online_reject,
            online_accept_many,
            online_unreject,
            online_manual_search,
            online_cover_previews,
            online_cover_fetch,
            cover_from_url,
            image_data,
            online_set_key,
            online_key_status,
            online_test,
            online_call_stats,
            inbox_list,
            inbox_file,
            folders_list,
            folder_create,
            folder_move,
            tracks_move_preview,
            tracks_move,
            reveal,
            database_export,
            database_import,
            player_load,
            player_command,
            player_state,
            waveform,
            rename_preview,
            rename_apply,
            rename_validate,
            clean_preview,
            clean_apply,
            parse_preview,
            parse_apply,
            duplicates_find,
            duplicates_list,
            duplicates_count,
            tracks_sync_wav,
            title_format_preview,
            title_format_apply,
            duplicates_set_keeper,
            duplicates_not_duplicates,
            duplicates_plan,
            duplicates_resolve,
            quarantine_tracks,
            quarantine_list,
            quarantine_restore,
            missing_list,
            missing_forget,
            quarantine_summary,
            quarantine_empty,
            quality_analyze,
            quality_info,
            quality_spectrogram,
            health_report,
            relocate_preview,
            relocate_apply,
            rekordbox_import,
            rekordbox_status,
            rekordbox_reload_clear,
            export_m3u,
            rekordbox_journal_export,
            rekordbox_export_xml,
            playlists_list,
            playlist_create,
            playlist_update,
            playlist_find,
            playlist_delete,
            playlist_add,
            playlist_insert,
            playlist_remove,
            playlist_track_ids,
            convert_preview,
            convert_apply,
            update_check,
            update_install,
            open_release_page,
            remaster_get,
            remaster_default,
            remaster_auto,
            remaster_spectrum,
            remaster_level,
            remaster_listen,
            remaster_update,
            remaster_ab,
            remaster_export,
            remaster_batch,
            prep::commands::structure_run,
            prep::commands::structure_get,
            prep::commands::structure_save,
            prep::commands::structure_reset,
            prep::commands::silence_detect,
            prep::commands::silence_listen,
            prep::commands::silence_apply,
            prep::commands::similar_tracks,
            similar_play,
            prep::commands::set_generate,
            prep::commands::setlist_generate,
            prep::commands::setlist_analyze,
            prep::commands::setlist_alternatives,
            prep::commands::setlist_save,
            prep::commands::setlist_load,
            prep::commands::transition_play,
            prep::commands::djedit_export,
            prep::commands::djedit_waveform,
            prep::commands::djedit_clip_loop,
            prep::commands::djedit_play,
            prep::commands::djedit_stems_prepare,
            prep::commands::djedit_stems_release,
            prep::commands::usb_check,
            prep::commands::stems_status,
            prep::commands::stems_install,
            prep::commands::stems_remove,
            prep::commands::stems_separate,
            prep::commands::vocals_detect,
            prep::commands::lyrics_search,
            cloud_detect,
            text_file_read,
            text_file_write,
            library_add_cloud_root,
            cloud_sync,
            prep::commands::mix_play,
            prep::commands::mix_plan,
            prep::commands::mix_get,
            prep::commands::mix_save,
            export_serato,
            export_traktor,
            export_virtualdj,
            prep::commands::lyrics_get,
            library::genres::genres_list,
            library::genres::genre_nearest,
            library::genres::genre_add,
            library::genres::genre_rename,
            library::genres::genre_delete,
            library::genres::genre_tree,
            library::genres::genre_set_parent,
            library::genres::genre_proposals,
            library::genres::genre_accept,
            library::genres::genre_refuse,
            library::genres::genre_tree_export,
            library::genres::genre_tree_import,
            tags_list,
            tag_create,
            tag_update,
            tag_delete,
            tag_apply,
            stats_get,
            set_create,
            set_tracks,
            set_move,
            set_suggestions,
            history_import,
            history_clear,
            backup_run,
            usb_copy,
            loudness_run,
            analysis_run,
            analysis_proposals,
            analysis_apply,
            dates_plan,
            dates_apply,
            watch_chart,
            watch_genres,
            watch_releases,
            watch_preview,
            wishlist_list,
            wishlist_count,
            wishlist_add,
            wishlist_set_ignored,
            wishlist_remove,
            wishlist_export_csv,
            watch_open_url,
            spotify_status,
            spotify_connect,
            spotify_disconnect,
            tidal_status,
            tidal_connect,
            tidal_disconnect,
            tidal_playlists,
            account_status,
            account_set_secret,
            account_connect,
            account_disconnect,
            account_playlists,
            spotify_playlists,
            spotify_create_playlist,
            spotify_find,
            spotify_add,
            tasks_list,
            task_cancel,
            opened_files_take,
            open_file_play,
            open_default_apps
        ])
        // Quitter pendant la lecture continue demande une confirmation (lot C2).
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let busy = window.app_handle().try_state::<AppState>().and_then(|s| s.continuous.as_ref().map(|c| c.active())).unwrap_or(false);
                if busy && !QUIT_CONFIRMED.load(std::sync::atomic::Ordering::Relaxed) {
                    api.prevent_close();
                    let _ = tauri::Emitter::emit(window, "continuous:quit-confirm", ());
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("impossible de démarrer l'application")
        .run(|_app, _event| {
            // Mac : fichiers ouverts depuis le Finder.
            #[cfg(any(target_os = "macos", target_os = "ios"))]
            if let tauri::RunEvent::Opened { urls } = _event {
                let files: Vec<String> = urls
                    .into_iter()
                    .filter_map(|u| u.to_file_path().ok())
                    .filter(|p| p.is_file() && tags::is_audio_path(p))
                    .map(|p| p.to_string_lossy().into_owned())
                    .collect();
                open_with::received(_app, files);
            }
        });
}
