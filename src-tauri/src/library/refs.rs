//! Ce qui pointe vers un morceau (playlists, sets, étiquettes), quand ce morceau est remplacé
//! par un autre : doublon écarté, fichier converti, fichier renommé en dehors de Noise (0.9.46).
//! Garde aussi ces liens quand un dossier est retiré de la bibliothèque, pour les rendre s'il revient.

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use super::edit::EditFailure;
use crate::error::AppError;
use crate::history;

/// Liens passés de `from` à `to` (état gardé dans l'historique, dans les deux sens).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Swap {
    pub from: i64,
    pub to: i64,
    pub playlists: Vec<i64>,
    pub tags: Vec<i64>,
    /// Vrai : `to` a pris la place de `from`.
    pub swapped: bool,
}

/// `to` prend la place de `from` dans les playlists et les sets (même position) et reçoit ses
/// étiquettes. Une playlist qui contient déjà `to` n'est pas changée.
pub fn swap(conn: &Connection, from: i64, to: i64) -> Result<Swap, AppError> {
    let list = |sql: &str| -> Result<Vec<i64>, AppError> {
        let mut st = conn.prepare(sql)?;
        let v = st.query_map(params![from, to], |r| r.get(0))?.collect::<Result<_, _>>()?;
        Ok(v)
    };
    let s = Swap {
        from,
        to,
        playlists: list(
            "SELECT playlist_id FROM playlist_tracks WHERE track_id = ?1
               AND playlist_id NOT IN (SELECT playlist_id FROM playlist_tracks WHERE track_id = ?2)",
        )?,
        tags: list(
            "SELECT tag_id FROM track_user_tags WHERE track_id = ?1
               AND tag_id NOT IN (SELECT tag_id FROM track_user_tags WHERE track_id = ?2)",
        )?,
        swapped: true,
    };
    apply(conn, &s)?;
    Ok(s)
}

fn apply(conn: &Connection, s: &Swap) -> Result<(), rusqlite::Error> {
    let (a, b) = if s.swapped { (s.from, s.to) } else { (s.to, s.from) };
    for p in &s.playlists {
        conn.execute("UPDATE OR IGNORE playlist_tracks SET track_id = ?3 WHERE playlist_id = ?1 AND track_id = ?2", params![p, a, b])?;
    }
    for t in &s.tags {
        if s.swapped {
            conn.execute("INSERT OR IGNORE INTO track_user_tags (track_id, tag_id) VALUES (?1, ?2)", params![s.to, t])?;
        } else {
            conn.execute("DELETE FROM track_user_tags WHERE track_id = ?1 AND tag_id = ?2", params![s.to, t])?;
        }
    }
    Ok(())
}

/// Comme `swap`, dans un lot d'historique : l'annulation rend leur place aux morceaux d'origine.
pub fn swap_in(conn: &Connection, batch: i64, from: i64, to: i64) -> Result<(), AppError> {
    let after = swap(conn, from, to)?;
    if after.playlists.is_empty() && after.tags.is_empty() {
        return Ok(());
    }
    let before = Swap { swapped: false, ..after.clone() };
    history::record(
        conn,
        batch,
        "refs",
        None,
        &serde_json::to_string(&before).unwrap_or_default(),
        &serde_json::to_string(&after).unwrap_or_default(),
    )
}

/// Historique : annuler ou rétablir un remplacement.
pub fn restore(conn: &Connection, state: &str) -> Result<(), EditFailure> {
    let fail = |e: String| EditFailure { track_id: 0, file_name: String::new(), code: "internal".into(), message: e };
    let s: Swap = serde_json::from_str(state).map_err(|e| fail(e.to_string()))?;
    apply(conn, &s).map_err(|e| fail(e.to_string()))
}

/// Avant de retirer un dossier : playlists et étiquettes de ses morceaux, retenues par chemin.
pub fn remember_root(conn: &Connection, root: i64) -> Result<(), AppError> {
    conn.execute(
        "INSERT INTO root_memory (volume_id, rel_path, playlist_id, position)
         SELECT t.volume_id, t.rel_path, p.playlist_id, p.position FROM playlist_tracks p JOIN tracks t ON t.id = p.track_id
         WHERE t.root_id = ?1 AND t.status != 'quarantined'",
        [root],
    )?;
    conn.execute(
        "INSERT INTO root_memory (volume_id, rel_path, tag_id)
         SELECT t.volume_id, t.rel_path, u.tag_id FROM track_user_tags u JOIN tracks t ON t.id = u.track_id
         WHERE t.root_id = ?1 AND t.status != 'quarantined'",
        [root],
    )?;
    Ok(())
}

/// Un fichier déjà connu revient dans la bibliothèque : il retrouve ses playlists et étiquettes.
pub fn recall(conn: &Connection, volume_id: i64, rel: &str, id: i64) -> Result<(), AppError> {
    let known: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM root_memory WHERE volume_id = ?1 AND rel_path = ?2)", params![volume_id, rel], |r| r.get(0))?;
    if !known {
        return Ok(());
    }
    conn.execute(
        "INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position)
         SELECT playlist_id, ?3, position FROM root_memory WHERE volume_id = ?1 AND rel_path = ?2 AND playlist_id IS NOT NULL",
        params![volume_id, rel, id],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO track_user_tags (track_id, tag_id)
         SELECT ?3, tag_id FROM root_memory WHERE volume_id = ?1 AND rel_path = ?2 AND tag_id IS NOT NULL",
        params![volume_id, rel, id],
    )?;
    conn.execute("DELETE FROM root_memory WHERE volume_id = ?1 AND rel_path = ?2", params![volume_id, rel])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::duplicates;
    use crate::library::edit::tests_support::library_on;
    use crate::library::{index, volumes};
    use crate::testdata;
    use rusqlite::Connection;

    fn playlist(conn: &Connection, ids: &[i64]) -> i64 {
        conn.execute("INSERT INTO playlists (name, kind) VALUES ('Soirée', 'static')", []).unwrap();
        let p = conn.last_insert_rowid();
        for (i, t) in ids.iter().enumerate() {
            conn.execute("INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)", [p, *t, i as i64 + 1]).unwrap();
        }
        p
    }

    fn content(conn: &Connection, p: i64) -> Vec<i64> {
        let mut st = conn.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position").unwrap();
        let v = st.query_map([p], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        v
    }

    fn rescan(lib: &crate::library::Library) {
        let mut conn = crate::db::open_worker(lib.db_path()).unwrap();
        let root = index::roots(&conn).unwrap().remove(0);
        let mount = lib.mounts().get(&root.volume_id).cloned().unwrap();
        index::scan_root(&mut conn, &root, &mount, &[], None, &|| {}).unwrap();
    }

    #[test]
    fn doublon_ecarte_remplace_dans_les_playlists() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("musique");
        std::fs::create_dir_all(&music).unwrap();
        testdata::write(&music, "a.wav", &testdata::wav_bytes(1));
        testdata::write(&music, "b.wav", &testdata::wav_bytes(1));
        let (lib, ids) = library_on(&dir, &music);
        let conn = crate::db::open_worker(lib.db_path()).unwrap();
        for id in &ids {
            index::set_hash(&conn, *id, Some("memeson"), None).unwrap();
        }
        assert_eq!(duplicates::find(&lib, None, false).unwrap(), 1);
        let (gid, keeper): (i64, i64) =
            conn.query_row("SELECT id, keeper_id FROM duplicate_groups", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        let other = *ids.iter().find(|i| **i != keeper).unwrap();
        let p = playlist(&conn, &[other]);
        let req: duplicates::ResolveRequest = serde_json::from_value(serde_json::json!({ "groupId": gid, "transfer": false })).unwrap();
        let r = duplicates::resolve(&lib, &[req], None).unwrap();
        assert!(r.failures.is_empty(), "{:?}", r.failures);
        assert_eq!(content(&conn, p), vec![keeper], "le fichier gardé prend la place du doublon");
        lib.apply_history(r.batch_id.unwrap(), true).unwrap();
        assert_eq!(content(&conn, p), vec![other], "annulation : le doublon reprend sa place");
    }

    #[test]
    fn fichier_renomme_dehors_garde_sa_playlist() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("musique");
        std::fs::create_dir_all(music.join("B")).unwrap();
        testdata::write(&music, "a.wav", &testdata::wav_bytes(1));
        testdata::write(&music, "autre.flac", &testdata::flac_bytes(2));
        let (lib, ids) = library_on(&dir, &music);
        let conn = crate::db::open_worker(lib.db_path()).unwrap();
        let p = playlist(&conn, &ids);
        std::fs::rename(music.join("a.wav"), music.join("B").join("nouveau nom.wav")).unwrap();
        rescan(&lib);
        let n: i64 = conn.query_row("SELECT count(*) FROM tracks", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 2, "aucune fiche en double");
        assert_eq!(content(&conn, p), ids);
        let (rel, status): (String, String) = conn
            .query_row("SELECT rel_path, status FROM tracks WHERE file_name = 'nouveau nom.wav'", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert!(rel.ends_with("B/nouveau nom.wav"));
        assert_eq!(status, "ok");
    }

    #[test]
    fn copie_d_un_fichier_present_n_est_pas_un_deplacement() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("musique");
        std::fs::create_dir_all(&music).unwrap();
        testdata::write(&music, "a.wav", &testdata::wav_bytes(1));
        let (lib, _) = library_on(&dir, &music);
        std::fs::copy(music.join("a.wav"), music.join("copie.wav")).unwrap();
        rescan(&lib);
        let conn = crate::db::open_worker(lib.db_path()).unwrap();
        let n: i64 = conn.query_row("SELECT count(*) FROM tracks WHERE status = 'ok'", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn dossier_retire_puis_remis() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("musique");
        std::fs::create_dir_all(&music).unwrap();
        testdata::write(&music, "a.wav", &testdata::wav_bytes(1));
        testdata::write(&music, "b.wav", &testdata::wav_bytes(2));
        let (lib, ids) = library_on(&dir, &music);
        let mut conn = crate::db::open_worker(lib.db_path()).unwrap();
        let p = playlist(&conn, &ids);
        let names = |c: &Connection| -> Vec<String> {
            let mut st = c
                .prepare(
                    "SELECT t.file_name FROM playlist_tracks p JOIN tracks t ON t.id = p.track_id
                     WHERE p.playlist_id = ?1 AND t.status = 'ok' ORDER BY p.position",
                )
                .unwrap();
            let v = st.query_map([p], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
            v
        };
        lib.quarantine(&[ids[0]], "manual").unwrap();
        let root = index::roots(&conn).unwrap().remove(0);
        lib.remove_root(root.id).unwrap();
        assert!(names(&conn).is_empty());
        // Le fichier en quarantaine peut toujours être remis en place.
        let q = lib.quarantine_list().unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].file_name, "a.wav");
        let r = lib.quarantine_restore(&[q[0].id]).unwrap();
        assert_eq!((r.ok, r.failures.len()), (1, 0));
        assert!(music.join("a.wav").exists());
        // Le dossier revient : les playlists sont retrouvées.
        let (vol, rel) = volumes::locate(&music).unwrap();
        let id = index::add_root(&conn, root.volume_id, &rel, "library").unwrap();
        let row = index::RootRow { id, volume_id: root.volume_id, rel_path: rel };
        index::scan_root(&mut conn, &row, &vol.mount, &[], None, &|| {}).unwrap();
        assert_eq!(names(&conn), vec!["a.wav", "b.wav"]);
    }

    #[test]
    fn quarantaine_sans_fiche_remise_en_place() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("musique");
        std::fs::create_dir_all(&music).unwrap();
        testdata::write(&music, "a.wav", &testdata::wav_bytes(1));
        let (lib, ids) = library_on(&dir, &music);
        let conn = crate::db::open_worker(lib.db_path()).unwrap();
        lib.quarantine(&ids, "manual").unwrap();
        conn.execute("DELETE FROM tracks", []).unwrap(); // dossier retiré avec une ancienne version
        let q = lib.quarantine_list().unwrap();
        assert_eq!(q[0].file_name, "a.wav");
        let r = lib.quarantine_restore(&[q[0].id]).unwrap();
        assert_eq!((r.ok, r.failures.len()), (1, 0));
        assert!(music.join("a.wav").exists());
        assert!(lib.quarantine_list().unwrap().is_empty());
    }

    #[test]
    fn annulation_partielle_reprise() {
        use crate::library::edit::Source;
        use crate::tags::write::Changes;
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("musique");
        std::fs::create_dir_all(&music).unwrap();
        testdata::write(&music, "a.flac", &testdata::flac_bytes(1));
        testdata::write(&music, "b.flac", &testdata::flac_bytes(2));
        let (lib, ids) = library_on(&dir, &music);
        let genre = |g: &str| Changes { genre: Some(Some(g.into())), ..Default::default() };
        let batch = lib.edit(&ids, genre("House"), Source::Manual, "history.editTags", None).unwrap().batch_id.unwrap();
        // Un des deux fichiers n'est pas accessible pendant l'annulation.
        let away = dir.path().join("b.flac");
        std::fs::rename(music.join("b.flac"), &away).unwrap();
        let r = lib.apply_history(batch, true).unwrap();
        assert_eq!((r.ok, r.failures.len()), (1, 1));
        std::fs::rename(&away, music.join("b.flac")).unwrap();
        let conn = crate::db::open_worker(lib.db_path()).unwrap();
        assert_eq!(crate::history::list(&conn, 5).unwrap()[0].left, 1);
        // Une autre action n'efface pas ce qui reste à annuler.
        lib.edit(&[ids[0]], genre("Techno"), Source::Manual, "history.editTags", None).unwrap();
        let r = lib.apply_history(batch, true).unwrap();
        assert_eq!((r.ok, r.failures.len()), (1, 0), "seul le reste est repris");
        let now: Option<String> = conn.query_row("SELECT genre FROM tracks WHERE id = ?1", [ids[0]], |r| r.get(0)).unwrap();
        assert_eq!(now.as_deref(), Some("Techno"), "l'action suivante n'est pas touchée");
    }
}
