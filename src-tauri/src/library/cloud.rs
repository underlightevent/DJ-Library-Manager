//! Dossiers cloud et bibliothèque partagée (phase 9).
//!
//! La musique reste dans le cloud, gérée par l'application officielle du service (Google Drive
//! pour ordinateur, OneDrive, Dropbox, iCloud Drive, ou un NAS monté comme un disque) en mode
//! « fichiers en ligne seulement ». L'application voit un dossier ordinaire :
//! - les fichiers « en ligne seulement » ne sont jamais ouverts pour l'indexation (les ouvrir
//!   les ferait télécharger) : leurs informations viennent de la bibliothèque partagée, ou du
//!   nom du fichier en attendant ; le calcul des empreintes audio est sauté ;
//! - l'écoute ouvre le fichier : le service le lit en continu.
//!
//! Bibliothèque partagée : les tags voyagent avec les fichiers. Ce qui n'existe que dans
//! l'application (informations des morceaux pour ne pas les télécharger, étiquettes, playlists
//! et sets, réglages d'enchaînement, analyses, paroles) est écrit par chaque ordinateur dans un
//! fichier à lui (`.djlm/partage-<ordinateur>.json`, dossier caché à la racine du dossier cloud),
//! jamais dans celui d'un autre : aucun conflit d'écriture. Chaque ordinateur lit les fichiers
//! des autres et fusionne (le plus récent l'emporte). Aucun fichier audio n'est modifié par ce
//! mécanisme.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

/// Dossier caché du partage, à la racine d'un dossier cloud (jamais indexé : nom en « . »).
pub const SHARE_DIR: &str = ".djlm";
pub const PROVIDERS: [&str; 6] = ["gdrive", "onedrive", "dropbox", "icloud", "nas", "other"];

/// Service probable d'un dossier, d'après son chemin.
pub fn detect_provider(path: &Path) -> &'static str {
    let s = path.to_string_lossy().to_lowercase().replace('\\', "/");
    if s.contains("onedrive") {
        "onedrive"
    } else if s.contains("dropbox") {
        "dropbox"
    } else if s.contains("google drive") || s.contains("googledrive") || s.contains("/mon drive") || s.contains("/my drive") || s.contains("drive partagés") || s.contains("shared drives") {
        "gdrive"
    } else if s.contains("icloud") || s.contains("mobile documents") {
        "icloud"
    } else if s.starts_with("//") || s.starts_with("/volumes/") && !s.starts_with("/volumes/macintosh") {
        "nas"
    } else {
        "other"
    }
}

/// Attributs Windows d'un fichier « en ligne seulement » (fichiers à la demande) :
/// FILE_ATTRIBUTE_OFFLINE, RECALL_ON_OPEN, RECALL_ON_DATA_ACCESS.
pub const ONLINE_ONLY_ATTRS: u32 = 0x0000_1000 | 0x0004_0000 | 0x0040_0000;

/// Le fichier est-il seulement dans le cloud (l'ouvrir le téléchargerait) ?
#[cfg(windows)]
pub fn is_online_only(meta: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    meta.file_attributes() & ONLINE_ONLY_ATTRS != 0
}

#[cfg(not(windows))]
pub fn is_online_only(meta: &std::fs::Metadata) -> bool {
    // macOS (fichiers « dataless » d'iCloud, OneDrive, Dropbox) : drapeau SF_DATALESS.
    #[cfg(target_os = "macos")]
    {
        use std::os::macos::fs::MetadataExt;
        return meta.st_flags() & 0x4000_0000 != 0;
    }
    #[allow(unreachable_code)]
    {
        let _ = meta;
        false
    }
}

/// Le fichier est sur l'ordinateur : le lire ne provoque aucun téléchargement.
pub fn on_disk(path: &Path) -> bool {
    std::fs::metadata(path).map(|m| !is_online_only(&m)).unwrap_or(true)
}

/// « Libérer de l'espace » (0.9.40) : demande au service cloud de remettre le fichier « en
/// ligne seulement ». Seuls les attributs du fichier changent (Windows : « non épinglé »,
/// comme le menu de l'Explorateur) ; le contenu n'est jamais ouvert ni modifié. Le service
/// retire la copie locale quand il le peut (le fichier reste dans le cloud).
#[cfg(windows)]
pub fn free_up(path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetFileAttributesW, SetFileAttributesW, INVALID_FILE_ATTRIBUTES};
    const PINNED: u32 = 0x0008_0000;
    const UNPINNED: u32 = 0x0010_0000;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // SAFETY : chaîne terminée par un zéro, valide pendant les deux appels.
    let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
    if attrs == INVALID_FILE_ATTRIBUTES {
        return Err(std::io::Error::last_os_error().to_string());
    }
    if attrs & ONLINE_ONLY_ATTRS != 0 {
        return Ok(());
    }
    let ok = unsafe { SetFileAttributesW(wide.as_ptr(), (attrs & !PINNED) | UNPINNED) };
    if ok == 0 {
        return Err(std::io::Error::last_os_error().to_string());
    }
    Ok(())
}

/// macOS : iCloud Drive seulement (commande système « brctl evict »).
#[cfg(not(windows))]
pub fn free_up(path: &Path) -> Result<(), String> {
    let p = path.to_string_lossy();
    if !cfg!(target_os = "macos") || !p.contains("Mobile Documents") {
        return Err("service non pris en charge".into());
    }
    let st = std::process::Command::new("brctl").arg("evict").arg(path).status().map_err(|e| e.to_string())?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("brctl : {st}"))
    }
}

/// Identifiant du dossier partagé (le même sur tous les ordinateurs) : lu dans
/// `.djlm/racine.json`, créé au premier ajout.
pub fn ensure_share(dir: &Path) -> Result<String, AppError> {
    let d = dir.join(SHARE_DIR);
    let f = d.join("racine.json");
    if let Ok(raw) = std::fs::read_to_string(&f) {
        if let Some(uid) = serde_json::from_str::<serde_json::Value>(&raw).ok().and_then(|v| v["uid"].as_str().map(str::to_string)) {
            return Ok(uid);
        }
    }
    std::fs::create_dir_all(&d)?;
    let uid = new_uid();
    let body = serde_json::json!({ "uid": uid, "app": "Noise", "info": "Bibliothèque partagée : ne pas modifier ce dossier." });
    std::fs::write(&f, serde_json::to_vec_pretty(&body).unwrap_or_default())?;
    Ok(uid)
}

pub fn new_uid() -> String {
    use sha2::{Digest, Sha256};
    let seed = format!("{:?}{}{:?}", std::time::SystemTime::now(), std::process::id(), std::thread::current().id());
    Sha256::digest(seed.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect()
}

/// Identifiant de cet ordinateur (créé une fois, gardé dans les réglages).
pub fn computer_uid(conn: &Connection) -> Result<String, AppError> {
    if let Some(v) = conn.query_row("SELECT value FROM settings WHERE key = 'computer_uid'", [], |r| r.get::<_, String>(0)).optional()? {
        return Ok(v);
    }
    let uid = new_uid();
    conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('computer_uid', ?1)", [&uid])?;
    Ok(uid)
}

fn computer_name() -> String {
    std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "ordinateur".into())
}

// =====================================================================
// Contenu partagé
// =====================================================================

/// Morceau désigné par son dossier partagé et son chemin dans ce dossier (« / »).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Key {
    pub share: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TrackInfo {
    pub key: Option<Key>,
    pub size: i64,
    pub mtime: i64,
    pub format: String,
    pub codec: Option<String>,
    pub bitrate: Option<i64>,
    pub sample_rate: Option<i64>,
    pub bit_depth: Option<i64>,
    pub channels: Option<i64>,
    pub duration_ms: Option<i64>,
    pub title: Option<String>,
    pub version: Option<String>,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub year: Option<i64>,
    pub genre: Option<String>,
    pub bpm: Option<f64>,
    pub key_text: Option<String>,
    pub rating: i64,
    pub remixer: Option<String>,
    pub label: Option<String>,
    pub cover_count: i64,
    pub cover_width: Option<i64>,
    pub cover_height: Option<i64>,
    pub locked: Vec<String>,
    pub updated: i64,
    /// Nom latin saisi à la main ou trouvé sur MusicBrainz (lot A2), son origine et sa date.
    pub latin: Option<String>,
    pub latin_source: Option<String>,
    pub latin_at: Option<i64>,
    /// Langues (lot A4) et leur date.
    pub languages: Option<String>,
    pub languages_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SharedTag {
    pub name: String,
    pub color: String,
    pub tracks: Vec<Key>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SharedPlaylist {
    pub uid: String,
    pub name: String,
    pub kind: String,
    pub rules: Option<String>,
    pub updated: i64,
    pub tracks: Vec<Key>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SharedTransition {
    pub uid: String,
    pub a: Option<Key>,
    pub b: Option<Key>,
    pub data: String,
    pub updated: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SharedMix {
    pub playlist: String,
    pub a: Option<Key>,
    pub b: Option<Key>,
    pub opts: String,
}

/// Résultat d'analyse d'un morceau (table, colonnes en JSON), valable pour sa taille et sa date.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SharedAnalysis {
    pub table: String,
    pub key: Option<Key>,
    pub size: i64,
    pub mtime: i64,
    pub data: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Snapshot {
    pub version: u32,
    pub computer: String,
    pub name: String,
    pub written_at: i64,
    pub tracks: Vec<TrackInfo>,
    pub tags: Vec<SharedTag>,
    pub playlists: Vec<SharedPlaylist>,
    pub deleted_playlists: Vec<(String, i64)>,
    pub mixes: Vec<SharedMix>,
    /// Transitions du Studio (lot E).
    pub transitions: Vec<SharedTransition>,
    pub analyses: Vec<SharedAnalysis>,
    /// Réglages partagés : (clé, valeur, date de modification).
    pub settings: Vec<(String, String, i64)>,
}

/// Réglages partagés entre les ordinateurs (les autres restent propres à chaque ordinateur :
/// dossiers, thème, taille de fenêtre…).
pub const SHARED_SETTINGS: [&str; 11] = [
    "shortcuts",
    "dj_software",
    "genre_tree",
    "genre_refused",
    "continuous_fade",
    "continuous_space_lock",
    "continuous_locked",
    "continuous_fallback",
    "continuous_target",
    "continuous_transition",
    "continuous_match_bpm",
];

/// Dossier cloud de la bibliothèque, tel qu'il est sur cet ordinateur.
#[derive(Debug, Clone)]
pub struct CloudRoot {
    pub id: i64,
    pub volume_id: i64,
    pub rel_path: String,
    pub share: String,
    pub dir: PathBuf,
}

pub fn cloud_roots(conn: &Connection, mounts: &HashMap<i64, PathBuf>) -> Result<Vec<CloudRoot>, AppError> {
    let mut st = conn.prepare("SELECT id, volume_id, rel_path, share_uid FROM roots WHERE cloud IS NOT NULL AND share_uid IS NOT NULL")?;
    let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?;
    let mut out = Vec::new();
    for row in rows {
        let (id, volume_id, rel_path, share) = row?;
        if let Some(m) = mounts.get(&volume_id) {
            let dir = super::volumes::join_rel(m, &rel_path);
            out.push(CloudRoot { id, volume_id, rel_path, share, dir });
        }
    }
    Ok(out)
}

/// Clé partagée d'un morceau (s'il est dans un dossier cloud).
fn key_of(roots: &[CloudRoot], volume_id: i64, rel: &str) -> Option<Key> {
    roots.iter().find_map(|r| {
        if r.volume_id != volume_id {
            return None;
        }
        let inner = if r.rel_path.is_empty() { Some(rel) } else { rel.strip_prefix(&format!("{}/", r.rel_path)) };
        inner.map(|p| Key { share: r.share.clone(), path: p.to_string() })
    })
}

/// Morceau local correspondant à une clé partagée.
fn track_of(conn: &Connection, roots: &[CloudRoot], k: &Key) -> Result<Option<i64>, AppError> {
    let Some(r) = roots.iter().find(|r| r.share == k.share) else { return Ok(None) };
    let rel = if r.rel_path.is_empty() { k.path.clone() } else { format!("{}/{}", r.rel_path, k.path) };
    Ok(conn.query_row("SELECT id FROM tracks WHERE volume_id = ?1 AND rel_path = ?2", params![r.volume_id, rel], |r| r.get(0)).optional()?)
}

/// Tous les morceaux des dossiers cloud : id local → clé partagée.
fn cloud_tracks(conn: &Connection, roots: &[CloudRoot]) -> Result<HashMap<i64, Key>, AppError> {
    let mut out = HashMap::new();
    for r in roots {
        let mut st = conn.prepare("SELECT id, rel_path FROM tracks WHERE root_id = ?1 AND status != 'quarantined'")?;
        let rows = st.query_map([r.id], |x| Ok((x.get::<_, i64>(0)?, x.get::<_, String>(1)?)))?;
        for row in rows {
            let (id, rel) = row?;
            if let Some(k) = key_of(roots, r.volume_id, &rel) {
                out.insert(id, k);
            }
        }
    }
    Ok(out)
}

/// Nom latin partagé (manuel ou MusicBrainz) : repris s'il est au moins aussi récent.
fn apply_latin(conn: &Connection, id: i64, t: &TrackInfo) -> Result<(), AppError> {
    if let Some(at) = t.languages_at {
        conn.execute(
            "UPDATE tracks SET languages = ?2, languages_at = ?3 WHERE id = ?1 AND coalesce(languages_at, 0) < ?3",
            params![id, t.languages, at],
        )?;
    }
    if let (Some(latin), Some(src), Some(at)) = (&t.latin, &t.latin_source, t.latin_at) {
        conn.execute(
            "UPDATE tracks SET latin = ?2, latin_source = ?3, latin_at = ?4, latin_dirty = 0
             WHERE id = ?1 AND COALESCE(latin_at, 0) <= ?4 AND ?3 IN ('manual', 'musicbrainz')",
            params![id, latin, src, at],
        )?;
    }
    Ok(())
}

/// Ce que cet ordinateur partage.
pub fn build_snapshot(conn: &Connection, roots: &[CloudRoot]) -> Result<Snapshot, AppError> {
    let keys = cloud_tracks(conn, roots)?;
    let mut snap = Snapshot { version: 1, computer: computer_uid(conn)?, name: computer_name(), written_at: now(), ..Default::default() };
    // Morceaux lus (pas les simples noms de fichiers).
    {
        let mut st = conn.prepare(
            "SELECT id, size, mtime, format, codec, bitrate, sample_rate, bit_depth, channels, duration_ms, title, version, album, year,
                    genre, bpm, musical_key, rating, remixer, label, cover_count, cover_width, cover_height, COALESCE(indexed_at, 0),
                    CASE WHEN latin_source IN ('manual', 'musicbrainz') THEN latin END,
                    CASE WHEN latin_source IN ('manual', 'musicbrainz') THEN latin_source END, latin_at,
                    languages, languages_at
             FROM tracks WHERE status = 'ok'",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                TrackInfo {
                    key: None,
                    size: r.get(1)?,
                    mtime: r.get(2)?,
                    format: r.get(3)?,
                    codec: r.get(4)?,
                    bitrate: r.get(5)?,
                    sample_rate: r.get(6)?,
                    bit_depth: r.get(7)?,
                    channels: r.get(8)?,
                    duration_ms: r.get(9)?,
                    title: r.get(10)?,
                    version: r.get(11)?,
                    album: r.get(12)?,
                    year: r.get(13)?,
                    genre: r.get(14)?,
                    bpm: r.get(15)?,
                    key_text: r.get(16)?,
                    rating: r.get(17)?,
                    remixer: r.get(18)?,
                    label: r.get(19)?,
                    cover_count: r.get(20)?,
                    cover_width: r.get(21)?,
                    cover_height: r.get(22)?,
                    updated: r.get(23)?,
                    latin: r.get(24)?,
                    latin_source: r.get(25)?,
                    latin_at: r.get(26)?,
                    languages: r.get(27)?,
                    languages_at: r.get(28)?,
                    ..Default::default()
                },
            ))
        })?;
        let mut art = conn.prepare("SELECT name FROM track_artists WHERE track_id = ?1 ORDER BY position")?;
        let mut lk = conn.prepare("SELECT field FROM field_state WHERE track_id = ?1 AND locked = 1")?;
        for row in rows {
            let (id, mut t) = row?;
            let Some(k) = keys.get(&id) else { continue };
            t.key = Some(k.clone());
            t.artists = art.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
            t.locked = lk.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
            snap.tracks.push(t);
        }
    }
    // Étiquettes.
    {
        let mut st = conn.prepare("SELECT id, name, color FROM user_tags")?;
        let tags: Vec<(i64, String, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<Result<_, _>>()?;
        let mut m = conn.prepare("SELECT track_id FROM track_user_tags WHERE tag_id = ?1")?;
        for (id, name, color) in tags {
            let tracks: Vec<Key> = m.query_map([id], |r| r.get::<_, i64>(0))?.filter_map(|x| x.ok()).filter_map(|t| keys.get(&t).cloned()).collect();
            snap.tags.push(SharedTag { name, color, tracks });
        }
    }
    // Playlists et sets (morceaux des dossiers cloud seulement), suppressions.
    {
        let mut st = conn.prepare("SELECT id, uid, name, kind, rules, COALESCE(updated_at, created_at) FROM playlists WHERE uid IS NOT NULL")?;
        let pls: Vec<(i64, String, String, String, Option<String>, i64)> =
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)))?.collect::<Result<_, _>>()?;
        let mut items = conn.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position")?;
        let mut uid_of: HashMap<i64, String> = HashMap::new();
        for (id, uid, name, kind, rules, updated) in pls {
            let tracks: Vec<Key> = items.query_map([id], |r| r.get::<_, i64>(0))?.filter_map(|x| x.ok()).filter_map(|t| keys.get(&t).cloned()).collect();
            uid_of.insert(id, uid.clone());
            snap.playlists.push(SharedPlaylist { uid, name, kind, rules, updated, tracks });
        }
        let mut d = conn.prepare("SELECT uid, deleted_at FROM shared_deleted")?;
        snap.deleted_playlists = d.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
        let mut mx = conn.prepare("SELECT playlist_id, a_id, b_id, opts FROM set_mixes")?;
        let mixes: Vec<(i64, i64, i64, String)> = mx.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
        let mut tr = conn.prepare("SELECT uid, a_id, b_id, data, updated_at FROM studio_transitions")?;
        let trs: Vec<(String, i64, i64, String, i64)> = tr.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<_, _>>()?;
        for (uid, a, b, data, updated) in trs {
            if let (Some(ka), Some(kb)) = (keys.get(&a), keys.get(&b)) {
                snap.transitions.push(SharedTransition { uid, a: Some(ka.clone()), b: Some(kb.clone()), data, updated });
            }
        }
        for (p, a, b, opts) in mixes {
            if let (Some(pu), Some(ka), Some(kb)) = (uid_of.get(&p), keys.get(&a), keys.get(&b)) {
                snap.mixes.push(SharedMix { playlist: pu.clone(), a: Some(ka.clone()), b: Some(kb.clone()), opts });
            }
        }
    }
    // Analyses (valables pour la taille et la date du fichier).
    for (table, cols) in ANALYSES {
        let sql = format!("SELECT track_id, size, mtime, {} FROM {table}", cols.join(", "));
        let mut st = conn.prepare(&sql)?;
        let n = cols.len();
        let rows = st.query_map([], |r| {
            let mut data = serde_json::Map::new();
            for (i, c) in cols.iter().enumerate() {
                let v: rusqlite::types::Value = r.get(3 + i)?;
                data.insert(c.to_string(), sql_to_json(v));
            }
            let _ = n;
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, serde_json::Value::Object(data)))
        })?;
        for row in rows {
            let (id, size, mtime, data) = row?;
            if let Some(k) = keys.get(&id) {
                snap.analyses.push(SharedAnalysis { table: table.to_string(), key: Some(k.clone()), size, mtime, data });
            }
        }
    }
    // Réglages partagés.
    for k in SHARED_SETTINGS {
        if let Some((v, at)) = conn.query_row("SELECT value, updated_at FROM settings WHERE key = ?1", [k], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))).optional()? {
            snap.settings.push((k.to_string(), v, at));
        }
    }
    // Paroles (indépendantes du fichier).
    {
        let mut st = conn.prepare("SELECT track_id, found, instrumental, language, text, source, searched_at FROM lyrics")?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                serde_json::json!({
                    "found": r.get::<_, i64>(1)?, "instrumental": r.get::<_, i64>(2)?, "language": r.get::<_, Option<String>>(3)?,
                    "text": r.get::<_, Option<String>>(4)?, "source": r.get::<_, Option<String>>(5)?, "searched_at": r.get::<_, i64>(6)?
                }),
            ))
        })?;
        for row in rows {
            let (id, data) = row?;
            if let Some(k) = keys.get(&id) {
                snap.analyses.push(SharedAnalysis { table: "lyrics".into(), key: Some(k.clone()), size: 0, mtime: 0, data });
            }
        }
    }
    Ok(snap)
}

/// Analyses partagées : table et colonnes (en plus de track_id, size, mtime).
const ANALYSES: [(&str, &[&str]); 4] = [
    ("structure", &["data", "lead_silence_ms", "tail_silence_ms"]),
    ("analysis", &["bpm", "musical_key", "energy"]),
    ("loudness", &["lufs", "peak_db"]),
    ("vocals", &["ratio"]),
];

fn sql_to_json(v: rusqlite::types::Value) -> serde_json::Value {
    use rusqlite::types::Value as V;
    match v {
        V::Null => serde_json::Value::Null,
        V::Integer(i) => i.into(),
        V::Real(f) => serde_json::Number::from_f64(f).map(serde_json::Value::Number).unwrap_or(serde_json::Value::Null),
        V::Text(t) => t.into(),
        V::Blob(_) => serde_json::Value::Null,
    }
}

fn json_to_sql(v: &serde_json::Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as V;
    match v {
        serde_json::Value::Null => V::Null,
        serde_json::Value::Bool(b) => V::Integer(*b as i64),
        serde_json::Value::Number(n) => n.as_i64().map(V::Integer).unwrap_or_else(|| V::Real(n.as_f64().unwrap_or(0.0))),
        serde_json::Value::String(s) => V::Text(s.clone()),
        other => V::Text(other.to_string()),
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Même fichier ? (taille identique, date à 2 s près : certains services arrondissent).
fn same_file(a: (i64, i64), b: (i64, i64)) -> bool {
    a.0 == b.0 && (a.1 - b.1).abs() <= 2
}

/// Ce qui a été repris d'un autre ordinateur.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Merged {
    pub tracks: usize,
    pub tags: usize,
    pub playlists: usize,
    pub analyses: usize,
    pub settings: usize,
}

/// Fusionne ce qu'un autre ordinateur partage. Règles :
/// - morceau : repris s'il n'a pas pu être lu ici (en ligne seulement) ou s'il avait déjà été
///   repris et que la version partagée est plus récente, pour le même fichier (taille, date) ;
/// - étiquettes : ajoutées (jamais retirées) ;
/// - playlists et sets : le plus récent l'emporte ; une suppression plus récente supprime ;
/// - analyses : reprises quand il n'y en a pas ici pour ce fichier.
pub fn merge(conn: &Connection, roots: &[CloudRoot], snap: &Snapshot) -> Result<Merged, AppError> {
    let mut m = Merged::default();
    let mut ids: HashMap<Key, Option<i64>> = HashMap::new();
    let mut id_of = |conn: &Connection, k: &Key| -> Result<Option<i64>, AppError> {
        if let Some(v) = ids.get(k) {
            return Ok(*v);
        }
        let v = track_of(conn, roots, k)?;
        ids.insert(k.clone(), v);
        Ok(v)
    };
    for t in &snap.tracks {
        let Some(k) = &t.key else { continue };
        let Some(id) = id_of(conn, k)? else { continue };
        apply_latin(conn, id, t)?;
        let (size, mtime, status, shared_at): (i64, i64, String, Option<i64>) =
            conn.query_row("SELECT size, mtime, status, shared_at FROM tracks WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
        let fits = same_file((size, mtime), (t.size, t.mtime));
        let take = fits && (status == "cloud" || shared_at.map(|s| t.updated > s).unwrap_or(false));
        if !take {
            continue;
        }
        let main = t.artists.first().cloned();
        let artists = if t.artists.is_empty() { None } else { Some(t.artists.join(", ")) };
        conn.execute(
            "UPDATE tracks SET format = ?2, codec = ?3, bitrate = ?4, sample_rate = ?5, bit_depth = ?6, channels = ?7, duration_ms = ?8,
                title = ?9, version = ?10, artists = ?11, main_artist = ?12, album = ?13, year = ?14, genre = ?15, bpm = ?16,
                musical_key = ?17, rating = ?18, remixer = ?19, label = ?20, cover_count = ?21, cover_width = ?22, cover_height = ?23,
                status = 'ok', error = NULL, indexed_at = ?24, shared_at = ?24
             WHERE id = ?1",
            params![
                id, t.format, t.codec, t.bitrate, t.sample_rate, t.bit_depth, t.channels, t.duration_ms, t.title, t.version, artists, main,
                t.album, t.year, t.genre, t.bpm, t.key_text, t.rating, t.remixer, t.label, t.cover_count, t.cover_width, t.cover_height, t.updated
            ],
        )?;
        conn.execute("DELETE FROM track_artists WHERE track_id = ?1", [id])?;
        for (i, a) in t.artists.iter().enumerate() {
            conn.execute("INSERT INTO track_artists (track_id, position, name) VALUES (?1, ?2, ?3)", params![id, i as i64, a])?;
        }
        for f in &t.locked {
            conn.execute(
                "INSERT INTO field_state (track_id, field, locked, source) VALUES (?1, ?2, 1, 'shared')
                 ON CONFLICT(track_id, field) DO UPDATE SET locked = 1",
                params![id, f],
            )?;
        }
        // Les tags repris recalculent le nom latin automatique : le nom partagé est remis.
        apply_latin(conn, id, t)?;
        m.tracks += 1;
    }
    for tag in &snap.tags {
        let tid = crate::djtools::tag_create(conn, &tag.name, &tag.color)?;
        for k in &tag.tracks {
            if let Some(id) = id_of(conn, k)? {
                m.tags += conn.execute("INSERT OR IGNORE INTO track_user_tags (track_id, tag_id) VALUES (?1, ?2)", params![id, tid])?;
            }
        }
    }
    for (uid, at) in &snap.deleted_playlists {
        let local: Option<(i64, i64)> =
            conn.query_row("SELECT id, COALESCE(updated_at, created_at) FROM playlists WHERE uid = ?1", [uid], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        if let Some((id, updated)) = local {
            if *at >= updated {
                conn.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
                m.playlists += 1;
            }
        }
        conn.execute("INSERT OR IGNORE INTO shared_deleted (uid, deleted_at) VALUES (?1, ?2)", params![uid, at])?;
    }
    for p in &snap.playlists {
        let gone: Option<i64> = conn.query_row("SELECT deleted_at FROM shared_deleted WHERE uid = ?1", [&p.uid], |r| r.get(0)).optional()?;
        if gone.map(|d| d >= p.updated).unwrap_or(false) {
            continue;
        }
        let local: Option<(i64, i64)> =
            conn.query_row("SELECT id, COALESCE(updated_at, created_at) FROM playlists WHERE uid = ?1", [&p.uid], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        let id = match local {
            Some((_, updated)) if updated >= p.updated => continue,
            Some((id, _)) => {
                conn.execute("UPDATE playlists SET name = ?2, kind = ?3, rules = ?4 WHERE id = ?1", params![id, p.name, p.kind, p.rules])?;
                id
            }
            None => {
                conn.execute("INSERT INTO playlists (name, kind, rules, uid) VALUES (?1, ?2, ?3, ?4)", params![p.name, p.kind, p.rules, p.uid])?;
                conn.last_insert_rowid()
            }
        };
        // Morceaux hors des dossiers cloud : gardés en fin de liste.
        let keep: Vec<i64> = {
            let mut st = conn.prepare(
                "SELECT pt.track_id FROM playlist_tracks pt JOIN tracks t ON t.id = pt.track_id
                 WHERE pt.playlist_id = ?1 AND (t.root_id IS NULL OR t.root_id NOT IN (SELECT id FROM roots WHERE cloud IS NOT NULL))
                 ORDER BY pt.position",
            )?;
            let v = st.query_map([id], |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?;
            v
        };
        conn.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [id])?;
        let mut pos = 0i64;
        for k in &p.tracks {
            if let Some(t) = id_of(conn, k)? {
                pos += conn.execute("INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)", params![id, t, pos])? as i64;
            }
        }
        for t in keep {
            pos += conn.execute("INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)", params![id, t, pos])? as i64;
        }
        // Les déclencheurs ont daté la playlist d'aujourd'hui : on remet la date partagée.
        conn.execute("UPDATE playlists SET updated_at = ?2 WHERE id = ?1", params![id, p.updated])?;
        m.playlists += 1;
    }
    for mx in &snap.mixes {
        let (Some(a), Some(b)) = (&mx.a, &mx.b) else { continue };
        let pid: Option<i64> = conn.query_row("SELECT id FROM playlists WHERE uid = ?1", [&mx.playlist], |r| r.get(0)).optional()?;
        if let (Some(pid), Some(ta), Some(tb)) = (pid, id_of(conn, a)?, id_of(conn, b)?) {
            conn.execute("INSERT OR IGNORE INTO set_mixes (playlist_id, a_id, b_id, opts) VALUES (?1, ?2, ?3, ?4)", params![pid, ta, tb, mx.opts])?;
        }
    }
    for t in &snap.transitions {
        let (Some(a), Some(b)) = (&t.a, &t.b) else { continue };
        if let (Some(ta), Some(tb)) = (id_of(conn, a)?, id_of(conn, b)?) {
            conn.execute(
                "INSERT INTO studio_transitions (uid, a_id, b_id, data, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(uid) DO UPDATE SET data = excluded.data, updated_at = excluded.updated_at WHERE excluded.updated_at > studio_transitions.updated_at",
                params![t.uid, ta, tb, t.data, t.updated],
            )?;
        }
    }
    for (k, v, at) in &snap.settings {
        if !SHARED_SETTINGS.contains(&k.as_str()) {
            continue;
        }
        let local: Option<i64> = conn.query_row("SELECT updated_at FROM settings WHERE key = ?1", [k], |r| r.get(0)).optional()?;
        if local.map(|l| *at > l).unwrap_or(true) {
            conn.execute(
                "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                params![k, v, at],
            )?;
            m.settings += 1;
        }
    }
    for an in &snap.analyses {
        let Some(k) = &an.key else { continue };
        let Some(id) = id_of(conn, k)? else { continue };
        if an.table == "lyrics" {
            let d = &an.data;
            m.analyses += conn.execute(
                "INSERT OR IGNORE INTO lyrics (track_id, found, instrumental, language, text, source, searched_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![id, json_to_sql(&d["found"]), json_to_sql(&d["instrumental"]), json_to_sql(&d["language"]), json_to_sql(&d["text"]), json_to_sql(&d["source"]), json_to_sql(&d["searched_at"])],
            )?;
            continue;
        }
        let Some((table, cols)) = ANALYSES.iter().find(|(t, _)| *t == an.table) else { continue };
        let (size, mtime): (i64, i64) = conn.query_row("SELECT size, mtime FROM tracks WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        if !same_file((size, mtime), (an.size, an.mtime)) {
            continue;
        }
        let exists: bool = conn.query_row(&format!("SELECT COUNT(*) FROM {table} WHERE track_id = ?1"), [id], |r| r.get::<_, i64>(0))? > 0;
        if exists {
            continue;
        }
        let names = cols.join(", ");
        let marks: Vec<String> = (0..cols.len()).map(|i| format!("?{}", i + 4)).collect();
        let sql = format!("INSERT INTO {table} (track_id, size, mtime, {names}) VALUES (?1, ?2, ?3, {})", marks.join(", "));
        let mut vals: Vec<rusqlite::types::Value> = vec![id.into(), size.into(), mtime.into()];
        vals.extend(cols.iter().map(|c| json_to_sql(&an.data[*c])));
        m.analyses += conn.execute(&sql, rusqlite::params_from_iter(vals))?;
    }
    Ok(m)
}

/// État du partage (écran Dossiers).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatus {
    pub roots: usize,
    /// Autres ordinateurs vus (nom, date de leur dernier envoi).
    pub computers: Vec<(String, i64)>,
    pub last_sync: i64,
    pub merged: Merged,
    pub error: Option<String>,
}

/// Une synchronisation : lit et fusionne les fichiers des autres ordinateurs (seulement ceux
/// qui ont changé), puis écrit le nôtre. Renvoie aussi si quelque chose a été repris.
pub fn sync_once(conn: &mut Connection, mounts: &HashMap<i64, PathBuf>) -> Result<SyncStatus, AppError> {
    let roots = cloud_roots(conn, mounts)?;
    let mut st = SyncStatus { roots: roots.len(), last_sync: now(), ..Default::default() };
    if roots.is_empty() {
        return Ok(st);
    }
    let me = computer_uid(conn)?;
    let mut seen: HashMap<String, (String, i64)> = HashMap::new();
    for r in &roots {
        let Ok(rd) = std::fs::read_dir(r.dir.join(SHARE_DIR)) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Some(comp) = name.strip_prefix("partage-").and_then(|n| n.strip_suffix(".json")) else { continue };
            if comp == me {
                continue;
            }
            let Ok(raw) = std::fs::read(e.path()) else { continue };
            let Ok(snap) = serde_json::from_slice::<Snapshot>(&raw) else {
                log::warn!("Partage : fichier illisible {}", e.path().display());
                continue;
            };
            let done: Option<i64> = conn.query_row("SELECT written_at FROM shared_imports WHERE computer = ?1", [&snap.computer], |r| r.get(0)).optional()?;
            seen.insert(snap.computer.clone(), (snap.name.clone(), snap.written_at));
            if done.map(|d| d >= snap.written_at).unwrap_or(false) {
                continue;
            }
            let tx = conn.transaction()?;
            let got = merge(&tx, &roots, &snap)?;
            tx.execute(
                "INSERT INTO shared_imports (computer, name, written_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT(computer) DO UPDATE SET name = excluded.name, written_at = excluded.written_at",
                params![snap.computer, snap.name, snap.written_at],
            )?;
            tx.commit()?;
            st.merged.tracks += got.tracks;
            st.merged.tags += got.tags;
            st.merged.playlists += got.playlists;
            st.merged.analyses += got.analyses;
            st.merged.settings += got.settings;
        }
    }
    st.computers = seen.into_values().collect();
    // Notre fichier, dans chaque dossier cloud (écrit à côté puis renommé), seulement si son
    // contenu a changé : pas d'envoi inutile vers le cloud.
    let mut snap = build_snapshot(conn, &roots)?;
    snap.written_at = 0;
    let digest = {
        use sha2::{Digest, Sha256};
        let raw = serde_json::to_vec(&snap).map_err(|e| AppError::Io(std::io::Error::other(e)))?;
        Sha256::digest(&raw).iter().map(|b| format!("{b:02x}")).collect::<String>()
    };
    let last: Option<String> = conn.query_row("SELECT value FROM settings WHERE key = 'share_digest'", [], |r| r.get(0)).optional()?;
    let all_there = roots.iter().all(|r| r.dir.join(SHARE_DIR).join(format!("partage-{me}.json")).exists());
    if last.as_deref() == Some(digest.as_str()) && all_there {
        return Ok(st);
    }
    snap.written_at = now();
    let body = serde_json::to_vec(&snap).map_err(|e| AppError::Io(std::io::Error::other(e)))?;
    for r in &roots {
        let d = r.dir.join(SHARE_DIR);
        std::fs::create_dir_all(&d)?;
        let f = d.join(format!("partage-{me}.json"));
        let tmp = d.join(format!("partage-{me}.json.tmp"));
        std::fs::write(&tmp, &body)?;
        std::fs::rename(&tmp, &f)?;
    }
    conn.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('share_digest', ?1)", [&digest])?;
    Ok(st)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let dir = tempfile::tempdir().unwrap();
        let mut c = Connection::open(dir.path().join("t.db")).unwrap();
        crate::db::migrate(&mut c).unwrap();
        std::mem::forget(dir);
        c
    }

    /// Un ordinateur : un volume, un dossier cloud partagé « share » à la racine `rel`.
    fn setup(c: &Connection, rel: &str, dir: &Path) -> (i64, i64) {
        c.execute("INSERT INTO volumes (uid, label, last_mount) VALUES ('v', 'V', ?1)", [dir.to_string_lossy()]).unwrap();
        let vol = c.last_insert_rowid();
        c.execute("INSERT INTO roots (volume_id, rel_path, kind, cloud, share_uid) VALUES (?1, ?2, 'library', 'onedrive', 'share')", params![vol, rel]).unwrap();
        (vol, c.last_insert_rowid())
    }

    fn add_track(c: &Connection, vol: i64, root: i64, rel: &str, status: &str) -> i64 {
        c.execute(
            "INSERT INTO tracks (volume_id, rel_path, file_name, root_id, size, mtime, format, status, title) VALUES (?1, ?2, 'x.wav', ?3, 1000, 50, 'wav', ?4, ?5)",
            params![vol, rel, root, status, if status == "ok" { Some("Titre lu") } else { None }],
        )
        .unwrap();
        c.last_insert_rowid()
    }

    #[test]
    fn fournisseurs_reconnus() {
        assert_eq!(detect_provider(Path::new("C:\\Users\\moi\\OneDrive\\Musique")), "onedrive");
        assert_eq!(detect_provider(Path::new("G:\\Mon Drive\\DJ")), "gdrive");
        assert_eq!(detect_provider(Path::new("C:\\Users\\moi\\Dropbox\\Sets")), "dropbox");
        assert_eq!(detect_provider(Path::new("\\\\nas\\musique")), "nas");
        assert_eq!(detect_provider(Path::new("E:\\MUSICS")), "other");
    }

    #[test]
    fn deux_ordinateurs_partagent_morceaux_playlists_et_analyses() {
        let dir = tempfile::tempdir().unwrap();
        // Ordinateur A : le morceau a été lu ; une étiquette, un set, une analyse.
        let a = db();
        let (va, ra) = setup(&a, "Musique", dir.path());
        let ta = add_track(&a, va, ra, "Musique/House/x.wav", "ok");
        a.execute("INSERT INTO track_artists (track_id, position, name) VALUES (?1, 0, 'Artiste')", [ta]).unwrap();
        let tag = crate::djtools::tag_create(&a, "Mariage", "blue").unwrap();
        crate::djtools::tag_apply(&a, tag, &[ta], true).unwrap();
        a.execute("INSERT INTO playlists (name, kind) VALUES ('Soirée', 'set')", []).unwrap();
        let pa = a.last_insert_rowid();
        a.execute("INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, 0)", [pa, ta]).unwrap();
        a.execute("INSERT INTO analysis (track_id, size, mtime, bpm, musical_key, energy) VALUES (?1, 1000, 50, 124.0, '8A', 7)", [ta]).unwrap();
        let roots_a = vec![CloudRoot { id: ra, volume_id: va, rel_path: "Musique".into(), share: "share".into(), dir: dir.path().join("Musique") }];
        let snap = build_snapshot(&a, &roots_a).unwrap();
        assert_eq!(snap.tracks.len(), 1);
        assert_eq!(snap.tracks[0].key.as_ref().unwrap().path, "House/x.wav");
        assert_eq!(snap.playlists[0].tracks.len(), 1);

        // Ordinateur B : le même dossier ailleurs (« Cloud/Musique »), fichier en ligne seulement.
        let b = db();
        let (vb, rb) = setup(&b, "Cloud/Musique", dir.path());
        let tb = add_track(&b, vb, rb, "Cloud/Musique/House/x.wav", "cloud");
        let roots_b = vec![CloudRoot { id: rb, volume_id: vb, rel_path: "Cloud/Musique".into(), share: "share".into(), dir: dir.path().join("B") }];
        let got = merge(&b, &roots_b, &snap).unwrap();
        assert_eq!((got.tracks, got.playlists), (1, 1));
        let (title, status, artist): (String, String, String) =
            b.query_row("SELECT title, status, main_artist FROM tracks WHERE id = ?1", [tb], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).unwrap();
        assert_eq!((title.as_str(), status.as_str(), artist.as_str()), ("Titre lu", "ok", "Artiste"));
        let n: i64 = b.query_row("SELECT COUNT(*) FROM track_user_tags", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
        let bpm: f64 = b.query_row("SELECT bpm FROM analysis WHERE track_id = ?1", [tb], |r| r.get(0)).unwrap();
        assert_eq!(bpm, 124.0);
        let pb: i64 = b.query_row("SELECT COUNT(*) FROM playlist_tracks pt JOIN playlists p ON p.id = pt.playlist_id WHERE p.name = 'Soirée'", [], |r| r.get(0)).unwrap();
        assert_eq!(pb, 1);

        // Une deuxième fusion du même contenu ne change rien.
        assert_eq!(merge(&b, &roots_b, &snap).unwrap().playlists, 0);

        // Suppression du set sur A, plus récente : supprimée sur B aussi.
        a.execute("DELETE FROM playlists WHERE id = ?1", [pa]).unwrap();
        a.execute("UPDATE shared_deleted SET deleted_at = deleted_at + 10", []).unwrap();
        let snap2 = build_snapshot(&a, &roots_a).unwrap();
        assert_eq!(snap2.deleted_playlists.len(), 1);
        merge(&b, &roots_b, &snap2).unwrap();
        let left: i64 = b.query_row("SELECT COUNT(*) FROM playlists WHERE name = 'Soirée'", [], |r| r.get(0)).unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn synchronisation_par_le_dossier_partage() {
        let cloud = tempfile::tempdir().unwrap();
        let mk = |status: &str| {
            let c = db();
            let (v, r) = setup(&c, "", cloud.path());
            add_track(&c, v, r, "x.wav", status);
            let mut m = HashMap::new();
            m.insert(v, cloud.path().to_path_buf());
            (c, m)
        };
        let (mut a, ma) = mk("ok");
        let (mut b, mb) = mk("cloud");
        b.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('computer_uid', 'ordi-b')", []).unwrap();
        a.execute("INSERT OR REPLACE INTO settings (key, value) VALUES ('computer_uid', 'ordi-a')", []).unwrap();
        sync_once(&mut a, &ma).unwrap();
        assert!(cloud.path().join(SHARE_DIR).join("partage-ordi-a.json").exists());
        let st = sync_once(&mut b, &mb).unwrap();
        assert_eq!(st.merged.tracks, 1);
        assert_eq!(st.computers.len(), 1);
        // Rien de nouveau : rien n'est repris une deuxième fois, et le fichier de B n'est pas réécrit.
        let t0 = std::fs::metadata(cloud.path().join(SHARE_DIR).join("partage-ordi-b.json")).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert_eq!(sync_once(&mut b, &mb).unwrap().merged, Merged::default());
        let t1 = std::fs::metadata(cloud.path().join(SHARE_DIR).join("partage-ordi-b.json")).unwrap().modified().unwrap();
        assert_eq!(t0, t1);
    }

    #[test]
    fn reglages_partages_le_plus_recent_l_emporte() {
        let dir = tempfile::tempdir().unwrap();
        let a = db();
        let (va, ra) = setup(&a, "", dir.path());
        a.execute("INSERT INTO settings (key, value, updated_at) VALUES ('shortcuts', '{\"player.playPause\":[\"Mod+P\"]}', 200)", []).unwrap();
        a.execute("INSERT INTO settings (key, value, updated_at) VALUES ('language', 'en', 200)", []).unwrap();
        let roots = vec![CloudRoot { id: ra, volume_id: va, rel_path: String::new(), share: "share".into(), dir: dir.path().to_path_buf() }];
        let snap = build_snapshot(&a, &roots).unwrap();
        assert_eq!(snap.settings.len(), 1, "seuls les réglages partagés partent");
        let b = db();
        let (vb, rb) = setup(&b, "", dir.path());
        let rb_roots = vec![CloudRoot { id: rb, volume_id: vb, rel_path: String::new(), share: "share".into(), dir: dir.path().to_path_buf() }];
        b.execute("INSERT INTO settings (key, value, updated_at) VALUES ('shortcuts', '{}', 100)", []).unwrap();
        assert_eq!(merge(&b, &rb_roots, &snap).unwrap().settings, 1);
        let v: String = b.query_row("SELECT value FROM settings WHERE key = 'shortcuts'", [], |r| r.get(0)).unwrap();
        assert!(v.contains("Mod+P"));
        // Plus récent ici : gardé.
        b.execute("UPDATE settings SET value = '{}', updated_at = 300 WHERE key = 'shortcuts'", []).unwrap();
        assert_eq!(merge(&b, &rb_roots, &snap).unwrap().settings, 0);
    }

    #[test]
    fn un_morceau_lu_ici_n_est_pas_remplace() {
        let dir = tempfile::tempdir().unwrap();
        let b = db();
        let (vb, rb) = setup(&b, "", dir.path());
        add_track(&b, vb, rb, "x.wav", "ok");
        let roots = vec![CloudRoot { id: rb, volume_id: vb, rel_path: String::new(), share: "share".into(), dir: dir.path().to_path_buf() }];
        let snap = Snapshot {
            tracks: vec![TrackInfo { key: Some(Key { share: "share".into(), path: "x.wav".into() }), size: 1000, mtime: 50, title: Some("Autre".into()), updated: now(), ..Default::default() }],
            ..Default::default()
        };
        assert_eq!(merge(&b, &roots, &snap).unwrap().tracks, 0);
    }

    #[test]
    fn nom_latin_manuel_partage() {
        let dir = tempfile::tempdir().unwrap();
        let b = db();
        let (vb, rb) = setup(&b, "", dir.path());
        add_track(&b, vb, rb, "x.wav", "ok");
        let roots = vec![CloudRoot { id: rb, volume_id: vb, rel_path: String::new(), share: "share".into(), dir: dir.path().to_path_buf() }];
        let info = |latin: &str, at: i64| TrackInfo {
            key: Some(Key { share: "share".into(), path: "x.wav".into() }),
            size: 1000,
            mtime: 50,
            latin: Some(latin.into()),
            latin_source: Some("manual".into()),
            latin_at: Some(at),
            ..Default::default()
        };
        let snap = Snapshot { tracks: vec![info("Kino", 100)], ..Default::default() };
        merge(&b, &roots, &snap).unwrap();
        let l: (String, String) = b.query_row("SELECT latin, latin_source FROM tracks WHERE rel_path = 'x.wav'", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(l, ("Kino".into(), "manual".into()));
        // Un nom plus ancien venu d'ailleurs ne remplace pas le nom d'ici.
        let snap = Snapshot { tracks: vec![info("Ancien", 50)], ..Default::default() };
        merge(&b, &roots, &snap).unwrap();
        let l: String = b.query_row("SELECT latin FROM tracks WHERE rel_path = 'x.wav'", [], |r| r.get(0)).unwrap();
        assert_eq!(l, "Kino");
    }
}
