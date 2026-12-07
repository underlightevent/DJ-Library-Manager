//! Playlists (liste de morceaux choisis à la main) et filtres intelligents (règles :
//! « genre contient Techno », « note au moins 4 »…). Exportables en M3U et dans le XML Rekordbox.

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub field: String,
    pub op: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rules {
    /// Toutes les règles (vrai) ou au moins une (faux).
    #[serde(default = "yes")]
    pub match_all: bool,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistInfo {
    pub id: i64,
    pub name: String,
    /// « static » ou « smart »
    pub kind: String,
    pub rules: Option<Rules>,
    pub count: i64,
}

/// Colonne SQL d'un champ de règle (liste fermée : aucune injection possible).
fn column(field: &str) -> Option<(&'static str, &'static str)> {
    Some(match field {
        "title" => ("t.title", "text"),
        "artist" => ("t.artists", "text"),
        "album" => ("t.album", "text"),
        "genre" => ("t.genre", "text"),
        "label" => ("t.label", "text"),
        "version" => ("t.version", "text"),
        "fileName" => ("t.file_name", "text"),
        "key" => ("t.musical_key", "text"),
        "format" => ("t.format", "text"),
        "year" => ("t.year", "number"),
        "bpm" => ("t.bpm", "number"),
        "rating" => ("t.rating", "number"),
        "duration" => ("(t.duration_ms / 1000)", "number"),
        "rekordbox" => ("(t.id IN (SELECT track_id FROM rekordbox_tracks))", "bool"),
        "hasCover" => ("(t.cover_count > 0)", "bool"),
        // Phase 6
        "userTag" => ("(SELECT group_concat(g.name, ' | ') FROM track_user_tags tt JOIN user_tags g ON g.id = tt.tag_id WHERE tt.track_id = t.id)", "text"),
        "plays" => ("(SELECT count(*) FROM plays p WHERE p.track_id = t.id)", "number"),
        "energy" => ("(SELECT energy FROM analysis a WHERE a.track_id = t.id)", "number"),
        "lufs" => ("(SELECT lufs FROM loudness l WHERE l.track_id = t.id)", "number"),
        // Grosse mise à jour 0.9.37 : ancienneté dans la bibliothèque (en jours) et contrôle qualité
        // (« ok », « suspect », « corrupt » ; vide si le morceau n'a pas encore été analysé).
        "addedDays" => ("((unixepoch() - coalesce(t.added_at, t.indexed_at, unixepoch())) / 86400)", "number"),
        "quality" => ("(SELECT q.verdict FROM quality q WHERE q.track_id = t.id)", "text"),
        _ => return None,
    })
}

/// Condition SQL d'un filtre intelligent, avec ses paramètres.
pub fn rules_sql(conn: &Connection, r: &Rules) -> Result<(String, Vec<rusqlite::types::Value>), AppError> {
    let mut parts = Vec::new();
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    for rule in &r.rules {
        // Filtres rapides enregistrés (lot A4) : la requête entière, recalculée à chaque fois.
        if rule.field == "filters" {
            let mut q: crate::library::query::Query =
                serde_json::from_str(&rule.value).map_err(|_| AppError::InvalidSetting("filtre enregistré illisible".into()))?;
            q.playlist = None;
            q.sort.clear();
            let (cond, a) = crate::library::query::conditions(conn, &q, "")?.single();
            parts.push(format!("({cond})"));
            args.extend(a);
            continue;
        }
        let (col, kind) = column(&rule.field).ok_or_else(|| AppError::InvalidSetting(format!("champ inconnu : {}", rule.field)))?;
        let v = rule.value.trim().to_string();
        let part = match (kind, rule.op.as_str()) {
            ("text", "contains") => {
                args.push(format!("%{}%", v.replace('%', "")).into());
                format!("coalesce({col}, '') LIKE ? ")
            }
            ("text", "not_contains") => {
                args.push(format!("%{}%", v.replace('%', "")).into());
                format!("coalesce({col}, '') NOT LIKE ? ")
            }
            ("text", "is") => {
                args.push(v.into());
                format!("coalesce({col}, '') = ? COLLATE NOCASE")
            }
            ("text", "is_not") => {
                args.push(v.into());
                format!("coalesce({col}, '') != ? COLLATE NOCASE")
            }
            ("text", "empty") => format!("coalesce({col}, '') = ''"),
            ("text", "not_empty") => format!("coalesce({col}, '') != ''"),
            ("number", op @ ("eq" | "gte" | "lte")) => {
                let n: f64 = v.replace(',', ".").parse().map_err(|_| AppError::InvalidSetting(format!("nombre attendu : {v}")))?;
                args.push(n.into());
                let sym = match op {
                    "eq" => "=",
                    "gte" => ">=",
                    _ => "<=",
                };
                format!("{col} {sym} ?")
            }
            ("number", "empty") => format!("({col} IS NULL OR {col} = 0)"),
            ("bool", "is_true") => col.to_string(),
            ("bool", "is_false") => format!("NOT {col}"),
            _ => return Err(AppError::InvalidSetting(format!("règle invalide : {} {}", rule.field, rule.op))),
        };
        parts.push(format!("({part})"));
    }
    if parts.is_empty() {
        return Ok(("1".into(), args));
    }
    Ok((parts.join(if r.match_all { " AND " } else { " OR " }), args))
}

fn info(conn: &Connection, id: i64) -> Result<Option<PlaylistInfo>, AppError> {
    let row: Option<(i64, String, String, Option<String>)> = conn
        .query_row("SELECT id, name, kind, rules FROM playlists WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .optional()?;
    let Some((id, name, kind, rules)) = row else { return Ok(None) };
    let rules: Option<Rules> = rules.and_then(|r| serde_json::from_str(&r).ok());
    let mut p = PlaylistInfo { id, name, kind, rules, count: 0 };
    p.count = track_ids(conn, &p)?.len() as i64;
    Ok(Some(p))
}

pub fn list(conn: &Connection) -> Result<Vec<PlaylistInfo>, AppError> {
    let ids: Vec<i64> = {
        let mut st = conn.prepare("SELECT id FROM playlists ORDER BY name COLLATE NOCASE, id")?;
        let v = st.query_map([], |r| r.get(0))?.collect::<Result<Vec<_>, _>>()?;
        v
    };
    let mut out = Vec::new();
    for id in ids {
        if let Some(p) = info(conn, id)? {
            out.push(p);
        }
    }
    Ok(out)
}

pub fn get(conn: &Connection, id: i64) -> Result<PlaylistInfo, AppError> {
    info(conn, id)?.ok_or_else(|| AppError::InvalidSetting("playlist introuvable".into()))
}

/// Réglages d'une playlist sur mesure créée à partir de règles.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct FindOptions {
    /// « artist », « bpm_asc », « bpm_desc », « rating », « recent », « random »
    #[serde(default)]
    pub order: String,
    /// Nombre de titres au plus.
    pub max_tracks: Option<usize>,
    /// Durée totale au plus, en minutes.
    pub max_minutes: Option<u32>,
    /// Au plus un titre par artiste principal.
    #[serde(default)]
    pub one_per_artist: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FoundTrack {
    pub id: i64,
    pub title: String,
    pub artists: String,
    pub bpm: Option<f64>,
    pub key: Option<String>,
    pub duration_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    /// Titres qui respectent les règles, avant les limites.
    pub matching: usize,
    /// Titres retenus, dans l'ordre de la future playlist.
    pub tracks: Vec<FoundTrack>,
    pub total_ms: i64,
}

/// Cherche les titres qui respectent les règles et choisit ceux de la playlist sur mesure
/// (ordre, nombre, durée, un titre par artiste). Ne modifie rien.
pub fn find(conn: &Connection, rules: &Rules, o: &FindOptions) -> Result<Found, AppError> {
    let (cond, args) = rules_sql(conn, rules)?;
    let order = match o.order.as_str() {
        "bpm_asc" => "(t.bpm IS NULL OR t.bpm = 0), t.bpm, t.id",
        "bpm_desc" => "(t.bpm IS NULL OR t.bpm = 0), t.bpm DESC, t.id",
        "rating" => "t.rating DESC, t.id",
        "recent" => "t.indexed_at DESC, t.id DESC",
        "random" => "random()",
        _ => "(t.main_artist IS NULL), t.main_artist COLLATE NOCASE, t.title COLLATE NOCASE, t.id",
    };
    let sql = format!(
        "SELECT t.id, coalesce(t.title, t.file_name), coalesce(t.artists, ''), t.bpm, t.musical_key, t.duration_ms, lower(coalesce(t.main_artist, t.artists, ''))
         FROM tracks t WHERE t.status != 'quarantined' AND ({cond}) ORDER BY {order}"
    );
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map(rusqlite::params_from_iter(args.iter()), |r| {
        Ok((
            FoundTrack { id: r.get(0)?, title: r.get(1)?, artists: r.get(2)?, bpm: r.get(3)?, key: r.get(4)?, duration_ms: r.get(5)? },
            r.get::<_, String>(6)?,
        ))
    })?;
    let limit_ms = o.max_minutes.filter(|m| *m > 0).map(|m| m as i64 * 60_000);
    let max_tracks = o.max_tracks.filter(|n| *n > 0);
    let mut artists = std::collections::HashSet::new();
    let mut out = Found { matching: 0, tracks: Vec::new(), total_ms: 0 };
    for row in rows {
        let (t, artist) = row?;
        out.matching += 1;
        if max_tracks.is_some_and(|n| out.tracks.len() >= n) {
            continue;
        }
        if o.one_per_artist && !artist.is_empty() && !artists.insert(artist) {
            continue;
        }
        let ms = t.duration_ms.unwrap_or(0).max(0);
        if limit_ms.is_some_and(|l| out.total_ms + ms > l) {
            continue; // trop long : un titre plus court peut encore entrer
        }
        out.total_ms += ms;
        out.tracks.push(t);
    }
    Ok(out)
}

fn clean_name(name: &str) -> Result<String, AppError> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 200 {
        return Err(AppError::InvalidSetting("nom de playlist invalide".into()));
    }
    Ok(n.to_string())
}

pub fn create(conn: &Connection, name: &str, rules: Option<&Rules>) -> Result<i64, AppError> {
    if let Some(r) = rules {
        rules_sql(conn, r)?; // règles vérifiées avant d'être gardées
    }
    conn.execute(
        "INSERT INTO playlists (name, kind, rules) VALUES (?1, ?2, ?3)",
        params![clean_name(name)?, if rules.is_some() { "smart" } else { "static" }, rules.map(|r| serde_json::to_string(r).unwrap_or_default())],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Nouveau set (liste ordonnée de l’écran Sets, phase 6).
pub fn create_set(conn: &Connection, name: &str) -> Result<i64, AppError> {
    conn.execute("INSERT INTO playlists (name, kind) VALUES (?1, 'set')", [clean_name(name)?])?;
    Ok(conn.last_insert_rowid())
}

pub fn update(conn: &Connection, id: i64, name: Option<&str>, rules: Option<&Rules>) -> Result<(), AppError> {
    if let Some(n) = name {
        conn.execute("UPDATE playlists SET name = ?2 WHERE id = ?1", params![id, clean_name(n)?])?;
    }
    if let Some(r) = rules {
        rules_sql(conn, r)?;
        conn.execute("UPDATE playlists SET rules = ?2 WHERE id = ?1 AND kind = 'smart'", params![id, serde_json::to_string(r).unwrap_or_default()])?;
    }
    Ok(())
}

/// Supprime la playlist (jamais les morceaux ni les fichiers).
pub fn delete(conn: &Connection, id: i64) -> Result<(), AppError> {
    conn.execute("DELETE FROM playlists WHERE id = ?1", [id])?;
    Ok(())
}

pub fn add_tracks(conn: &Connection, id: i64, ids: &[i64]) -> Result<usize, AppError> {
    let kind: String = conn.query_row("SELECT kind FROM playlists WHERE id = ?1", [id], |r| r.get(0))?;
    if kind == "smart" {
        return Err(AppError::InvalidSetting("un filtre intelligent se remplit tout seul".into()));
    }
    let mut pos: i64 = conn.query_row("SELECT coalesce(max(position), 0) FROM playlist_tracks WHERE playlist_id = ?1", [id], |r| r.get(0))?;
    let mut added = 0;
    for t in ids {
        pos += 1;
        added += conn.execute("INSERT OR IGNORE INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)", params![id, t, pos])?;
    }
    Ok(added)
}

/// Ajoute des morceaux à un endroit précis (vue partagée, lot C1) : avant la position `at`
/// (à la fin si absente). Un morceau déjà présent est déplacé à cet endroit si `move_existing`,
/// sinon laissé où il est. Sert aussi à réordonner. Renvoie le nombre de morceaux ajoutés.
pub fn insert_at(conn: &Connection, id: i64, ids: &[i64], at: Option<usize>, move_existing: bool) -> Result<usize, AppError> {
    let kind: String = conn.query_row("SELECT kind FROM playlists WHERE id = ?1", [id], |r| r.get(0))?;
    if kind == "smart" {
        return Err(AppError::InvalidSetting("un filtre intelligent se remplit tout seul".into()));
    }
    let order: Vec<i64> = conn
        .prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position")?
        .query_map([id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    let present: std::collections::HashSet<i64> = order.iter().copied().collect();
    let mut seen = std::collections::HashSet::new();
    let wanted: Vec<i64> = ids.iter().copied().filter(|i| seen.insert(*i)).collect();
    let inserting: Vec<i64> = wanted.iter().copied().filter(|i| move_existing || !present.contains(i)).collect();
    let added = inserting.iter().filter(|i| !present.contains(i)).count();
    let at = at.unwrap_or(order.len()).min(order.len());
    // Position corrigée : les morceaux déplacés situés avant l'endroit visé sortent de la liste.
    let removed_before = order[..at].iter().filter(|i| inserting.contains(i)).count();
    let mut rest: Vec<i64> = order.into_iter().filter(|i| !inserting.contains(i)).collect();
    let at = at - removed_before;
    rest.splice(at..at, inserting.iter().copied());
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [id])?;
    for (pos, t) in rest.iter().enumerate() {
        tx.execute("INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)", params![id, t, pos as i64 + 1])?;
    }
    tx.commit()?;
    Ok(added)
}

pub fn remove_tracks(conn: &Connection, id: i64, ids: &[i64]) -> Result<(), AppError> {
    for t in ids {
        conn.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND track_id = ?2", params![id, t])?;
    }
    Ok(())
}

/// Morceaux d'une playlist, dans son ordre (morceaux en quarantaine exclus).
pub fn track_ids(conn: &Connection, p: &PlaylistInfo) -> Result<Vec<i64>, AppError> {
    if p.kind == "smart" {
        let rules = p.rules.clone().unwrap_or_default();
        let (cond, args) = rules_sql(conn, &rules)?;
        let sql = format!(
            "SELECT t.id FROM tracks t WHERE t.status != 'quarantined' AND ({cond})
             ORDER BY (t.main_artist IS NULL), t.main_artist COLLATE NOCASE, t.title COLLATE NOCASE, t.id"
        );
        let mut st = conn.prepare(&sql)?;
        let v = st.query_map(rusqlite::params_from_iter(args.iter()), |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?;
        return Ok(v);
    }
    let mut st = conn.prepare(
        "SELECT p.track_id FROM playlist_tracks p JOIN tracks t ON t.id = p.track_id
         WHERE p.playlist_id = ?1 AND t.status != 'quarantined' ORDER BY p.position",
    )?;
    let v = st.query_map([p.id], |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?;
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    fn fill(conn: &Connection) {
        conn.execute("INSERT INTO volumes (id, uid, label) VALUES (1, 'v', 'V')", []).unwrap();
        for (i, (genre, rating, bpm)) in [("Techno", 5, 130.0), ("House", 3, 124.0), ("Techno", 2, 128.0), ("Tech House", 4, 126.0)].iter().enumerate() {
            conn.execute(
                "INSERT INTO tracks (volume_id, rel_path, file_name, genre, rating, bpm, title) VALUES (1, ?1, ?1, ?2, ?3, ?4, ?5)",
                params![format!("f{i}.mp3"), genre, rating, bpm, format!("Titre {i}")],
            )
            .unwrap();
        }
    }

    #[test]
    fn regles_date_ajout_et_qualite() {
        let conn = open_in_memory().unwrap();
        fill(&conn);
        // Deux morceaux anciens (100 jours), deux récents.
        conn.execute("UPDATE tracks SET added_at = unixepoch() - 100 * 86400 WHERE title IN ('Titre 0', 'Titre 1')", []).unwrap();
        conn.execute("UPDATE tracks SET added_at = unixepoch() - 3600 WHERE title IN ('Titre 2', 'Titre 3')", []).unwrap();
        let recent = Rules { match_all: true, rules: vec![Rule { field: "addedDays".into(), op: "lte".into(), value: "30".into() }] };
        let (cond, args) = rules_sql(&conn, &recent).unwrap();
        let n: i64 = conn.query_row(&format!("SELECT count(*) FROM tracks t WHERE {cond}"), rusqlite::params_from_iter(args), |r| r.get(0)).unwrap();
        assert_eq!(n, 2);
        let id: i64 = conn.query_row("SELECT id FROM tracks WHERE title = 'Titre 1'", [], |r| r.get(0)).unwrap();
        conn.execute("INSERT INTO quality (track_id, size, mtime, verdict) VALUES (?1, 0, 0, 'suspect')", [id]).unwrap();
        let suspect = Rules { match_all: true, rules: vec![Rule { field: "quality".into(), op: "is".into(), value: "suspect".into() }] };
        let (cond, args) = rules_sql(&conn, &suspect).unwrap();
        let ids: Vec<i64> = conn.prepare(&format!("SELECT t.id FROM tracks t WHERE {cond}")).unwrap().query_map(rusqlite::params_from_iter(args), |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap();
        assert_eq!(ids, vec![id]);
    }

    #[test]
    fn playlist_sur_mesure() {
        let conn = open_in_memory().unwrap();
        fill(&conn);
        conn.execute("UPDATE tracks SET duration_ms = 300000, main_artist = 'A'", []).unwrap();
        conn.execute("UPDATE tracks SET main_artist = 'B' WHERE title = 'Titre 2'", []).unwrap();
        let techno = Rules { match_all: true, rules: vec![Rule { field: "genre".into(), op: "contains".into(), value: "Tech".into() }] };
        // Tri par BPM croissant : 126 (Tech House), 128, 130.
        let f = find(&conn, &techno, &FindOptions { order: "bpm_asc".into(), ..Default::default() }).unwrap();
        assert_eq!(f.matching, 3);
        assert_eq!(f.tracks.iter().map(|t| t.bpm.unwrap() as i64).collect::<Vec<_>>(), vec![126, 128, 130]);
        assert_eq!(f.total_ms, 900_000);
        // Limites : 2 titres au plus, puis 11 minutes au plus (2 titres de 5 minutes).
        let f = find(&conn, &techno, &FindOptions { max_tracks: Some(2), ..Default::default() }).unwrap();
        assert_eq!((f.matching, f.tracks.len()), (3, 2));
        let f = find(&conn, &techno, &FindOptions { max_minutes: Some(11), ..Default::default() }).unwrap();
        assert_eq!(f.tracks.len(), 2);
        // Un titre par artiste : A et B.
        let f = find(&conn, &techno, &FindOptions { one_per_artist: true, ..Default::default() }).unwrap();
        assert_eq!(f.tracks.len(), 2);
        // Rien n'est créé ni modifié par la recherche.
        assert_eq!(list(&conn).unwrap().len(), 0);
    }

    #[test]
    fn insertion_a_un_endroit() {
        let conn = crate::db::open_in_memory().unwrap();
        conn.execute("INSERT INTO volumes (id, uid, label) VALUES (1, 'v', 'v')", []).unwrap();
        for i in 1..=6 {
            conn.execute("INSERT INTO tracks (id, volume_id, rel_path, file_name, format) VALUES (?1, 1, ?2, ?2, 'mp3')", params![i, format!("f{i}.mp3")]).unwrap();
        }
        let pl = create(&conn, "Soirée", None).unwrap();
        add_tracks(&conn, pl, &[1, 2, 3]).unwrap();
        let order = |c: &Connection| -> Vec<i64> { c.prepare("SELECT track_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position").unwrap().query_map([pl], |r| r.get(0)).unwrap().map(|x| x.unwrap()).collect() };
        // Dépôt de 5 et 6 avant le 2e morceau.
        assert_eq!(insert_at(&conn, pl, &[5, 6], Some(1), false).unwrap(), 2);
        assert_eq!(order(&conn), [1, 5, 6, 2, 3]);
        // Morceau déjà présent : ignoré, ou déplacé.
        assert_eq!(insert_at(&conn, pl, &[3], Some(0), false).unwrap(), 0);
        assert_eq!(order(&conn), [1, 5, 6, 2, 3]);
        insert_at(&conn, pl, &[3], Some(0), true).unwrap();
        assert_eq!(order(&conn), [3, 1, 5, 6, 2]);
        // Réordonner vers le bas : 3 avant le 2.
        insert_at(&conn, pl, &[3], Some(4), true).unwrap();
        assert_eq!(order(&conn), [1, 5, 6, 3, 2]);
    }

    #[test]
    fn filtre_intelligent() {
        let conn = open_in_memory().unwrap();
        fill(&conn);
        let rules = Rules {
            match_all: true,
            rules: vec![
                Rule { field: "genre".into(), op: "contains".into(), value: "techno".into() },
                Rule { field: "rating".into(), op: "gte".into(), value: "4".into() },
            ],
        };
        let id = create(&conn, "Techno 4★+", Some(&rules)).unwrap();
        let p = get(&conn, id).unwrap();
        assert_eq!(p.kind, "smart");
        assert_eq!(p.count, 1, "« Techno » 5★ seulement (Tech House ne contient pas « techno »)");
        let any = Rules { match_all: false, ..rules.clone() };
        update(&conn, id, Some("Techno ou 4★+"), Some(&any)).unwrap();
        assert_eq!(get(&conn, id).unwrap().count, 3);
        // Règle invalide refusée (aucune injection possible).
        let bad = Rules { match_all: true, rules: vec![Rule { field: "genre; DROP TABLE tracks".into(), op: "is".into(), value: "x".into() }] };
        assert!(create(&conn, "x", Some(&bad)).is_err());
        let bad = Rules { match_all: true, rules: vec![Rule { field: "bpm".into(), op: "gte".into(), value: "beaucoup".into() }] };
        assert!(create(&conn, "x", Some(&bad)).is_err());
    }

    #[test]
    fn playlist_simple() {
        let conn = open_in_memory().unwrap();
        fill(&conn);
        let id = create(&conn, "Warm-up", None).unwrap();
        assert_eq!(add_tracks(&conn, id, &[3, 1, 3]).unwrap(), 2, "pas de doublon dans une playlist");
        let p = get(&conn, id).unwrap();
        assert_eq!(track_ids(&conn, &p).unwrap(), vec![3, 1], "ordre d'ajout gardé");
        remove_tracks(&conn, id, &[3]).unwrap();
        assert_eq!(get(&conn, id).unwrap().count, 1);
        assert!(create(&conn, "   ", None).is_err());
        delete(&conn, id).unwrap();
        assert!(list(&conn).unwrap().is_empty());
        let n: i64 = conn.query_row("SELECT count(*) FROM tracks", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 4, "supprimer une playlist ne touche pas aux morceaux");
    }
}
