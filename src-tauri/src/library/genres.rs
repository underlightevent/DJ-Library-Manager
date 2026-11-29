//! Catalogue des genres (Réglages › Genres) : la liste de référence proposée à la saisie,
//! pour éviter les doublons (« House », « house », « Hous »). Renommer un genre peut aussi
//! le corriger dans les morceaux qui le portent (écriture des tags, annulable).

use rusqlite::{params, Connection};
use serde::Serialize;
use tauri::State;

use crate::error::AppError;
use crate::{blocking, db, AppState};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenreInfo {
    pub name: String,
    /// Morceaux qui portent ce genre (sans tenir compte des majuscules).
    pub count: i64,
}

pub fn list(conn: &Connection) -> Result<Vec<GenreInfo>, AppError> {
    let mut st = conn.prepare(
        "SELECT g.name, (SELECT COUNT(*) FROM tracks t WHERE trim(t.genre) = g.name COLLATE NOCASE)
         FROM genres g ORDER BY g.name COLLATE NOCASE",
    )?;
    let rows = st.query_map([], |r| Ok(GenreInfo { name: r.get(0)?, count: r.get(1)? }))?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// Ajoute un genre ; renvoie l'écriture gardée (celle du catalogue s'il existait déjà).
pub fn add(conn: &Connection, name: &str) -> Result<String, AppError> {
    let n = crate::tags::text::nfc(name.trim());
    if n.is_empty() {
        return Err(AppError::InvalidSetting("genre vide".into()));
    }
    conn.execute("INSERT OR IGNORE INTO genres (name) VALUES (?1)", [&n])?;
    Ok(conn.query_row("SELECT name FROM genres WHERE name = ?1", [&n], |r| r.get(0))?)
}

/// Renomme `old` en `new` dans le catalogue (fusion si `new` existe déjà). Renvoie les
/// morceaux qui portent encore l'ancien nom (à corriger dans leurs tags).
pub fn rename(conn: &Connection, old: &str, new: &str) -> Result<(String, Vec<i64>), AppError> {
    let new = crate::tags::text::nfc(new.trim());
    if new.is_empty() {
        return Err(AppError::InvalidSetting("genre vide".into()));
    }
    let same = old.trim().eq_ignore_ascii_case(&new);
    if same {
        // Seule l'écriture change (« house » → « House »).
        conn.execute("UPDATE genres SET name = ?2 WHERE name = ?1", params![old.trim(), new])?;
    } else {
        conn.execute("DELETE FROM genres WHERE name = ?1", [old.trim()])?;
        conn.execute("INSERT OR IGNORE INTO genres (name) VALUES (?1)", [&new])?;
    }
    let kept: String = conn.query_row("SELECT name FROM genres WHERE name = ?1", [&new], |r| r.get(0))?;
    let mut st = conn.prepare("SELECT id FROM tracks WHERE trim(genre) = ?1 COLLATE NOCASE AND genre IS NOT ?2")?;
    let ids = st.query_map(params![old.trim(), kept], |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?;
    Ok((kept, ids))
}

#[tauri::command]
pub async fn genres_list(state: State<'_, AppState>) -> Result<Vec<GenreInfo>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || list(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
pub async fn genre_add(state: State<'_, AppState>, name: String) -> Result<String, AppError> {
    let lib = state.library()?.clone();
    blocking(move || add(&db::open_worker(lib.db_path())?, &name)).await
}

/// Renomme (ou fusionne) un genre ; `apply` : corrige aussi les morceaux qui le portent.
/// Renvoie le nombre de morceaux corrigés.
#[tauri::command]
pub async fn genre_rename(state: State<'_, AppState>, old: String, new: String, apply: bool) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let conn = db::open_worker(lib.db_path())?;
        let (kept, ids) = rename(&conn, &old, &new)?;
        if !apply || ids.is_empty() {
            return Ok(0);
        }
        let task = (ids.len() > 3).then(|| lib.tasks.start("tasks.edit", None));
        let changes = crate::tags::write::Changes { genre: Some(Some(kept)), ..Default::default() };
        let r = lib.edit(&ids, changes, super::edit::Source::Manual, "history.genreRename", task.as_ref())?;
        if let Some(t) = task {
            t.finish();
        }
        Ok(r.ok)
    })
    .await
}

/// Retire un genre du catalogue (les morceaux gardent leur genre).
#[tauri::command]
pub async fn genre_delete(state: State<'_, AppState>, name: String) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        db::open_worker(lib.db_path())?.execute("DELETE FROM genres WHERE name = ?1", [name.trim()])?;
        Ok(())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conn() -> Connection {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("t.db");
        let mut c = Connection::open(&p).unwrap();
        crate::db::migrate(&mut c).unwrap();
        std::mem::forget(dir);
        c
    }

    #[test]
    fn catalogue_sans_doublon_et_renommage() {
        let c = conn();
        assert_eq!(add(&c, " House ").unwrap(), "House");
        assert_eq!(add(&c, "house").unwrap(), "House", "même genre, écriture du catalogue");
        add(&c, "Techno").unwrap();
        assert_eq!(list(&c).unwrap().iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["House", "Techno"]);
        // Changement d'écriture, puis fusion dans un genre existant.
        assert_eq!(rename(&c, "House", "HOUSE").unwrap().0, "HOUSE");
        assert_eq!(rename(&c, "HOUSE", "techno").unwrap().0, "Techno");
        assert_eq!(list(&c).unwrap().len(), 1);
        assert!(add(&c, "  ").is_err());
    }
}
