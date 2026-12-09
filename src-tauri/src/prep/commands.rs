//! Commandes de l'interface pour la phase 8.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::State;

use crate::error::AppError;
use crate::{blocking, db, playlists, AppState};

use super::{similar, structure};

static STRUCTURE_RUNNING: AtomicBool = AtomicBool::new(false);

/// Analyse de structure en tâche de fond (sélection, ou tous les morceaux sans résultat).
#[tauri::command]
pub async fn structure_run(state: State<'_, AppState>, ids: Option<Vec<i64>>) -> Result<bool, AppError> {
    let lib = state.library()?.clone();
    if STRUCTURE_RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    std::thread::spawn(move || {
        let task = lib.tasks.start("tasks.structure", None);
        let res = db::open_worker(lib.db_path()).and_then(|conn| structure::run(&lib, &conn, ids.as_deref(), Some(&task)));
        match res {
            Ok(_) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        STRUCTURE_RUNNING.store(false, Ordering::SeqCst);
    });
    Ok(true)
}

#[tauri::command]
pub async fn structure_get(state: State<'_, AppState>, id: i64) -> Result<Option<structure::Structure>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || structure::get(&db::open_worker(lib.db_path())?, id)).await
}

#[tauri::command]
pub async fn similar_tracks(state: State<'_, AppState>, id: i64, limit: Option<usize>) -> Result<Vec<similar::Similar>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || similar::similar(&db::open_worker(lib.db_path())?, id, limit.unwrap_or(30))).await
}

/// Génère un set et l'enregistre sous `name` ; renvoie (identifiant du set, nombre de morceaux).
#[tauri::command]
pub async fn set_generate(state: State<'_, AppState>, name: String, plan: similar::SetPlan) -> Result<(i64, usize), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let order = similar::generate(&conn, &plan)?;
        if order.is_empty() {
            return Ok((0, 0));
        }
        let id = playlists::create_set(&conn, &name)?;
        playlists::add_tracks(&conn, id, &order)?;
        lib.notify_changed(true);
        Ok((id, order.len()))
    })
    .await
}

// ---------- Générateur de set list (lot D2) ----------

fn online_volumes(lib: &crate::library::Library) -> std::collections::HashSet<i64> {
    lib.mounts().keys().copied().collect()
}

#[tauri::command]
pub async fn setlist_generate(state: State<'_, AppState>, criteria: super::setlist::Criteria) -> Result<super::setlist::Generated, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let cands = super::setlist::pool(&conn, &criteria, &online_volumes(&lib))?;
        Ok(super::setlist::generate(&cands, &criteria))
    })
    .await
}

/// Transitions, explications et alertes recalculées après un réglage à la main.
#[tauri::command]
pub async fn setlist_analyze(state: State<'_, AppState>, criteria: super::setlist::Criteria, ids: Vec<i64>, bpm_min: f64, bpm_max: f64) -> Result<super::setlist::Generated, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        // Les morceaux ajoutés à la main comptent même hors des critères.
        let mut c = criteria.clone();
        c.fav_titles.extend(ids.iter().map(|&id| super::setlist::Favorite { id, kind: "manual".into() }));
        let cands = super::setlist::pool(&conn, &c, &online_volumes(&lib))?;
        Ok(super::setlist::analyze(&cands, &criteria, &ids, bpm_min, bpm_max))
    })
    .await
}

#[tauri::command]
pub async fn setlist_alternatives(state: State<'_, AppState>, criteria: super::setlist::Criteria, ids: Vec<i64>, index: usize) -> Result<Vec<i64>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let mut c = criteria.clone();
        c.fav_titles.extend(ids.iter().map(|&id| super::setlist::Favorite { id, kind: "manual".into() }));
        let cands = super::setlist::pool(&conn, &c, &online_volumes(&lib))?;
        Ok(super::setlist::alternatives(&cands, &criteria, &ids, index))
    })
    .await
}

#[tauri::command]
pub async fn setlist_save(state: State<'_, AppState>, id: Option<i64>, name: String, criteria: super::setlist::Criteria, ids: Vec<i64>, label: String) -> Result<i64, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let id = super::setlist::save(&db::open_worker(lib.db_path())?, id, &name, &criteria, &ids, &label)?;
        lib.notify_changed(true);
        Ok(id)
    })
    .await
}

#[tauri::command]
pub async fn setlist_load(state: State<'_, AppState>, id: i64) -> Result<Option<super::setlist::Saved>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || super::setlist::load(&db::open_worker(lib.db_path())?, id)).await
}

/// Titre court d'un morceau (« Artiste – Titre »).
pub fn short_title(conn: &rusqlite::Connection, id: i64) -> String {
    conn.query_row("SELECT coalesce(main_artist, ''), coalesce(title, file_name) FROM tracks WHERE id = ?1", [id], |r| {
        let (a, t): (String, String) = (r.get(0)?, r.get(1)?);
        Ok(if a.is_empty() { t } else { format!("{a} – {t}") })
    })
    .unwrap_or_default()
}

/// Essai d'un enchaînement de `a` vers `b` dans le lecteur (16 ou 32 mesures).
#[tauri::command]
pub async fn transition_play(state: State<'_, AppState>, a: i64, b: i64, bars: usize) -> Result<super::transition::Plan, AppError> {
    let lib = state.library()?.clone();
    let player = state.player.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let sa = structure::ensure(&lib, &conn, a)?;
        let sb = structure::ensure(&lib, &conn, b)?;
        let pa = lib.track_path(&conn, a)?.ok_or(AppError::Offline)?;
        let pb = lib.track_path(&conn, b)?.ok_or(AppError::Offline)?;
        let plan = super::transition::plan(pa, &sa, pb, &sb, if bars >= 32 { 32 } else { 16 }).map_err(AppError::InvalidSetting)?;
        let external = crate::audio::player::External {
            key: format!("transition:{a}:{b}"),
            title: format!("{} → {}", short_title(&conn, a), short_title(&conn, b)),
            version: None,
            artists: vec![],
            cover_url: None,
            service: "transition".into(),
        };
        player.load_transition(plan.clone(), external);
        Ok(plan)
    })
    .await
}

/// Écoute d'un enchaînement avec ses réglages (calage, longueur, tempos).
#[tauri::command]
pub async fn mix_play(state: State<'_, AppState>, a: i64, b: i64, opts: super::transition::MixOpts) -> Result<super::transition::Plan, AppError> {
    let lib = state.library()?.clone();
    let player = state.player.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let sa = structure::ensure(&lib, &conn, a)?;
        let sb = structure::ensure(&lib, &conn, b)?;
        let pa = lib.track_path(&conn, a)?.ok_or(AppError::Offline)?;
        let pb = lib.track_path(&conn, b)?.ok_or(AppError::Offline)?;
        let plan = super::transition::plan_with(pa, &sa, pb, &sb, &opts).map_err(AppError::InvalidSetting)?;
        let external = crate::audio::player::External {
            key: format!("transition:{a}:{b}"),
            title: format!("{} → {}", short_title(&conn, a), short_title(&conn, b)),
            version: None,
            artists: vec![],
            cover_url: None,
            service: "transition".into(),
        };
        player.load_transition(plan.clone(), external);
        Ok(plan)
    })
    .await
}

/// Calage calculé d'un enchaînement, sans l'écouter (affichage des réglages automatiques).
#[tauri::command]
pub async fn mix_plan(state: State<'_, AppState>, a: i64, b: i64, opts: super::transition::MixOpts) -> Result<super::transition::Plan, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let sa = structure::ensure(&lib, &conn, a)?;
        let sb = structure::ensure(&lib, &conn, b)?;
        let pa = lib.track_path(&conn, a)?.ok_or(AppError::Offline)?;
        let pb = lib.track_path(&conn, b)?.ok_or(AppError::Offline)?;
        super::transition::plan_with(pa, &sa, pb, &sb, &opts).map_err(AppError::InvalidSetting)
    })
    .await
}

/// Réglages enregistrés de l'enchaînement A → B dans un set (par défaut : automatique).
#[tauri::command]
pub async fn mix_get(state: State<'_, AppState>, set: i64, a: i64, b: i64) -> Result<super::transition::MixOpts, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let raw: Option<String> = rusqlite::OptionalExtension::optional(conn.query_row(
            "SELECT opts FROM set_mixes WHERE playlist_id = ?1 AND a_id = ?2 AND b_id = ?3",
            [set, a, b],
            |r| r.get(0),
        ))?;
        Ok(raw.and_then(|r| serde_json::from_str(&r).ok()).unwrap_or_default())
    })
    .await
}

#[tauri::command]
pub async fn mix_save(state: State<'_, AppState>, set: i64, a: i64, b: i64, opts: super::transition::MixOpts) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        if opts == super::transition::MixOpts::default() {
            conn.execute("DELETE FROM set_mixes WHERE playlist_id = ?1 AND a_id = ?2 AND b_id = ?3", [set, a, b])?;
        } else {
            conn.execute(
                "INSERT INTO set_mixes (playlist_id, a_id, b_id, opts) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(playlist_id, a_id, b_id) DO UPDATE SET opts = excluded.opts",
                rusqlite::params![set, a, b, serde_json::to_string(&opts).unwrap_or_default()],
            )?;
        }
        Ok(())
    })
    .await
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditResult {
    pub track_id: i64,
    pub file_name: String,
    pub duration_ms: f64,
}

/// Contrôle d'une clé USB ou d'un dossier (lecture seule).
#[tauri::command]
pub async fn usb_check(state: State<'_, AppState>, path: String, profile: String) -> Result<super::usbcheck::Report, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let dir = std::path::PathBuf::from(&path);
        if !dir.is_dir() {
            return Err(AppError::InvalidSetting("dossier introuvable".into()));
        }
        let task = lib.tasks.start("tasks.usbCheck", None);
        let r = super::usbcheck::check(&dir, &profile, || task.is_cancelled(), |done, total| {
            task.set_total(total);
            task.progress(done);
        });
        task.finish();
        Ok(r)
    })
    .await
}

// =====================================================================
// Séparation des pistes et détection des voix
// =====================================================================

static STEMS_RUNNING: AtomicBool = AtomicBool::new(false);

fn data_dir(lib: &crate::library::Library) -> std::path::PathBuf {
    lib.db_path().parent().map(|p| p.to_path_buf()).unwrap_or_default()
}

#[tauri::command]
pub async fn stems_status(state: State<'_, AppState>) -> Result<super::stems::Status, AppError> {
    let lib = state.library()?.clone();
    Ok(super::stems::status(&data_dir(&lib)))
}

/// Téléchargement du moteur et du modèle (lancé seulement après l'accord de l'utilisateur).
#[tauri::command]
pub async fn stems_install(state: State<'_, AppState>) -> Result<bool, AppError> {
    let lib = state.library()?.clone();
    if STEMS_RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    std::thread::spawn(move || {
        let task = lib.tasks.start("tasks.stemsInstall", None);
        let res = super::stems::install(&data_dir(&lib), || task.is_cancelled(), |done, total| {
            task.set_total(total / 1_000_000);
            task.progress(done / 1_000_000);
        });
        match res {
            Ok(()) => task.finish(),
            Err(e) => task.fail(e),
        }
        STEMS_RUNNING.store(false, Ordering::SeqCst);
        lib.notify_changed(true);
    });
    Ok(true)
}

/// Supprime le moteur de séparation téléchargé (place libérée ; il pourra être retéléchargé).
/// Seul le dossier « stems » des données de l'application est touché, jamais un fichier audio.
#[tauri::command]
pub async fn stems_remove(state: State<'_, AppState>) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    if STEMS_RUNNING.load(Ordering::SeqCst) {
        return Err(AppError::InvalidSetting("stems_busy".into()));
    }
    super::stems::uninstall(&data_dir(&lib))?;
    log::info!("Moteur de séparation supprimé");
    Ok(())
}

/// Séparation d'un morceau : « instrumental », « acapella », « both » ou « all » (4 pistes).
/// Chaque résultat est un nouveau WAV à côté de l'original (annulable).
#[tauri::command]
pub async fn stems_separate(state: State<'_, AppState>, id: i64, kind: String) -> Result<bool, AppError> {
    let lib = state.library()?.clone();
    if !super::stems::status(&data_dir(&lib)).installed {
        return Err(AppError::InvalidSetting("stems_missing".into()));
    }
    if STEMS_RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    std::thread::spawn(move || {
        let task = lib.tasks.start("tasks.stems", None);
        let res = (|| -> Result<(), AppError> {
            let conn = db::open_worker(lib.db_path())?;
            let src = lib.track_path(&conn, id)?.ok_or(AppError::Offline)?;
            // (piste, libellé du fichier)
            let want: Vec<(usize, &str)> = match kind.as_str() {
                "acapella" => vec![(3, "Acapella")],
                "both" => vec![(4, "Instrumental"), (3, "Acapella")],
                "all" => vec![(0, "Drums"), (1, "Bass"), (2, "Other"), (3, "Acapella")],
                _ => vec![(4, "Instrumental")],
            };
            // Pistes écrites d'abord dans le dossier de travail de l'application.
            let work = super::stems::dir(&data_dir(&lib)).join("work");
            std::fs::create_dir_all(&work)?;
            let outs: Vec<std::path::PathBuf> = (0..want.len()).map(|i| work.join(format!("{id}-{i}.wav"))).collect();
            let idx: Vec<usize> = want.iter().map(|w| w.0).collect();
            super::stems::separate(&data_dir(&lib), &src, &idx, &outs, || task.is_cancelled(), |d, t| {
                task.set_total(t);
                task.progress(d);
            })
            .map_err(|e| {
                for p in &outs {
                    let _ = std::fs::remove_file(p);
                }
                AppError::Io(std::io::Error::other(e))
            })?;
            let batch = crate::history::begin_batch(&conn, "history.stems", None)?;
            let mut created = Vec::new();
            for (i, (_, label)) in want.iter().enumerate() {
                let part = outs[i].clone();
                let (d, _) = super::derive::derive(&lib, &conn, id, label, "stems", batch, None, move |_, dst| {
                    // Le fichier temporaire peut être sur un autre disque : copie puis effacement.
                    std::fs::copy(&part, dst).map_err(|e| e.to_string())?;
                    let _ = std::fs::remove_file(&part);
                    Ok(())
                })?;
                created.push(d.track_id);
            }
            crate::history::drop_if_empty(&conn, batch)?;
            lib.notify_created(&created);
            Ok(())
        })();
        match res {
            Ok(()) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        STEMS_RUNNING.store(false, Ordering::SeqCst);
        lib.notify_changed(true);
    });
    Ok(true)
}

/// Seuils de la part de voix : au-dessus « Avec voix », en dessous « Instrumental ».
const VOCALS_YES: f64 = 0.12;
const VOCALS_NO: f64 = 0.04;

/// Paroles : textes de l'interface pour le commentaire (« Paroles », noms des langues).
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsOpts {
    pub word: String,
    pub names: std::collections::HashMap<String, String>,
}

/// Bilan de la recherche des paroles (message de fin).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsReport {
    pub written: Vec<i64>,
    pub instrumental: Vec<i64>,
    pub not_found: Vec<i64>,
    /// Recherche interrompue : pas de connexion internet.
    pub offline: bool,
}

/// Paroles enregistrées d'un morceau.
#[tauri::command]
pub async fn lyrics_get(state: State<'_, AppState>, id: i64) -> Result<Option<super::lyrics::Lyrics>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        Ok(rusqlite::OptionalExtension::optional(conn.query_row(
            "SELECT found, instrumental, language, text, searched_at FROM lyrics WHERE track_id = ?1",
            [id],
            |r| {
                Ok(super::lyrics::Lyrics {
                    found: r.get(0)?,
                    instrumental: r.get(1)?,
                    language: r.get(2)?,
                    text: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    searched_at: r.get(4)?,
                })
            },
        ))?)
    })
    .await
}

/// Après une écriture de tags (son inchangé) : les analyses du morceau restent valables.
fn keep_analyses(conn: &rusqlite::Connection, id: i64) -> Result<(), AppError> {
    for table in ["structure", "analysis", "vocals"] {
        conn.execute(
            &format!("UPDATE {table} SET size = (SELECT size FROM tracks WHERE id = ?1), mtime = (SELECT mtime FROM tracks WHERE id = ?1) WHERE track_id = ?1"),
            [id],
        )?;
    }
    Ok(())
}

/// Recherche en ligne des paroles de la sélection (base LRCLIB) : gardées en base, ajoutées
/// au commentaire du fichier (l'ancien commentaire est gardé devant ; annulable). Bilan par
/// l'évènement `lyrics:report`.
#[tauri::command]
pub async fn lyrics_search(state: State<'_, AppState>, ids: Vec<i64>, opts: LyricsOpts) -> Result<bool, AppError> {
    let lib = state.library()?.clone();
    let online = state.online()?.clone();
    if LYRICS_RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    std::thread::spawn(move || {
        // Ancien modèle de transcription (versions 0.9.8–0.9.9) : plus utilisé, effacé.
        let _ = std::fs::remove_dir_all(data_dir(&lib).join("lyrics"));
        let task = lib.tasks.start("tasks.lyrics", None);
        task.set_total(ids.len() as u64);
        let mut report = LyricsReport { written: vec![], instrumental: vec![], not_found: vec![], offline: false };
        let res = (|| -> Result<(), AppError> {
            let conn = db::open_worker(lib.db_path())?;
            let batch = crate::history::begin_batch(&conn, "history.lyrics", None)?;
            for (i, id) in ids.iter().enumerate() {
                if task.is_cancelled() {
                    break;
                }
                let row: Option<(Option<String>, Option<String>)> =
                    rusqlite::OptionalExtension::optional(conn.query_row("SELECT main_artist, title FROM tracks WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))))?;
                let (artist, title) = row.unwrap_or((None, None));
                let found = match super::lyrics::search(&online.http, artist.as_deref().unwrap_or(""), title.as_deref().unwrap_or("")) {
                    Ok(f) => f,
                    Err(crate::online::http::NetError::Offline) => {
                        report.offline = true;
                        break;
                    }
                    Err(e) => {
                        log::info!("Paroles introuvables ({id}) : {e}");
                        None
                    }
                };
                let language = found.as_ref().and_then(|f| super::lyrics::detect_language(&f.text));
                conn.execute(
                    "INSERT INTO lyrics (track_id, found, instrumental, language, text, source, searched_at) VALUES (?1, ?2, ?3, ?4, ?5, 'lrclib', unixepoch())
                     ON CONFLICT(track_id) DO UPDATE SET found = excluded.found, instrumental = excluded.instrumental, language = excluded.language,
                       text = excluded.text, source = excluded.source, searched_at = excluded.searched_at",
                    rusqlite::params![id, found.as_ref().map(|f| !f.instrumental).unwrap_or(false), found.as_ref().map(|f| f.instrumental).unwrap_or(false), language, found.as_ref().map(|f| f.text.clone())],
                )?;
                match found {
                    Some(f) if f.instrumental => report.instrumental.push(*id),
                    Some(f) => {
                        let path = lib.track_path(&conn, *id)?;
                        let old = path.as_deref().and_then(|p| crate::tags::write::read_comment(p).ok().flatten());
                        let label = language.and_then(|c| opts.names.get(c).cloned()).unwrap_or_default();
                        let text = super::lyrics::comment_with(old.as_deref(), &opts.word, &label, &super::lyrics::one_line(&f.text));
                        let changes = crate::tags::write::Changes { comment: Some(Some(text)), ..Default::default() };
                        let r = lib.edit_each_in(&conn, vec![(*id, changes)], crate::library::edit::Source::Automatic, batch, None)?;
                        if r.ok > 0 {
                            keep_analyses(&conn, *id)?;
                        }
                        // Paroles gardées et visibles dans le détail même si le fichier n'a pas pu être écrit.
                        report.written.push(*id);
                    }
                    None => report.not_found.push(*id),
                }
                task.progress(i as u64 + 1);
                if i % 5 == 4 {
                    lib.notify_changed(false);
                }
            }
            crate::history::drop_if_empty(&conn, batch)?;
            Ok(())
        })();
        match res {
            Ok(()) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        LYRICS_RUNNING.store(false, Ordering::SeqCst);
        lib.notify_changed(true);
        lib.emit("lyrics:report", &report);
    });
    Ok(true)
}

static LYRICS_RUNNING: AtomicBool = AtomicBool::new(false);

/// Détection des voix sur la sélection : étiquettes « Avec voix » / « Instrumental ».
#[tauri::command]
pub async fn vocals_detect(state: State<'_, AppState>, ids: Vec<i64>, yes_tag: String, no_tag: String) -> Result<bool, AppError> {
    let lib = state.library()?.clone();
    if !super::stems::status(&data_dir(&lib)).installed {
        return Err(AppError::InvalidSetting("stems_missing".into()));
    }
    if STEMS_RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(false);
    }
    std::thread::spawn(move || {
        let task = lib.tasks.start("tasks.vocals", None);
        task.set_total(ids.len() as u64);
        let res = (|| -> Result<(), AppError> {
            let conn = db::open_worker(lib.db_path())?;
            let yes = crate::djtools::tag_create(&conn, &yes_tag, "blue")?;
            let no = crate::djtools::tag_create(&conn, &no_tag, "gray")?;
            for (i, id) in ids.iter().enumerate() {
                if task.is_cancelled() {
                    break;
                }
                let row: Option<(i64, i64)> = rusqlite::OptionalExtension::optional(conn.query_row("SELECT size, mtime FROM tracks WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))))?;
                if let (Some((size, mtime)), Ok(Some(p))) = (row, lib.track_path(&conn, *id)) {
                    match super::stems::vocal_ratio(&data_dir(&lib), &p) {
                        Ok(ratio) => {
                            conn.execute(
                                "INSERT INTO vocals (track_id, size, mtime, ratio) VALUES (?1, ?2, ?3, ?4)
                                 ON CONFLICT(track_id) DO UPDATE SET size = excluded.size, mtime = excluded.mtime, ratio = excluded.ratio, analyzed_at = unixepoch()",
                                rusqlite::params![id, size, mtime, ratio],
                            )?;
                            crate::djtools::tag_apply(&conn, yes, &[*id], ratio >= VOCALS_YES)?;
                            crate::djtools::tag_apply(&conn, no, &[*id], ratio <= VOCALS_NO)?;
                        }
                        Err(e) => log::info!("Détection des voix impossible ({id}) : {e}"),
                    }
                }
                task.progress(i as u64 + 1);
                if i % 5 == 4 {
                    lib.notify_changed(false);
                }
            }
            Ok(())
        })();
        match res {
            Ok(()) => task.finish(),
            Err(e) => task.fail(e.to_string()),
        }
        STEMS_RUNNING.store(false, Ordering::SeqCst);
        lib.notify_changed(true);
    });
    Ok(true)
}

/// DJ edit : l'arrangement est écrit dans un nouveau WAV « … (DJ Edit).wav » (annulable),
/// puis sélectionné dans la bibliothèque.
#[tauri::command]
pub async fn djedit_export(state: State<'_, AppState>, id: i64, arr: super::arrange::Arrangement) -> Result<EditResult, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let task = lib.tasks.start("tasks.djedit", None);
        let batch = crate::history::begin_batch(&conn, "history.djedit", None)?;
        let res = super::derive::derive(&lib, &conn, id, "DJ Edit", "djedit", batch, arr.bpm, |src, tmp| {
            let stems = stems_for(&lib, src, &arr.clips).map_err(|e| e.to_string())?;
            super::arrange::render_file(src, &stems, &arr, tmp)
        });
        crate::history::drop_if_empty(&conn, batch)?;
        task.finish();
        match &res {
            Ok((d, _)) => lib.notify_created(&[d.track_id]),
            Err(_) => lib.notify_changed(true),
        }
        let (d, ms) = res.map_err(|e| match e {
            AppError::Io(io) if ["court", "stems_missing"].contains(&io.to_string().as_str()) => AppError::InvalidSetting(io.to_string()),
            other => other,
        })?;
        Ok(EditResult { track_id: d.track_id, file_name: d.file_name, duration_ms: ms })
    })
    .await
}

/// Passages (ms) des extraits qui utilisent une piste séparée.
fn stem_ranges(clips: &[super::arrange::Clip]) -> Vec<(f64, f64)> {
    clips.iter().filter(|c| c.source != super::arrange::Source::Full && !c.muted).map(|c| (c.start_ms, c.end_ms)).collect()
}

/// Pistes séparées nécessaires à ces extraits (calculées si besoin, sur ces passages seulement).
fn stems_for(lib: &crate::library::Library, src: &std::path::Path, clips: &[super::arrange::Clip]) -> Result<super::arrange::Stems, AppError> {
    let ranges = stem_ranges(clips);
    if ranges.is_empty() {
        return Ok(super::stems::cached_stems(src).unwrap_or_default());
    }
    if !super::stems::status(&data_dir(lib)).installed {
        return Err(AppError::InvalidSetting("stems_missing".into()));
    }
    super::stems::ensure_ranges(&data_dir(lib), src, &ranges, &|| false, &|_, _| {}).map_err(AppError::InvalidSetting)
}

/// Forme d'onde détaillée en 3 bandes (graves, médiums, aigus) pour le DJ edit.
#[tauri::command]
pub async fn djedit_waveform(state: State<'_, AppState>, id: i64) -> Result<Option<Vec<u8>>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let Some(path) = lib.track_path(&conn, id)? else { return Ok(None) };
        Ok(crate::audio::waveform::compute_bands(&path).map_err(|e| log::warn!("Forme d'onde en bandes impossible : {e}")).ok())
    })
    .await
}

fn edit_label(conn: &rusqlite::Connection, id: i64, key: &str) -> crate::audio::player::External {
    crate::audio::player::External {
        key: format!("{key}:{id}"),
        title: short_title(conn, id),
        version: None,
        artists: vec![],
        cover_url: None,
        service: key.into(),
    }
}

/// Écoute en boucle, jusqu'à l'arrêt, d'un extrait (une répétition, raccord compris).
/// Renvoie la longueur de la boucle (ms).
#[tauri::command]
pub async fn djedit_clip_loop(state: State<'_, AppState>, id: i64, clip: super::arrange::Clip) -> Result<f64, AppError> {
    let lib = state.library()?.clone();
    let player = state.player.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let src = lib.track_path(&conn, id)?.ok_or(AppError::Offline)?;
        let stems = stems_for(&lib, &src, std::slice::from_ref(&clip))?;
        let (audio, rate, ch) = super::arrange::clip_loop(&src, &stems, &clip).map_err(AppError::InvalidSetting)?;
        player.load_loop(audio, rate, ch, edit_label(&conn, id, "djeditLoop"));
        Ok(clip.end_ms - clip.start_ms)
    })
    .await
}

static PREVIEW_N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Écoute de l'arrangement à partir de `from_ms` (2 minutes au plus, calculées dans le dossier
/// de travail). Renvoie la durée jouée (ms).
#[tauri::command]
pub async fn djedit_play(state: State<'_, AppState>, id: i64, arr: super::arrange::Arrangement, from_ms: f64) -> Result<f64, AppError> {
    let lib = state.library()?.clone();
    let player = state.player.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let src = lib.track_path(&conn, id)?.ok_or(AppError::Offline)?;
        let stems = stems_for(&lib, &src, &arr.clips)?;
        let work = super::stems::dir(&data_dir(&lib)).join("work");
        std::fs::create_dir_all(&work)?;
        if let Ok(rd) = std::fs::read_dir(&work) {
            for e in rd.flatten() {
                if e.file_name().to_string_lossy().starts_with("djedit-apercu-") {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        let n = PREVIEW_N.fetch_add(1, Ordering::SeqCst);
        let out = work.join(format!("djedit-apercu-{n}.wav"));
        let (rate, ch) = {
            let d = crate::audio::decode::Decoder::open(&src).map_err(AppError::InvalidSetting)?;
            (d.sample_rate, d.channels.max(1))
        };
        let mut w = crate::remaster::engine::Wav24::create(&out, rate, ch)?;
        let (_, _, frames) = super::arrange::render(&src, &stems, &arr, from_ms, Some(from_ms + 120_000.0), |b| w.write(b).map_err(|e| e.to_string()))
            .map_err(AppError::InvalidSetting)?;
        w.finish()?;
        let ms = frames as f64 * 1000.0 / rate as f64;
        player.load_external_file(out, ms as u64, edit_label(&conn, id, "djeditPreview"));
        Ok(ms)
    })
    .await
}

/// Progression de la séparation d'un passage (fenêtre du DJ edit).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StemsProgress {
    pub id: i64,
    pub done: u64,
    pub total: u64,
}

/// Sépare en tâche de fond les passages `ranges` (ms) du morceau (les 4 pistes à la fois,
/// seulement là). Renvoie le nombre de fenêtres à calculer (0 : déjà prêt). L'interface suit
/// `stems:progress`, puis `stems:ready` ou `stems:failed` (identifiant du morceau).
#[tauri::command]
pub async fn djedit_stems_prepare(state: State<'_, AppState>, id: i64, ranges: Vec<(f64, f64)>) -> Result<u64, AppError> {
    let lib = state.library()?.clone();
    if !super::stems::status(&data_dir(&lib)).installed {
        return Err(AppError::InvalidSetting("stems_missing".into()));
    }
    let src = {
        let conn = db::open_worker(lib.db_path())?;
        lib.track_path(&conn, id)?.ok_or(AppError::Offline)?
    };
    // Estimation : morceau déjà ouvert → fenêtres manquantes ; sinon, à compter pendant le calcul.
    let missing = super::stems::missing_windows(&src, &ranges);
    if missing == Some(0) {
        lib.emit("stems:ready", id);
        return Ok(0);
    }
    std::thread::spawn(move || {
        let dd = data_dir(&lib);
        super::stems::clean_work(&dd);
        let task = lib.tasks.start("tasks.stemsCache", None);
        let res = super::stems::ensure_ranges(&dd, &src, &ranges, &|| task.is_cancelled(), &|d, t| {
            task.set_total(t);
            task.progress(d);
            lib.emit("stems:progress", StemsProgress { id, done: d, total: t });
        });
        match res {
            Ok(_) => {
                task.finish();
                lib.emit("stems:ready", id);
            }
            Err(e) => {
                task.fail(e.clone());
                lib.emit("stems:failed", id);
            }
        }
    });
    Ok(missing.unwrap_or(1) as u64)
}

/// Efface les pistes préparées (fenêtre du DJ edit fermée).
#[tauri::command]
pub async fn djedit_stems_release(state: State<'_, AppState>, id: i64) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        if let Some(src) = lib.track_path(&conn, id)? {
            super::stems::release_stems(&src);
        }
        Ok(())
    })
    .await
}

// ---------- Suppression du silence ----------

/// Silences du morceau et coupe prévue (seuil en dBFS).
#[tauri::command]
pub async fn silence_detect(state: State<'_, AppState>, id: i64, threshold_db: Option<f64>) -> Result<super::silence::Detection, AppError> {
    let lib = state.library()?.clone();
    blocking(move || super::silence::detect(&lib, &db::open_worker(lib.db_path())?, id, threshold_db.unwrap_or(super::silence::DEFAULT_THRESHOLD_DB))).await
}

/// Dernier aperçu « après » fabriqué : (morceau, seuil) → fichier.
static SILENCE_PREVIEW: std::sync::Mutex<Option<(i64, i64, std::path::PathBuf)>> = std::sync::Mutex::new(None);

/// Écoute « avant » (l'original) ou « après » (aperçu coupé) à partir de `from_ms`.
#[tauri::command]
pub async fn silence_listen(state: State<'_, AppState>, id: i64, threshold_db: Option<f64>, after: bool, from_ms: f64) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    let player = state.player.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let thr = threshold_db.unwrap_or(super::silence::DEFAULT_THRESHOLD_DB);
        let path = if after {
            let key = (id, (thr * 10.0).round() as i64);
            let cached = SILENCE_PREVIEW.lock().ok().and_then(|g| g.clone()).filter(|(i, t, p)| (*i, *t) == key && p.exists()).map(|(_, _, p)| p);
            match cached {
                Some(p) => p,
                None => {
                    let p = super::silence::preview(&lib, &conn, id, thr, &data_dir(&lib).join("silence-apercu"))?;
                    if let Ok(mut g) = SILENCE_PREVIEW.lock() {
                        *g = Some((key.0, key.1, p.clone()));
                    }
                    p
                }
            }
        } else {
            lib.track_path(&conn, id)?.ok_or(AppError::Offline)?
        };
        let ms = crate::tags::read::read_file(&path, &[]).map(|i| i.duration_ms).unwrap_or(0);
        player.load_external_file(path, ms, edit_label(&conn, id, if after { "silenceAfter" } else { "silenceBefore" }));
        if from_ms > 0.0 {
            player.seek(from_ms.min(ms as f64) as u64);
        }
        Ok(())
    })
    .await
}

/// Retire le silence (voir `silence::apply`).
#[tauri::command]
pub async fn silence_apply(state: State<'_, AppState>, id: i64, threshold_db: Option<f64>, keep_original: bool, label: String) -> Result<super::silence::Applied, AppError> {
    let lib = state.library()?.clone();
    let player = state.player.clone();
    blocking(move || {
        // Le fichier ne doit pas être en lecture pendant qu'il est remplacé.
        player.stop();
        let conn = db::open_worker(lib.db_path())?;
        let r = super::silence::apply(&lib, &conn, id, threshold_db.unwrap_or(super::silence::DEFAULT_THRESHOLD_DB), keep_original, &label)?;
        if let Ok(mut g) = SILENCE_PREVIEW.lock() {
            *g = None;
        }
        Ok(r)
    })
    .await
}

// ---------- Structure modifiée à la main ----------

#[tauri::command]
pub async fn structure_save(state: State<'_, AppState>, id: i64, structure: structure::Structure) -> Result<structure::Structure, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let s = structure::save_edited(&db::open_worker(lib.db_path())?, id, structure)?;
        lib.notify_changed(false);
        Ok(s)
    })
    .await
}

/// Retour à l'analyse automatique : la structure modifiée est oubliée, puis le morceau est
/// analysé de nouveau.
#[tauri::command]
pub async fn structure_reset(state: State<'_, AppState>, id: i64) -> Result<structure::Structure, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        structure::forget(&conn, id)?;
        let s = structure::ensure(&lib, &conn, id)?;
        lib.notify_changed(false);
        Ok(s)
    })
    .await
}
