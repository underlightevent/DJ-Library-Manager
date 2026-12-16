//! Bibliothèque : dossiers racines, disques, indexation en tâche de fond,
//! surveillance des changements faits en dehors de l'application.

pub mod archives;
pub mod artist_repair;
pub mod edit;
pub mod genres;
pub mod cloud;
pub mod folders;
pub mod index;
pub mod matching;
pub mod natural;
pub mod plimport;
pub mod universal;
pub mod quarantine;
pub mod refs;
pub mod query;
pub mod volumes;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use notify::{RecursiveMode, Watcher};
use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::db;
use crate::error::AppError;
use crate::tags::is_audio_path;
use crate::tasks::Tasks;
use index::RootRow;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeStatus {
    pub id: i64,
    pub label: String,
    pub online: bool,
    pub mount: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RootInfo {
    pub id: i64,
    pub volume_id: i64,
    pub volume_label: String,
    pub rel_path: String,
    pub path: Option<String>,
    pub online: bool,
    pub kind: String,
    pub track_count: i64,
    /// Service cloud du dossier (« onedrive », « gdrive »…), absent pour un dossier local.
    pub cloud: Option<String>,
}

pub struct Library {
    db_path: PathBuf,
    pub(crate) mounts: RwLock<HashMap<i64, PathBuf>>,
    pub tasks: Arc<Tasks>,
    app: Option<AppHandle>,
    watcher: Mutex<Option<notify::RecommendedWatcher>>,
    scan_lock: Mutex<()>,
    hashing: AtomicBool,
    waving: AtomicBool,
    /// Calculs de fond (empreintes, formes d'onde) arrêtés par « Annuler » : ils ne repartent
    /// pas tout seuls avant une action de l'utilisateur (réindexation, ajout de dossier) ou le
    /// prochain démarrage.
    background_paused: AtomicBool,
    last_changed_emit: AtomicU64,
    started: Instant,
    /// Dernière synchronisation de la bibliothèque partagée.
    pub(crate) sync_status: Mutex<cloud::SyncStatus>,
    sync_lock: Mutex<()>,
}

impl Library {
    pub fn new(db_path: PathBuf, tasks: Arc<Tasks>, app: Option<AppHandle>) -> Arc<Self> {
        Arc::new(Library {
            db_path,
            mounts: RwLock::new(HashMap::new()),
            tasks,
            app,
            watcher: Mutex::new(None),
            scan_lock: Mutex::new(()),
            hashing: AtomicBool::new(false),
            waving: AtomicBool::new(false),
            background_paused: AtomicBool::new(false),
            last_changed_emit: AtomicU64::new(0),
            started: Instant::now(),
            sync_status: Mutex::new(cloud::SyncStatus::default()),
            sync_lock: Mutex::new(()),
        })
    }

    fn conn(&self) -> Result<Connection, AppError> {
        db::open_worker(&self.db_path)
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    pub fn mounts(&self) -> HashMap<i64, PathBuf> {
        self.mounts.read().map(|m| m.clone()).unwrap_or_default()
    }

    pub(crate) fn emit<S: Serialize + Clone>(&self, event: &str, payload: S) {
        if let Some(app) = &self.app {
            let _ = app.emit(event, payload);
        }
    }

    /// Nouveaux morceaux fabriqués (DJ edit, séparation, Remaster) : l'interface les sélectionne.
    pub fn notify_created(&self, ids: &[i64]) {
        self.notify_changed(true);
        self.emit("tracks:created", ids.to_vec());
    }

    /// Prévient l'interface que la liste des morceaux a changé (au plus ~3 fois par seconde).
    pub fn notify_changed(&self, force: bool) {
        let now = self.started.elapsed().as_millis() as u64;
        let last = self.last_changed_emit.load(Ordering::Relaxed);
        if force || now.saturating_sub(last) > 350 {
            self.last_changed_emit.store(now, Ordering::Relaxed);
            self.emit("library:changed", ());
        }
    }

    /// Met à jour la table des disques branchés. Renvoie les volumes qui viennent d'apparaître.
    pub fn refresh_mounts(&self) -> Result<Vec<i64>, AppError> {
        let conn = self.conn()?;
        let mounted = volumes::mounted();
        let mut stmt = conn.prepare("SELECT id, uid FROM volumes")?;
        let known: Vec<(i64, String)> =
            stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let mut next: HashMap<i64, PathBuf> = HashMap::new();
        for (id, uid) in &known {
            if let Some(m) = mounted.iter().find(|m| &m.uid == uid) {
                next.insert(*id, m.mount.clone());
                conn.execute(
                    "UPDATE volumes SET label = ?2, last_mount = ?3 WHERE id = ?1",
                    params![id, m.label, m.mount.to_string_lossy()],
                )?;
            }
        }
        let previous = self.mounts();
        let appeared: Vec<i64> = next.keys().filter(|k| previous.get(k) != next.get(k)).copied().collect();
        let changed = previous != next;
        if let Ok(mut m) = self.mounts.write() {
            *m = next;
        }
        if changed {
            log::info!("Disques : {} en ligne", self.mounts().len());
            if let Ok(v) = self.volumes() {
                self.emit("library:volumes", v);
            }
            self.notify_changed(true);
        }
        Ok(appeared)
    }

    pub fn volumes(&self) -> Result<Vec<VolumeStatus>, AppError> {
        let conn = self.conn()?;
        let mounts = self.mounts();
        let mut stmt = conn.prepare("SELECT id, label FROM volumes ORDER BY id")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .map(|(id, label)| VolumeStatus {
                id,
                label,
                online: mounts.contains_key(&id),
                mount: mounts.get(&id).map(|m| m.to_string_lossy().into_owned()),
            })
            .collect())
    }

    pub fn roots(&self) -> Result<Vec<RootInfo>, AppError> {
        let conn = self.conn()?;
        let mounts = self.mounts();
        let mut stmt = conn.prepare(
            "SELECT r.id, r.volume_id, v.label, r.rel_path, r.kind,
                    (SELECT count(*) FROM tracks t WHERE t.root_id = r.id AND t.status NOT IN ('missing', 'quarantined')), r.cloud
             FROM roots r JOIN volumes v ON v.id = r.volume_id ORDER BY r.id",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let volume_id: i64 = r.get(1)?;
                let rel: String = r.get(3)?;
                let mount = mounts.get(&volume_id);
                Ok(RootInfo {
                    id: r.get(0)?,
                    volume_id,
                    volume_label: r.get(2)?,
                    path: mount.map(|m| volumes::join_rel(m, &rel).to_string_lossy().into_owned()),
                    online: mount.is_some(),
                    rel_path: rel,
                    kind: r.get(4)?,
                    track_count: r.get(5)?,
                    cloud: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Ajoute un dossier racine et lance son indexation.
    pub fn add_root(self: &Arc<Self>, path: &Path, kind: &str) -> Result<i64, AppError> {
        if !path.is_dir() {
            return Err(AppError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, "ce n'est pas un dossier")));
        }
        let (vol, rel) = volumes::locate(path)?;
        let conn = self.conn()?;
        let vol_id = index::upsert_volume(&conn, &vol)?;
        // Un dossier déjà couvert par une racine existante n'est pas ajouté deux fois.
        for r in index::roots(&conn)? {
            if r.volume_id == vol_id && (rel == r.rel_path || rel.starts_with(&format!("{}/", r.rel_path)) || r.rel_path.is_empty()) {
                return Ok(r.id);
            }
        }
        let id = index::add_root(&conn, vol_id, &rel, kind)?;
        // Racines déjà présentes à l'intérieur du nouveau dossier : fusionnées dans celui-ci.
        conn.execute(
            "UPDATE tracks SET root_id = ?1 WHERE volume_id = ?2 AND root_id IN
               (SELECT id FROM roots WHERE volume_id = ?2 AND id != ?1 AND substr(rel_path, 1, length(?3)) = ?3)",
            params![id, vol_id, if rel.is_empty() { String::new() } else { format!("{rel}/") }],
        )?;
        conn.execute(
            "DELETE FROM roots WHERE volume_id = ?2 AND id != ?1 AND substr(rel_path, 1, length(?3)) = ?3",
            params![id, vol_id, if rel.is_empty() { String::new() } else { format!("{rel}/") }],
        )?;
        log::info!("Dossier ajouté : {} (volume {})", path.display(), vol.label);
        self.refresh_mounts()?;
        self.resume_background();
        self.spawn_scan(Some(vec![id]));
        self.restart_watcher();
        Ok(id)
    }

    /// Ajoute un dossier cloud (dossier de l'application du service, en mode « fichiers en
    /// ligne seulement ») : marqué comme tel, rattaché à la bibliothèque partagée, indexé sans
    /// téléchargement.
    pub fn add_cloud_root(self: &Arc<Self>, path: &Path, provider: &str) -> Result<i64, AppError> {
        let provider = if cloud::PROVIDERS.contains(&provider) { provider } else { cloud::detect_provider(path) };
        let share = cloud::ensure_share(path)?;
        // Indexation lancée après le marquage (sinon les fichiers en ligne seraient ouverts).
        let (vol, rel) = volumes::locate(path)?;
        let conn = self.conn()?;
        let vol_id = index::upsert_volume(&conn, &vol)?;
        let id = index::add_root(&conn, vol_id, &rel, "library")?;
        conn.execute("UPDATE roots SET cloud = ?2, share_uid = ?3 WHERE id = ?1", params![id, provider, share])?;
        log::info!("Dossier cloud ajouté : {} ({provider})", path.display());
        self.refresh_mounts()?;
        self.resume_background();
        self.spawn_scan(Some(vec![id]));
        self.restart_watcher();
        let me = self.clone();
        std::thread::spawn(move || me.sync_shared());
        Ok(id)
    }

    /// Synchronise la bibliothèque partagée (dossiers cloud) : reprend ce que les autres
    /// ordinateurs ont partagé, puis écrit ce que celui-ci partage.
    pub fn sync_shared(self: &Arc<Self>) -> cloud::SyncStatus {
        let _g = self.sync_lock.lock();
        let res = self.conn().and_then(|mut c| cloud::sync_once(&mut c, &self.mounts()));
        let st = match res {
            Ok(st) => st,
            Err(e) => {
                log::warn!("Bibliothèque partagée : {e}");
                cloud::SyncStatus { error: Some(e.to_string()), last_sync: cloud::now(), ..Default::default() }
            }
        };
        let changed = st.merged != cloud::Merged::default();
        if let Ok(mut s) = self.sync_status.lock() {
            *s = st.clone();
        }
        if changed {
            log::info!("Bibliothèque partagée : repris {:?}", st.merged);
            self.notify_changed(true);
        }
        if st.merged.settings > 0 {
            self.emit("settings:changed", ());
        }
        self.emit("shared:status", &st);
        st
    }

    /// Synchronisation régulière (toutes les minutes) tant qu'il y a des dossiers cloud.
    pub fn start_shared_sync(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || loop {
            let has_cloud = me.conn().and_then(|c| Ok(c.query_row("SELECT COUNT(*) FROM roots WHERE cloud IS NOT NULL", [], |r| r.get::<_, i64>(0))?)).unwrap_or(0) > 0;
            if has_cloud {
                me.sync_shared();
            }
            std::thread::sleep(Duration::from_secs(60));
        });
    }

    /// Retire un dossier de la bibliothèque (les fichiers ne sont pas touchés).
    pub fn remove_root(self: &Arc<Self>, id: i64) -> Result<(), AppError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        // Les fichiers en quarantaine gardent leur fiche (ils restent restaurables) ; les playlists et
        // étiquettes des autres sont retenues, pour le cas où le dossier reviendrait (0.9.46).
        refs::remember_root(&tx, id)?;
        tx.execute("DELETE FROM tracks WHERE root_id = ?1 AND status != 'quarantined'", [id])?;
        tx.execute("DELETE FROM roots WHERE id = ?1", [id])?;
        tx.commit()?;
        self.restart_watcher();
        self.notify_changed(true);
        Ok(())
    }

    /// Action de l'utilisateur (réindexer, ajouter un dossier, activer une option) : les calculs
    /// de fond arrêtés par « Annuler » peuvent reprendre.
    pub fn resume_background(&self) {
        self.background_paused.store(false, Ordering::SeqCst);
    }

    /// Indexation en tâche de fond (toutes les racines en ligne si `root_ids` vaut None).
    pub fn spawn_scan(self: &Arc<Self>, root_ids: Option<Vec<i64>>) {
        let me = self.clone();
        std::thread::spawn(move || {
            let _guard = me.scan_lock.lock();
            let task = me.tasks.start("tasks.scan", None);
            let mut stopped = false;
            let result = (|| -> Result<(), AppError> {
                let mut conn = me.conn()?;
                let exceptions = index::artist_exceptions(&conn)?;
                let mounts = me.mounts();
                let roots: Vec<RootRow> = index::roots(&conn)?
                    .into_iter()
                    .filter(|r| root_ids.as_ref().map(|ids| ids.contains(&r.id)).unwrap_or(true))
                    .collect();
                for root in roots {
                    if task.is_cancelled() {
                        stopped = true;
                        break;
                    }
                    let Some(mount) = mounts.get(&root.volume_id) else { continue };
                    task.detail(volumes::join_rel(mount, &root.rel_path).to_string_lossy().into_owned());
                    // Dossier d'arrivée : les archives ZIP (Bandcamp…) sont ouvertes avant l'indexation.
                    me.open_inbox_zips(&conn, root.id, &volumes::join_rel(mount, &root.rel_path), None);
                    let notify = || me.notify_changed(false);
                    match index::scan_root(&mut conn, &root, mount, &exceptions, Some(&task), &notify) {
                        Ok(stats) => log::info!("Indexation de la racine {} : {:?}", root.id, stats),
                        Err(e) => log::warn!("Indexation de la racine {} impossible : {e}", root.id),
                    }
                }
                Ok(())
            })();
            me.notify_changed(true);
            let stopped = stopped || task.is_cancelled();
            match result {
                Ok(()) => task.finish(),
                Err(e) => task.fail(e.to_string()),
            }
            if stopped {
                // Annulé : la suite (empreintes, formes d'onde) ne démarre pas d'elle-même.
                me.background_paused.store(true, Ordering::SeqCst);
                return;
            }
            me.spawn_hash();
        });
    }

    /// Calcul des hash audio manquants, en tâche de fond, un fichier à la fois
    /// (pour ne pas saturer un disque USB).
    pub fn spawn_hash(self: &Arc<Self>) {
        if self.background_paused.load(Ordering::SeqCst) || self.hashing.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let running = crate::util::Release(&me.hashing);
            let result = (|| -> Result<(), AppError> {
                let conn = me.conn()?;
                let online: Vec<i64> = me.mounts().keys().copied().collect();
                if online.is_empty() {
                    return Ok(());
                }
                let list = online.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
                let total: i64 = conn.query_row(
                    &format!(
                        "SELECT count(*) FROM tracks WHERE audio_hash IS NULL AND status = 'ok' AND volume_id IN ({list})
                           AND (root_id IS NULL OR root_id NOT IN (SELECT id FROM roots WHERE cloud IS NOT NULL))"
                    ),
                    [],
                    |r| r.get(0),
                )?;
                if total == 0 {
                    return Ok(());
                }
                let task = me.tasks.start("tasks.hash", None);
                task.set_total(total as u64);
                let mut done = 0u64;
                let mut failed: HashSet<i64> = HashSet::new();
                'outer: loop {
                    let mounts = me.mounts();
                    let batch = index::pending_hashes(&conn, &mounts.keys().copied().collect::<Vec<_>>(), 100)?;
                    let batch: Vec<_> = batch.into_iter().filter(|(id, _, _)| !failed.contains(id)).collect();
                    if batch.is_empty() {
                        break;
                    }
                    for (id, vol, rel) in batch {
                        if task.is_cancelled() {
                            break 'outer;
                        }
                        let Some(mount) = mounts.get(&vol) else {
                            failed.insert(id);
                            continue;
                        };
                        let path = volumes::join_rel(mount, &rel);
                        match crate::audio::hash::audio_stream_hash(&path, Some(task.cancel_flag())) {
                            Ok(h) => index::set_hash(&conn, id, Some(&h), None)?,
                            Err(crate::audio::hash::HashError::Cancelled) => break 'outer,
                            Err(e) => {
                                failed.insert(id);
                                if path.exists() {
                                    index::set_hash(&conn, id, None, Some(&e.to_string()))?;
                                }
                            }
                        }
                        done += 1;
                        task.progress(done);
                    }
                }
                if task.is_cancelled() {
                    me.background_paused.store(true, Ordering::SeqCst);
                }
                task.finish();
                Ok(())
            })();
            if let Err(e) = result {
                log::warn!("Calcul des hash audio interrompu : {e}");
            }
            drop(running);
            me.notify_changed(true);
            if !me.background_paused.load(Ordering::SeqCst) {
                me.spawn_waveforms();
            }
        });
    }

    /// Option (0.9.40) : formes d'onde calculées dès l'indexation, en tâche de fond, un fichier
    /// à la fois, au lieu d'attendre la première écoute. Les fichiers sont seulement lus.
    pub fn spawn_waveforms(self: &Arc<Self>) {
        let enabled = self.conn().ok().and_then(|c| crate::settings::get(&c, "waveform_on_index").ok().flatten()).as_deref() == Some("true");
        if !enabled || self.background_paused.load(Ordering::SeqCst) || self.waving.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let running = crate::util::Release(&me.waving);
            let result = (|| -> Result<(), AppError> {
                let conn = me.conn()?;
                let mounts = me.mounts();
                if mounts.is_empty() {
                    return Ok(());
                }
                let list = mounts.keys().map(|v| v.to_string()).collect::<Vec<_>>().join(",");
                let pending: Vec<(i64, i64, String)> = {
                    let mut st = conn.prepare(&format!(
                        "SELECT t.id, t.volume_id, t.rel_path FROM tracks t
                         LEFT JOIN waveforms w ON w.track_id = t.id AND w.size = t.size AND w.mtime = t.mtime
                         WHERE w.track_id IS NULL AND t.status = 'ok' AND t.volume_id IN ({list})"
                    ))?;
                    let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
                    rows.collect::<Result<_, _>>()?
                };
                if pending.is_empty() {
                    return Ok(());
                }
                let task = me.tasks.start("tasks.waveforms", None);
                task.set_total(pending.len() as u64);
                for (n, (id, vol, rel)) in pending.into_iter().enumerate() {
                    if task.is_cancelled() {
                        break;
                    }
                    if let Some(mount) = mounts.get(&vol) {
                        let path = volumes::join_rel(mount, &rel);
                        // Fichier cloud « en ligne seulement » : jamais téléchargé pour ça.
                        if !cloud::on_disk(&path) {
                            continue;
                        }
                        match crate::audio::waveform::compute(&path) {
                            Ok(w) => crate::audio::waveform::store(&conn, id, &w)?,
                            Err(e) => log::debug!("Forme d'onde impossible pour {} : {e}", path.display()),
                        }
                    }
                    task.progress(n as u64 + 1);
                }
                if task.is_cancelled() {
                    me.background_paused.store(true, Ordering::SeqCst);
                }
                task.finish();
                Ok(())
            })();
            if let Err(e) = result {
                log::warn!("Calcul des formes d'onde interrompu : {e}");
            }
            drop(running);
        });
    }

    /// Surveille le branchement et le débranchement des disques.
    pub fn start_monitor(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || loop {
            let before: HashSet<i64> = me.mounts().keys().copied().collect();
            match me.refresh_mounts() {
                Ok(appeared) => {
                    let after: HashSet<i64> = me.mounts().keys().copied().collect();
                    if before != after {
                        me.restart_watcher();
                    }
                    if !appeared.is_empty() {
                        let ids: Vec<i64> = me
                            .conn()
                            .and_then(|c| index::roots(&c))
                            .map(|rs| rs.into_iter().filter(|r| appeared.contains(&r.volume_id)).map(|r| r.id).collect())
                            .unwrap_or_default();
                        if !ids.is_empty() {
                            me.spawn_scan(Some(ids));
                        }
                    }
                }
                Err(e) => log::warn!("Détection des disques : {e}"),
            }
            std::thread::sleep(Duration::from_secs(4));
        });
    }

    /// (Re)lance la surveillance des dossiers racines en ligne.
    pub fn restart_watcher(self: &Arc<Self>) {
        let roots = match self.conn().and_then(|c| index::roots(&c)) {
            Ok(r) => r,
            Err(e) => {
                log::warn!("Surveillance : {e}");
                return;
            }
        };
        let mounts = self.mounts();
        let (tx, rx) = mpsc::channel::<PathBuf>();
        let watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(ev) = res {
                // Contenu d'un dossier modifié : le fichier concerné est annoncé à part. Relire tout le
                // dossier à chaque fois ne servait à rien (0.9.46).
                use notify::event::{EventKind, ModifyKind};
                let content = matches!(
                    ev.kind,
                    EventKind::Access(_) | EventKind::Modify(ModifyKind::Any | ModifyKind::Data(_) | ModifyKind::Metadata(_))
                );
                for p in ev.paths {
                    if content && p.is_dir() {
                        continue;
                    }
                    let _ = tx.send(p);
                }
            }
        });
        let mut watcher = match watcher {
            Ok(w) => w,
            Err(e) => {
                log::warn!("Surveillance impossible : {e}");
                return;
            }
        };
        for r in &roots {
            if let Some(m) = mounts.get(&r.volume_id) {
                let dir = volumes::join_rel(m, &r.rel_path);
                if let Err(e) = watcher.watch(&dir, RecursiveMode::Recursive) {
                    log::warn!("Surveillance de {} impossible : {e}", dir.display());
                }
            }
        }
        if let Ok(mut w) = self.watcher.lock() {
            *w = Some(watcher); // l'ancien est arrêté en étant remplacé
        }
        let me = self.clone();
        std::thread::spawn(move || {
            // Regroupe les événements : on attend 1,5 s de calme avant de traiter.
            loop {
                let Ok(first) = rx.recv() else { return };
                let mut paths: HashSet<PathBuf> = HashSet::from([first]);
                while let Ok(p) = rx.recv_timeout(Duration::from_millis(1500)) {
                    paths.insert(p);
                    if paths.len() > 5000 {
                        break;
                    }
                }
                if let Err(e) = me.handle_fs_changes(paths) {
                    log::warn!("Mise à jour après changement de fichiers : {e}");
                }
            }
        });
    }

    /// Ouvre les archives ZIP d'un dossier d'arrivée (`only` : celle-ci seulement).
    fn open_inbox_zips(&self, conn: &Connection, root_id: i64, dir: &Path, only: Option<&Path>) -> usize {
        let kind: Option<String> = conn.query_row("SELECT kind FROM roots WHERE id = ?1", [root_id], |r| r.get(0)).ok();
        if kind.as_deref() != Some("inbox") {
            return 0;
        }
        let zips = match only {
            Some(p) => vec![p.to_path_buf()],
            None => archives::pending_zips(dir),
        };
        let mut n = 0;
        for z in zips {
            match archives::open_zip(&z, &dir.join(archives::OPENED_DIR)) {
                Ok(o) => {
                    n += 1;
                    let name = z.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                    self.emit("inbox:zip-opened", (name, o.audio));
                }
                Err(e) => log::info!("Archive {} pas encore ouverte : {e}", z.display()),
            }
        }
        n
    }

    fn handle_fs_changes(self: &Arc<Self>, paths: HashSet<PathBuf>) -> Result<(), AppError> {
        let conn = self.conn()?;
        let exceptions = index::artist_exceptions(&conn)?;
        let mounts = self.mounts();
        let roots = index::roots(&conn)?;
        let mut rescan: HashSet<i64> = HashSet::new();
        let cloud_roots: HashSet<i64> =
            conn.prepare("SELECT id FROM roots WHERE cloud IS NOT NULL")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for p in paths {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') || p.components().any(|c| c.as_os_str() == index::QUARANTINE_DIR || c.as_os_str() == archives::OPENED_DIR) {
                continue;
            }
            // Racine concernée
            let Some((root, mount)) = roots.iter().find_map(|r| {
                let m = mounts.get(&r.volume_id)?;
                let dir = volumes::join_rel(m, &r.rel_path);
                p.starts_with(&dir).then(|| (r.clone(), m.clone()))
            }) else {
                continue;
            };
            let rel = volumes::to_rel_string(p.strip_prefix(&mount).unwrap_or(&p));
            if p.is_dir() {
                rescan.insert(root.id);
            } else if p.is_file() {
                if archives::is_zip(&p) {
                    let dir = volumes::join_rel(&mount, &root.rel_path);
                    if self.open_inbox_zips(&conn, root.id, &dir, Some(&p)) > 0 {
                        rescan.insert(root.id);
                    }
                } else if is_audio_path(&p) {
                    // Disparu entre-temps : les autres fichiers du lot sont traités quand même.
                    let Ok(meta) = std::fs::metadata(&p) else { continue };
                    let mtime = meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs() as i64)
                        .unwrap_or(0);
                    let online_only = cloud_roots.contains(&root.id) && cloud::is_online_only(&meta);
                    let size = meta.len() as i64;
                    index::relink_moved(&conn, &mount, root.volume_id, root.id, &rel, size, mtime, online_only)?;
                    if online_only {
                        // Fichier cloud pas encore sur l'ordinateur : pas ouvert (il serait téléchargé).
                        let known: bool = conn.query_row(
                            "SELECT EXISTS(SELECT 1 FROM tracks WHERE volume_id = ?1 AND rel_path = ?2 AND size = ?3 AND mtime = ?4 AND status != 'missing')",
                            params![root.volume_id, rel, size, mtime],
                            |r| r.get(0),
                        )?;
                        if !known {
                            index::store_cloud(&conn, root.volume_id, root.id, &rel, size, mtime)?;
                        }
                        continue;
                    }
                    let res = crate::tags::read::read_file(&p, &exceptions);
                    index::store(&conn, root.volume_id, Some(root.id), &rel, meta.len() as i64, mtime, res)?;
                }
            } else {
                // Supprimé ou déplacé : le fichier (ou tout le dossier) est marqué manquant.
                conn.execute(
                    "UPDATE tracks SET status = 'missing' WHERE volume_id = ?1 AND (rel_path = ?2 OR substr(rel_path, 1, length(?3)) = ?3)",
                    params![root.volume_id, rel, format!("{rel}/")],
                )?;
                rescan.insert(root.id); // un renommage fait apparaître le nouveau nom ailleurs
            }
        }
        self.notify_changed(true);
        if !rescan.is_empty() {
            self.spawn_scan(Some(rescan.into_iter().collect()));
        } else {
            self.spawn_hash();
        }
        Ok(())
    }
}
