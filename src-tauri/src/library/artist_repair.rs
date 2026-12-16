//! Artistes abîmés par la modification directe dans le tableau (versions 0.9.37 à 0.9.45) : la
//! découpe de la saisie mangeait les « s » collés aux virgules (« Kungs, Air » → « Kung »,
//! « Air »). On les retrouve grâce à l'historique, qui garde les artistes d'avant, et grâce aux
//! autres morceaux de la bibliothèque. Rien n'est corrigé sans l'accord de l'utilisateur.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::error::AppError;
use crate::history::TagState;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ArtistFix {
    pub id: i64,
    pub file_name: String,
    pub current: Vec<String>,
    pub proposed: Vec<String>,
}

fn pieces(list: &[String]) -> Vec<String> {
    list.iter().flat_map(|a| a.split([',', ';', '&'])).map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()
}

/// Nom d'origine de `damaged` parmi `known` : le même avec des « s » en plus au début ou à la fin.
fn original<'a>(damaged: &str, first: bool, last: bool, known: impl Iterator<Item = &'a String>) -> Option<String> {
    let mut found: Option<&String> = None;
    for k in known {
        if k == damaged {
            return None; // le nom existait déjà tel quel : il n'est pas abîmé
        }
        let mut rest = k.as_str();
        if !first {
            while rest.len() > damaged.len() && rest.starts_with('s') && rest != damaged && !rest.starts_with(damaged) {
                rest = &rest[1..];
            }
        }
        let tail_ok = rest == damaged || (!last && rest.strip_prefix(damaged).is_some_and(|t| t.chars().all(|c| c == 's')));
        if tail_ok {
            found = Some(k);
        }
    }
    found.cloned()
}

/// Morceaux dont un artiste semble avoir perdu un « s », avec la correction proposée.
pub fn candidates(conn: &Connection) -> Result<Vec<ArtistFix>, AppError> {
    // Dernière modification des artistes de chaque morceau.
    let mut edits: HashMap<i64, (Vec<String>, Vec<String>)> = HashMap::new();
    let mut st = conn.prepare(
        "SELECT o.track_id, o.before, o.after FROM history_ops o JOIN history_batches b ON b.id = o.batch_id
         WHERE o.kind = 'tags' AND b.undone = 0 AND b.label = 'history.editTags' AND o.track_id IS NOT NULL ORDER BY o.id",
    )?;
    let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))?;
    for row in rows {
        let (id, before, after) = row?;
        let (Ok(b), Ok(a)) = (serde_json::from_str::<TagState>(&before), serde_json::from_str::<TagState>(&after)) else { continue };
        if let (Some(b), Some(a)) = (b.changes.artists, a.changes.artists) {
            edits.insert(id, (b, a));
        }
    }
    if edits.is_empty() {
        return Ok(vec![]);
    }
    // Artistes de la bibliothèque, avec leur nombre de morceaux.
    let library: HashMap<String, i64> =
        conn.prepare("SELECT name, count(DISTINCT track_id) FROM track_artists GROUP BY name")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut out = Vec::new();
    for (id, (before, after)) in edits {
        let current: Vec<String> =
            conn.prepare("SELECT name FROM track_artists WHERE track_id = ?1 ORDER BY position")?.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
        // Corrigé ou changé depuis : plus rien à proposer.
        if current != after || current.len() < 2 {
            continue;
        }
        let old = pieces(&before);
        let n = current.len();
        let touched: HashSet<&String> = current.iter().collect();
        let proposed: Vec<String> = current
            .iter()
            .enumerate()
            .map(|(i, name)| {
                if old.iter().any(|o| o == name) {
                    return name.clone();
                }
                let (first, last) = (i == 0, i + 1 == n);
                original(name, first, last, old.iter())
                    .or_else(|| {
                        // Nom tapé à neuf : seulement s'il n'existe nulle part ailleurs sous cette forme.
                        if library.get(name).copied().unwrap_or(0) > 1 {
                            return None;
                        }
                        original(name, first, last, library.keys().filter(|k| !touched.contains(k)))
                    })
                    .unwrap_or_else(|| name.clone())
            })
            .collect();
        if proposed == current {
            continue;
        }
        let file_name: Option<String> = conn.query_row("SELECT file_name FROM tracks WHERE id = ?1 AND status != 'quarantined'", [id], |r| r.get(0)).optional()?;
        if let Some(file_name) = file_name {
            out.push(ArtistFix { id, file_name, current, proposed });
        }
    }
    out.sort_by(|a, b| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::edit::{tests_support::library_on, Source};
    use crate::tags::write::Changes;
    use crate::testdata;

    #[test]
    fn retrouve_les_s_perdus_sans_toucher_aux_noms_justes() {
        let dir = tempfile::tempdir().unwrap();
        let music = dir.path().join("musique");
        std::fs::create_dir_all(&music).unwrap();
        testdata::write(&music, "a.flac", &testdata::flac_bytes(1));
        testdata::write(&music, "b.flac", &testdata::flac_bytes(2));
        testdata::write(&music, "c.flac", &testdata::flac_bytes(3));
        let (lib, ids) = library_on(&dir, &music);
        let set = |id: i64, names: &[&str]| {
            let c = Changes { artists: Some(names.iter().map(|s| s.to_string()).collect()), ..Default::default() };
            assert_eq!(lib.edit(&[id], c, Source::Manual, "history.editTags", None).unwrap().ok, 1);
        };
        let conn = crate::db::open_worker(lib.db_path()).unwrap();
        set(ids[0], &["Kungs", "Air"]);
        assert!(candidates(&conn).unwrap().is_empty());
        set(ids[0], &["Kung", "Air"]); // ce que faisait le défaut
        set(ids[1], &["Daft Punk", "Air"]); // saisie juste
        set(ids[2], &["Les Négresse", "wedish house mafia"]); // rien de connu : pas de proposition
        let c = candidates(&conn).unwrap();
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!((c[0].id, c[0].proposed.clone()), (ids[0], vec!["Kungs".to_string(), "Air".to_string()]));
        // Corrigé : la liste se vide.
        set(ids[0], &["Kungs", "Air"]);
        assert!(candidates(&conn).unwrap().is_empty());
    }

    #[test]
    fn nom_d_origine() {
        let known = vec!["Les Négresses Vertes".to_string(), "swedish house mafia".to_string()];
        assert_eq!(original("Les Négresses Verte", true, false, known.iter()).as_deref(), Some("Les Négresses Vertes"));
        assert_eq!(original("wedish house mafia", false, true, known.iter()).as_deref(), Some("swedish house mafia"));
        // Le dernier artiste ne peut pas avoir perdu son « s » final.
        assert_eq!(original("Les Négresses Verte", true, true, known.iter()), None);
    }
}
