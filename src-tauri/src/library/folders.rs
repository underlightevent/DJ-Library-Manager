//! Gestion des dossiers : arborescence, création, renommage, déplacement de dossiers
//! et de morceaux. Tout est inscrit dans l'historique ; rien n'est déplacé
//! automatiquement (principe 9), et aucun fichier n'est jamais écrasé.

use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::edit::{EditFailure, EditReport};
use super::{index, volumes, Library};
use crate::error::AppError;
use crate::history::{self, PathState};
use crate::rename::template::{is_reserved, sanitize};
use crate::tags::text::nfc;

/// État d'un déplacement entre disques (historique) : le morceau `id` en `(vol, rel)`, l'autre
/// fichier (`qid`, en quarantaine) venant de `(other_vol, other_rel)`.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AcrossState {
    pub id: i64,
    pub qid: i64,
    pub vol: i64,
    pub rel: String,
    pub root: Option<i64>,
    pub other_vol: i64,
    pub other_rel: String,
    pub other_root: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirInfo {
    pub volume_id: i64,
    pub name: String,
    pub rel_path: String,
    pub track_count: i64,
    pub has_children: bool,
}

/// État d'un dossier pour l'historique.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirState {
    pub volume_id: i64,
    pub rel_path: String,
    /// Le dossier existe (création / suppression d'un dossier vide).
    pub exists: bool,
}

fn prefix(rel: &str) -> String {
    if rel.is_empty() {
        String::new()
    } else {
        format!("{rel}/")
    }
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

fn count_under(conn: &Connection, volume_id: i64, rel: &str) -> Result<i64, AppError> {
    let p = prefix(rel);
    Ok(conn.query_row(
        "SELECT count(*) FROM tracks WHERE volume_id = ?1 AND status NOT IN ('missing', 'quarantined') AND substr(rel_path, 1, length(?2)) = ?2",
        params![volume_id, p],
        |r| r.get(0),
    )?)
}

fn safe_folder_name(name: &str) -> Result<String, AppError> {
    let n = sanitize(name);
    if n.is_empty() || n == "." || n == ".." || n.starts_with('.') || n == index::QUARANTINE_DIR || is_reserved(&n) {
        return Err(AppError::InvalidSetting("nom de dossier invalide".into()));
    }
    Ok(n)
}

/// Met à jour les chemins en base après le déplacement d'un dossier.
fn move_prefix_in_db(conn: &Connection, volume_id: i64, from: &str, to: &str) -> Result<(), AppError> {
    let (fp, tp) = (prefix(from), prefix(to));
    conn.execute(
        "UPDATE tracks SET rel_path = ?3 || substr(rel_path, length(?2) + 1)
         WHERE volume_id = ?1 AND substr(rel_path, 1, length(?2)) = ?2",
        params![volume_id, fp, tp],
    )?;
    conn.execute(
        "UPDATE roots SET rel_path = CASE WHEN rel_path = ?2 THEN ?4 ELSE ?3 || substr(rel_path, length(?5) + 1) END
         WHERE volume_id = ?1 AND (rel_path = ?2 OR substr(rel_path, 1, length(?5)) = ?5)",
        params![volume_id, from, tp, to, fp],
    )?;
    // La quarantaine du dossier suit (0.9.46) : sinon « Vider » ou « Remettre » cherchait les fichiers
    // à l'ancien endroit.
    for col in ["orig_rel", "quar_rel"] {
        conn.execute(
            &format!(
                "UPDATE quarantine SET {col} = ?3 || substr({col}, length(?2) + 1)
                 WHERE volume_id = ?1 AND substr({col}, 1, length(?2)) = ?2"
            ),
            params![volume_id, fp, tp],
        )?;
    }
    Ok(())
}

impl Library {
    /// Sous-dossiers d'un dossier (lus sur le disque s'il est branché, sinon d'après la base).
    pub fn list_dirs(&self, volume_id: i64, rel: &str) -> Result<Vec<DirInfo>, AppError> {
        let conn = crate::db::open_worker(self.db_path())?;
        let mut names: Vec<String> = Vec::new();
        if let Some(mount) = self.mounts().get(&volume_id) {
            if let Ok(rd) = std::fs::read_dir(volumes::join_rel(mount, rel)) {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') || name == index::QUARANTINE_DIR || name.starts_with('$') {
                        continue;
                    }
                    if e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                        names.push(name);
                    }
                }
            }
        } else {
            // Disque débranché : arborescence reconstituée depuis les morceaux connus.
            let p = prefix(rel);
            let mut st = conn.prepare(
                "SELECT DISTINCT substr(rel_path, length(?2) + 1) FROM tracks WHERE volume_id = ?1 AND substr(rel_path, 1, length(?2)) = ?2",
            )?;
            let rows = st.query_map(params![volume_id, p], |r| r.get::<_, String>(0))?;
            for r in rows {
                if let Some((first, _)) = r?.split_once('/') {
                    if first != index::QUARANTINE_DIR && !names.iter().any(|n| n == first) {
                        names.push(first.to_string());
                    }
                }
            }
        }
        names.sort_by_key(|n| n.to_lowercase());
        let mut out = Vec::with_capacity(names.len());
        for name in names {
            let child = join(rel, &name);
            let has_children = match self.mounts().get(&volume_id) {
                Some(m) => std::fs::read_dir(volumes::join_rel(m, &child))
                    .map(|rd| rd.flatten().any(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false) && !e.file_name().to_string_lossy().starts_with('.')))
                    .unwrap_or(false),
                None => true,
            };
            out.push(DirInfo { volume_id, track_count: count_under(&conn, volume_id, &child)?, name, rel_path: child, has_children });
        }
        Ok(out)
    }

    pub fn create_dir(&self, volume_id: i64, parent: &str, name: &str) -> Result<EditReport, AppError> {
        let name = safe_folder_name(name)?;
        let mount = self.mounts().get(&volume_id).cloned().ok_or(AppError::Offline)?;
        let rel = join(parent, &name);
        let abs = volumes::join_rel(&mount, &rel);
        if abs.exists() {
            return Err(AppError::InvalidSetting("un dossier de ce nom existe déjà".into()));
        }
        std::fs::create_dir(&abs)?;
        let conn = crate::db::open_worker(self.db_path())?;
        let batch = history::begin_batch(&conn, "history.mkdir", Some(&rel))?;
        let before = DirState { volume_id, rel_path: rel.clone(), exists: false };
        let after = DirState { volume_id, rel_path: rel, exists: true };
        history::record(&conn, batch, "mkdir", None, &serde_json::to_string(&before).unwrap_or_default(), &serde_json::to_string(&after).unwrap_or_default())?;
        self.notify_changed(true);
        Ok(EditReport { batch_id: Some(batch), ok: 1, failures: vec![] })
    }

    /// Renomme un dossier (même parent) ou le déplace (`new_rel` complet).
    pub fn move_dir(&self, volume_id: i64, from: &str, new_rel: &str) -> Result<EditReport, AppError> {
        if from.is_empty() || new_rel == from || new_rel.starts_with(&prefix(from)) {
            return Err(AppError::InvalidSetting("déplacement de dossier impossible".into()));
        }
        let conn = crate::db::open_worker(self.db_path())?;
        self.move_dir_inner(&conn, volume_id, from, new_rel)?;
        let batch = history::begin_batch(&conn, "history.moveDir", Some(new_rel))?;
        let before = PathState { volume_id, rel_path: from.to_string() };
        let after = PathState { volume_id, rel_path: new_rel.to_string() };
        history::record(&conn, batch, "dir_move", None, &serde_json::to_string(&before).unwrap_or_default(), &serde_json::to_string(&after).unwrap_or_default())?;
        self.notify_changed(true);
        Ok(EditReport { batch_id: Some(batch), ok: 1, failures: vec![] })
    }

    fn move_dir_inner(&self, conn: &Connection, volume_id: i64, from: &str, to: &str) -> Result<(), AppError> {
        let mount = self.mounts().get(&volume_id).cloned().ok_or(AppError::Offline)?;
        let src = volumes::join_rel(&mount, from);
        let dst = volumes::join_rel(&mount, to);
        let same = nfc(from).to_lowercase() == nfc(to).to_lowercase();
        if dst.exists() && !same {
            return Err(AppError::InvalidSetting("un dossier de ce nom existe déjà".into()));
        }
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Morceaux concernés, pour le journal des chemins (relocalisation dans Rekordbox).
        let moved: Vec<(i64, String)> = {
            let mut st = conn.prepare("SELECT id, rel_path FROM tracks WHERE volume_id = ?1 AND substr(rel_path, 1, length(?2)) = ?2")?;
            let v = st.query_map(params![volume_id, prefix(from)], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
            v
        };
        std::fs::rename(&src, &dst)?;
        if let Err(e) = move_prefix_in_db(conn, volume_id, from, to) {
            let _ = std::fs::rename(&dst, &src); // la base n'a pas suivi : on remet le dossier
            return Err(e);
        }
        for (id, rel) in moved {
            let new_rel = format!("{}{}", prefix(to), &rel[prefix(from).len()..]);
            crate::rekordbox::journal(conn, id, &volumes::join_rel(&mount, &rel), &volumes::join_rel(&mount, &new_rel));
        }
        log::info!("Dossier déplacé : {} → {}", src.display(), dst.display());
        Ok(())
    }

    /// Aperçu du déplacement de morceaux vers un dossier (même disque).
    pub fn move_tracks_preview(&self, ids: &[i64], volume_id: i64, target: &str) -> Result<Vec<crate::rename::PlanItem>, AppError> {
        let conn = crate::db::open_worker(self.db_path())?;
        let mount = self.mounts().get(&volume_id).cloned();
        let mut out = Vec::new();
        let mut taken: Vec<String> = Vec::new();
        for &id in ids {
            let (vol, rel, name): (i64, String, String) =
                conn.query_row("SELECT volume_id, rel_path, file_name FROM tracks WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            let fname = rel.rsplit('/').next().unwrap_or(&rel).to_string();
            let dir = rel.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
            let new_rel = join(target, &fname);
            let status = if vol != volume_id {
                // Autre disque : copie vérifiée, puis l'original part en quarantaine sur son disque.
                if mount.is_none() || !self.mounts().contains_key(&vol) {
                    "offline"
                } else if taken.iter().any(|t| t.eq_ignore_ascii_case(&new_rel)) || volumes::join_rel(mount.as_ref().unwrap(), &new_rel).exists() {
                    "conflict"
                } else {
                    "copy"
                }
            } else if mount.is_none() {
                "offline"
            } else if dir == target {
                "same"
            } else if taken.iter().any(|t| t.eq_ignore_ascii_case(&new_rel))
                || volumes::join_rel(mount.as_ref().unwrap(), &new_rel).exists()
            {
                "conflict"
            } else {
                "ok"
            };
            if status == "ok" || status == "copy" {
                taken.push(new_rel.clone());
            }
            out.push(crate::rename::PlanItem {
                id,
                folder: dir,
                old_name: name,
                new_name: Some(new_rel),
                status: status.into(),
                suffixed: false,
                long_path: false,
                in_rekordbox: crate::rekordbox::in_rekordbox(&conn, id),
            });
        }
        Ok(out)
    }

    /// Déplace des morceaux vers un dossier, en un seul lot annulable.
    pub fn move_tracks(&self, ids: &[i64], volume_id: i64, target: &str) -> Result<EditReport, AppError> {
        let plan = self.move_tracks_preview(ids, volume_id, target)?;
        let conn = crate::db::open_worker(self.db_path())?;
        let mount = self.mounts().get(&volume_id).cloned().ok_or(AppError::Offline)?;
        std::fs::create_dir_all(volumes::join_rel(&mount, target))?;
        let batch = history::begin_batch(&conn, "history.moveTracks", Some(target))?;
        let mut report = EditReport { batch_id: Some(batch), ..Default::default() };
        for it in plan {
            if it.status == "same" {
                continue;
            }
            if it.status == "copy" {
                let to_rel = it.new_name.clone().unwrap_or_default();
                match self.move_across(&conn, it.id, volume_id, &mount, &to_rel) {
                    Ok((before, after)) => {
                        // Annulable par Ctrl+Z (0.9.40) : les deux fichiers échangent leur place.
                        history::record(&conn, batch, "move_across", Some(it.id), &serde_json::to_string(&before).unwrap_or_default(), &serde_json::to_string(&after).unwrap_or_default())?;
                        report.ok += 1
                    }
                    Err(e) => report.failures.push(EditFailure { track_id: it.id, file_name: it.old_name, code: "rename_io".into(), message: e.to_string() }),
                }
                continue;
            }
            if it.status != "ok" {
                report.failures.push(EditFailure { track_id: it.id, file_name: it.old_name, code: format!("move_{}", it.status), message: it.status });
                continue;
            }
            let from_rel: String = conn.query_row("SELECT rel_path FROM tracks WHERE id = ?1", [it.id], |r| r.get(0))?;
            let to_rel = it.new_name.clone().unwrap_or_default();
            let from = volumes::join_rel(&mount, &from_rel);
            let to = volumes::join_rel(&mount, &to_rel);
            match crate::rename::move_file(&conn, it.id, volume_id, &from, &to, &to_rel) {
                Ok(()) => {
                    crate::rekordbox::journal(&conn, it.id, &from, &to);
                    let before = PathState { volume_id, rel_path: from_rel };
                    let after = PathState { volume_id, rel_path: to_rel };
                    history::record(&conn, batch, "move", Some(it.id), &serde_json::to_string(&before).unwrap_or_default(), &serde_json::to_string(&after).unwrap_or_default())?;
                    report.ok += 1;
                }
                Err(e) => report.failures.push(EditFailure { track_id: it.id, file_name: it.old_name, code: "rename_io".into(), message: e }),
            }
        }
        if history::drop_if_empty(&conn, batch)? {
            report.batch_id = None;
        }
        self.notify_changed(true);
        Ok(report)
    }

    /// Déplacement vers un autre disque : copie, vérification octet par octet, puis l'original
    /// part en quarantaine sur son disque (jamais effacé). La fiche du morceau (playlists, notes,
    /// historique de jeu) suit le fichier. Annulable par Ctrl+Z depuis 0.9.40 (voir
    /// [`Library::restore_across`]). Renvoie les états avant et après, pour l'historique.
    fn move_across(&self, conn: &Connection, id: i64, to_vol: i64, to_mount: &Path, to_rel: &str) -> Result<(AcrossState, AcrossState), AppError> {
        let io = |m: String| AppError::Io(std::io::Error::other(m));
        let (from_vol, from_rel, root_rel): (i64, String, Option<String>) = conn.query_row(
            "SELECT t.volume_id, t.rel_path, r.rel_path FROM tracks t LEFT JOIN roots r ON r.id = t.root_id AND r.volume_id = t.volume_id WHERE t.id = ?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let from_mount = self.mounts().get(&from_vol).cloned().ok_or(AppError::Offline)?;
        let from = volumes::join_rel(&from_mount, &from_rel);
        let to = volumes::join_rel(to_mount, to_rel);
        if to.exists() {
            return Err(io(format!("« {} » existe déjà", to_rel)));
        }
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p)?;
        }
        // 1. Copie sous un nom provisoire, écrite jusqu'au disque, puis comparée à l'original.
        let ext = from.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let tmp = to.with_file_name(format!(".djlm-copie-{id}-{}.{ext}", std::process::id()));
        let copied = (|| -> Result<(), AppError> {
            std::fs::copy(&from, &tmp)?;
            // Écriture forcée sur le disque (Windows : le fichier doit être ouvert en écriture).
            std::fs::OpenOptions::new().write(true).open(&tmp)?.sync_all()?;
            if !same_bytes(&from, &tmp)? {
                return Err(io("la copie ne correspond pas à l'original".into()));
            }
            std::fs::rename(&tmp, &to)?;
            Ok(())
        })();
        if let Err(e) = copied {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        // 2. L'original part en quarantaine sur son disque.
        let qrel = crate::library::quarantine::free_target(&from_mount, root_rel.as_deref().unwrap_or(""), &from_rel);
        let qpath = volumes::join_rel(&from_mount, &qrel);
        let moved = (|| -> Result<(), AppError> {
            if let Some(p) = qpath.parent() {
                std::fs::create_dir_all(p)?;
            }
            std::fs::rename(&from, &qpath)?;
            Ok(())
        })();
        if let Err(e) = moved {
            // L'original n'a pas bougé : la copie est retirée (même contenu, rien n'est perdu).
            let _ = std::fs::remove_file(&to);
            return Err(e);
        }
        // 3. Base : la fiche suit la copie ; une fiche en quarantaine garde la trace de l'original.
        let res = (|| -> Result<(i64, Option<i64>, Option<i64>), AppError> {
            let to_root: Option<i64> = conn
                .query_row(
                    "SELECT id FROM roots WHERE volume_id = ?1 AND (rel_path = '' OR ?2 = rel_path OR ?2 LIKE rel_path || '/%') ORDER BY length(rel_path) DESC LIMIT 1",
                    params![to_vol, to_rel],
                    |r| r.get(0),
                )
                .optional()?;
            let file_name = to_rel.rsplit('/').next().unwrap_or(to_rel).to_string();
            conn.execute("DELETE FROM tracks WHERE volume_id = ?1 AND rel_path = ?2 AND id != ?3 AND status = 'missing'", params![to_vol, to_rel, id])?;
            conn.execute(
                "UPDATE tracks SET volume_id = ?2, rel_path = ?3, file_name = ?4, root_id = ?5, status = 'ok' WHERE id = ?1",
                params![id, to_vol, to_rel, file_name, to_root],
            )?;
            let (qsize, qmtime) = file_stamp(&qpath);
            let exceptions = crate::library::index::artist_exceptions(conn).unwrap_or_default();
            let from_root: Option<i64> = conn.query_row("SELECT id FROM roots WHERE volume_id = ?1 AND rel_path = ?2", params![from_vol, root_rel.clone().unwrap_or_default()], |r| r.get(0)).optional()?;
            let qid = crate::library::index::store(conn, from_vol, from_root, &qrel, qsize, qmtime, crate::tags::read::read_file(&qpath, &exceptions))?;
            conn.execute("UPDATE tracks SET status = 'quarantined' WHERE id = ?1", [qid])?;
            conn.execute(
                "INSERT INTO quarantine (track_id, volume_id, orig_rel, quar_rel, size, reason) VALUES (?1, ?2, ?3, ?4, ?5, 'moved')
                 ON CONFLICT(track_id) DO UPDATE SET orig_rel = excluded.orig_rel, quar_rel = excluded.quar_rel, reason = excluded.reason, added_at = unixepoch()",
                params![qid, from_vol, from_rel, qrel, qsize],
            )?;
            conn.execute("DELETE FROM inbox_items WHERE track_id = ?1", [qid]).ok();
            Ok((qid, from_root, to_root))
        })();
        let (qid, from_root, to_root) = match res {
            Ok(v) => v,
            Err(e) => {
                log::error!("Déplacement entre disques : base non mise à jour ({e}) ; retour en arrière");
                let _ = std::fs::rename(&qpath, &from);
                let _ = std::fs::remove_file(&to);
                return Err(e);
            }
        };
        crate::rekordbox::journal(conn, id, &from, &to);
        log::info!("Déplacé vers un autre disque : {from_rel} → {to_rel} (original en quarantaine : {qrel})");
        let before = AcrossState { id, qid, vol: from_vol, rel: from_rel.clone(), root: from_root, other_vol: to_vol, other_rel: to_rel.to_string(), other_root: to_root };
        let after = AcrossState { id, qid, vol: to_vol, rel: to_rel.to_string(), root: to_root, other_vol: from_vol, other_rel: from_rel, other_root: from_root };
        Ok((before, after))
    }

    /// Annule (ou rétablit) un déplacement entre disques : le morceau doit se retrouver en
    /// `(vol, rel)`. Le fichier en place part en quarantaine sur son disque, l'autre fichier
    /// (gardé en quarantaine) revient à sa place : uniquement des renommages sur un même disque,
    /// rien n'est effacé ni recopié. La fiche du morceau (playlists, notes) suit.
    pub(crate) fn restore_across(&self, conn: &Connection, state_json: &str) -> Result<(), EditFailure> {
        let fail = |id: i64, code: &str, m: String| EditFailure { track_id: id, file_name: String::new(), code: code.into(), message: m };
        let s: AcrossState = serde_json::from_str(state_json).map_err(|e| fail(0, "internal", e.to_string()))?;
        let db = |e: rusqlite::Error| fail(s.id, "internal", e.to_string());
        let (cur_vol, cur_rel): (i64, String) = conn.query_row("SELECT volume_id, rel_path FROM tracks WHERE id = ?1", [s.id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(db)?;
        if (cur_vol, cur_rel.as_str()) == (s.vol, s.rel.as_str()) {
            return Ok(());
        }
        if (cur_vol, cur_rel.as_str()) != (s.other_vol, s.other_rel.as_str()) {
            return Err(fail(s.id, "missing", "le morceau a été déplacé depuis".into()));
        }
        let (q_vol, q_rel): (i64, String) = conn
            .query_row("SELECT volume_id, quar_rel FROM quarantine WHERE track_id = ?1", [s.qid], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|_| fail(s.id, "missing", "l'autre fichier n'est plus dans la Quarantaine".into()))?;
        if q_vol != s.vol {
            return Err(fail(s.id, "missing", "l'autre fichier n'est plus dans la Quarantaine".into()));
        }
        let mounts = self.mounts();
        let (Some(m_live), Some(m_q)) = (mounts.get(&s.other_vol), mounts.get(&s.vol)) else { return Err(fail(s.id, "offline", "disque déconnecté".into())) };
        let live = volumes::join_rel(m_live, &s.other_rel);
        let q = volumes::join_rel(m_q, &q_rel);
        let dest = volumes::join_rel(m_q, &s.rel);
        if dest.exists() {
            return Err(fail(s.id, "exists", format!("« {} » existe déjà", s.rel)));
        }
        if !live.exists() || !q.exists() {
            return Err(fail(s.id, "missing", "fichier introuvable".into()));
        }
        let other_root_rel: String = s.other_root.and_then(|r| conn.query_row("SELECT rel_path FROM roots WHERE id = ?1", [r], |x| x.get(0)).ok()).unwrap_or_default();
        let q2_rel = crate::library::quarantine::free_target(m_live, &other_root_rel, &s.other_rel);
        let q2 = volumes::join_rel(m_live, &q2_rel);
        let io = |e: std::io::Error| fail(s.id, "io", crate::tags::write::classify_io(e).to_string());
        if let Some(p) = q2.parent() {
            std::fs::create_dir_all(p).map_err(io)?;
        }
        if let Some(p) = dest.parent() {
            std::fs::create_dir_all(p).map_err(io)?;
        }
        std::fs::rename(&live, &q2).map_err(io)?;
        if let Err(e) = std::fs::rename(&q, &dest) {
            let _ = std::fs::rename(&q2, &live);
            return Err(io(e));
        }
        let file_name = |r: &str| r.rsplit('/').next().unwrap_or(r).to_string();
        let res = (|| -> Result<(), rusqlite::Error> {
            conn.execute("DELETE FROM tracks WHERE volume_id = ?1 AND rel_path IN (?2, ?3) AND id NOT IN (?4, ?5) AND status = 'missing'", params![s.vol, s.rel, q2_rel, s.id, s.qid])?;
            conn.execute(
                "UPDATE tracks SET volume_id = ?2, rel_path = ?3, file_name = ?4, root_id = ?5, status = 'ok' WHERE id = ?1",
                params![s.id, s.vol, s.rel, file_name(&s.rel), s.root],
            )?;
            conn.execute(
                "UPDATE tracks SET volume_id = ?2, rel_path = ?3, file_name = ?4, root_id = ?5, status = 'quarantined' WHERE id = ?1",
                params![s.qid, s.other_vol, q2_rel, file_name(&q2_rel), s.other_root],
            )?;
            conn.execute(
                "UPDATE quarantine SET volume_id = ?2, orig_rel = ?3, quar_rel = ?4, added_at = unixepoch() WHERE track_id = ?1",
                params![s.qid, s.other_vol, s.other_rel, q2_rel],
            )?;
            Ok(())
        })();
        if let Err(e) = res {
            let _ = std::fs::rename(&dest, &q);
            let _ = std::fs::rename(&q2, &live);
            return Err(db(e));
        }
        crate::rekordbox::journal(conn, s.id, &live, &dest);
        self.notify_changed(true);
        Ok(())
    }

    /// Annulation / rétablissement des opérations sur les dossiers.
    pub(crate) fn restore_dir(&self, conn: &Connection, kind: &str, state_json: &str, other_json: &str) -> Result<(), EditFailure> {
        let fail = |m: String| EditFailure { track_id: 0, file_name: String::new(), code: "rename_io".into(), message: m };
        match kind {
            "mkdir" => {
                let s: DirState = serde_json::from_str(state_json).map_err(|e| fail(e.to_string()))?;
                let mount = self.mounts().get(&s.volume_id).cloned().ok_or_else(|| fail("disque déconnecté".into()))?;
                let abs = volumes::join_rel(&mount, &s.rel_path);
                if s.exists {
                    std::fs::create_dir_all(&abs).map_err(|e| fail(e.to_string()))
                } else {
                    // On ne supprime qu'un dossier vide : jamais de fichier perdu.
                    std::fs::remove_dir(&abs).map_err(|_| fail("le dossier n'est plus vide".into()))
                }
            }
            "dir_move" => {
                let target: PathState = serde_json::from_str(state_json).map_err(|e| fail(e.to_string()))?;
                let current: PathState = serde_json::from_str(other_json).map_err(|e| fail(e.to_string()))?;
                self.move_dir_inner(conn, current.volume_id, &current.rel_path, &target.rel_path).map_err(|e| fail(e.to_string()))
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::library::edit::tests_support::library_on;

    #[test]
    fn dossiers_creer_renommer_deplacer_annuler() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("m");
        std::fs::create_dir_all(music.join("Techno")).unwrap();
        crate::testdata::write(&music.join("Techno"), "a.wav", &crate::testdata::wav_bytes(1));
        crate::testdata::write(&music, "b.mp3", &crate::testdata::mp3_bytes());
        let (lib, ids) = library_on(&dir, &music);
        let conn = crate::db::open_worker(lib.db_path()).unwrap();
        let (vol, root_rel): (i64, String) = conn.query_row("SELECT volume_id, rel_path FROM roots", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        let rel = |s: &str| format!("{root_rel}/{s}");

        // Arborescence
        let dirs = lib.list_dirs(vol, &root_rel).unwrap();
        assert_eq!(dirs.len(), 1);
        assert_eq!(dirs[0].name, "Techno");
        assert_eq!(dirs[0].track_count, 1);

        // Création puis annulation
        let r = lib.create_dir(vol, &root_rel, "Nouveau: dossier?").unwrap();
        assert!(music.join("Nouveau - dossier").is_dir());
        lib.apply_history(r.batch_id.unwrap(), true).unwrap();
        assert!(!music.join("Nouveau - dossier").exists());

        // Renommage d'un dossier : les chemins des morceaux suivent, puis annulation.
        let r = lib.move_dir(vol, &rel("Techno"), &rel("Techno Mélodique")).unwrap();
        assert!(music.join("Techno Mélodique").join("a.wav").exists());
        let p: String = conn.query_row("SELECT rel_path FROM tracks WHERE file_name = 'a.wav'", [], |r| r.get(0)).unwrap();
        assert!(p.ends_with("Techno Mélodique/a.wav"), "{p}");
        lib.apply_history(r.batch_id.unwrap(), true).unwrap();
        assert!(music.join("Techno").join("a.wav").exists());

        // Déplacement de morceaux vers un dossier, sans écraser, puis annulation.
        let b: i64 = conn.query_row("SELECT id FROM tracks WHERE file_name = 'b.mp3'", [], |r| r.get(0)).unwrap();
        crate::testdata::write(&music.join("Techno"), "b.mp3", b"homonyme a ne pas ecraser");
        let preview = lib.move_tracks_preview(&[b], vol, &rel("Techno")).unwrap();
        assert_eq!(preview[0].status, "conflict");
        std::fs::remove_file(music.join("Techno").join("b.mp3")).unwrap();
        let r = lib.move_tracks(&[b], vol, &rel("Techno")).unwrap();
        assert_eq!(r.ok, 1, "{:?}", r.failures);
        assert!(music.join("Techno").join("b.mp3").exists() && !music.join("b.mp3").exists());
        lib.apply_history(r.batch_id.unwrap(), true).unwrap();
        assert!(music.join("b.mp3").exists());
        let _ = ids;
    }

    /// Déplacement « entre disques » (copie vérifiée), essayé ici sur un seul disque :
    /// Ctrl+Z remet l'original intact à sa place, rétablir refait le déplacement.
    #[test]
    fn deplacement_entre_disques_annulable() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("m");
        std::fs::create_dir_all(&music).unwrap();
        let bytes = crate::testdata::wav_bytes(4);
        crate::testdata::write(&music, "a.wav", &bytes);
        let (lib, ids) = library_on(&dir, &music);
        let conn = crate::db::open_worker(lib.db_path()).unwrap();
        let (vol, root_rel): (i64, String) = conn.query_row("SELECT volume_id, rel_path FROM roots", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        let mount = lib.mounts()[&vol].clone();
        let to_rel = format!("{root_rel}/Autre/a.wav");
        let (before, after) = lib.move_across(&conn, ids[0], vol, &mount, &to_rel).unwrap();
        assert!(!music.join("a.wav").exists() && music.join("Autre").join("a.wav").exists());
        lib.restore_across(&conn, &serde_json::to_string(&before).unwrap()).unwrap();
        assert_eq!(std::fs::read(music.join("a.wav")).unwrap(), bytes, "original remis en place");
        assert!(!music.join("Autre").join("a.wav").exists(), "la copie part en quarantaine");
        let p: String = conn.query_row("SELECT rel_path FROM tracks WHERE id = ?1", [ids[0]], |r| r.get(0)).unwrap();
        assert!(p.ends_with("/a.wav") && !p.contains("Autre"), "{p}");
        lib.restore_across(&conn, &serde_json::to_string(&after).unwrap()).unwrap();
        assert_eq!(std::fs::read(music.join("Autre").join("a.wav")).unwrap(), bytes);
        assert!(!music.join("a.wav").exists());
        // Rejouer le même état ne change rien.
        lib.restore_across(&conn, &serde_json::to_string(&after).unwrap()).unwrap();
        let q: i64 = conn.query_row("SELECT count(*) FROM quarantine", [], |r| r.get(0)).unwrap();
        assert_eq!(q, 1);
    }
}

/// Deux fichiers ont-ils exactement le même contenu ?
fn same_bytes(a: &Path, b: &Path) -> Result<bool, AppError> {
    use std::io::Read;
    let (ma, mb) = (std::fs::metadata(a)?, std::fs::metadata(b)?);
    if ma.len() != mb.len() {
        return Ok(false);
    }
    let (mut fa, mut fb) = (std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(a)?), std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(b)?));
    let (mut ba, mut bb) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16]);
    loop {
        let n = fa.read(&mut ba)?;
        if n == 0 {
            return Ok(true);
        }
        fb.read_exact(&mut bb[..n])?;
        if ba[..n] != bb[..n] {
            return Ok(false);
        }
    }
}

/// Taille et date de modification (secondes) d'un fichier.
fn file_stamp(p: &Path) -> (i64, i64) {
    let m = std::fs::metadata(p).ok();
    let size = m.as_ref().map(|m| m.len() as i64).unwrap_or(0);
    let mtime = m.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0);
    (size, mtime)
}
