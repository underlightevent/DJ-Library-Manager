//! Appariement (lot B1, brique partagée) : relier un morceau extérieur (résultat en ligne,
//! ligne d'une playlist importée) à un fichier de la bibliothèque.
//!
//! 1. ISRC identique : correspondance sûre.
//! 2. Sinon, artiste principal, titre et version normalisés, durée à 3 secondes près.
//! 3. Sinon, correspondance approchée (recherche tolérante du lot A2) avec un score.
//!
//! Résultat : « present » (meilleur fichier selon la qualité), « other_version » (Extended
//! possédée, Radio Edit demandée), « uncertain » (à confirmer) ou « missing ».

use rusqlite::{params_from_iter, Connection};
use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::search::{norm, words};
use crate::tags::text::split_title_version;

/// Morceau extérieur à relier.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Ext {
    pub title: String,
    pub artists: Vec<String>,
    pub version: Option<String>,
    pub isrc: Option<String>,
    pub duration_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Match {
    /// « present », « other_version », « uncertain », « missing »
    pub status: String,
    pub track_id: Option<i64>,
    /// 0 à 100.
    pub score: u32,
    /// Fichier trouvé (pour l'affichage).
    pub label: Option<String>,
}

impl Match {
    fn missing() -> Match {
        Match { status: "missing".into(), track_id: None, score: 0, label: None }
    }
}

/// Famille d'une version : les écritures courantes d'une même version se valent.
pub fn version_family(v: Option<&str>) -> String {
    let n = norm(v.unwrap_or(""));
    let n = n.trim();
    if n.is_empty() || ["original", "original mix", "original version", "album version", "main", "main mix", "single version"].contains(&n) {
        return String::new();
    }
    if n.contains("radio") || n == "edit" || n == "short edit" || n == "clean" || n == "clean edit" {
        return "radio".into();
    }
    if n.contains("extended") || n.contains("club mix") || n == "12 inch" || n == "12 mix" || n == "long version" {
        return "extended".into();
    }
    n.to_string()
}

/// Titre sans version ni « feat. ».
fn bare_title(t: &str) -> String {
    let (t, _) = split_title_version(t, None);
    norm(&crate::watch::strip_featuring(&t))
}

struct Row {
    id: i64,
    title: String,
    version: Option<String>,
    artists: Vec<String>,
    duration_ms: Option<i64>,
    #[allow(dead_code)]
    isrc: Option<String>,
    format: String,
    bitrate: Option<i64>,
    label: String,
}

/// Rang de qualité d'un fichier (plus grand = meilleur) : sans perte, puis débit.
fn quality(r: &Row) -> i64 {
    let lossless = matches!(r.format.as_str(), "wav" | "aiff" | "aif" | "flac" | "alac");
    (lossless as i64) * 10_000_000 + r.bitrate.unwrap_or(0) / 1000
}

fn rows(conn: &Connection, cond: &str, args: Vec<rusqlite::types::Value>) -> Result<Vec<Row>, AppError> {
    let sql = format!(
        "SELECT t.id, coalesce(t.title, ''), t.version, coalesce(t.artists, coalesce(t.main_artist, '')), t.duration_ms, t.isrc, t.format, t.bitrate,
                coalesce(t.main_artist, '') || ' – ' || coalesce(t.title, t.file_name) || coalesce(' (' || t.version || ')', '')
         FROM tracks t WHERE t.status NOT IN ('quarantined', 'missing') AND {cond}"
    );
    let mut st = conn.prepare(&sql)?;
    let r = st
        .query_map(params_from_iter(args.iter()), |r| {
            let artists: String = r.get(3)?;
            Ok(Row {
                id: r.get(0)?,
                title: r.get(1)?,
                version: r.get(2)?,
                artists: artists.split(", ").map(String::from).collect(),
                duration_ms: r.get(4)?,
                isrc: r.get(5)?,
                format: r.get(6)?,
                bitrate: r.get(7)?,
                label: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(r)
}

fn best(mut list: Vec<&Row>) -> Option<&Row> {
    list.sort_by_key(|r| std::cmp::Reverse(quality(r)));
    list.first().copied()
}

/// Relie un morceau extérieur à la bibliothèque.
pub fn match_ext(conn: &Connection, e: &Ext) -> Result<Match, AppError> {
    // 1. ISRC.
    if let Some(isrc) = e.isrc.as_deref().map(|i| i.trim().to_uppercase()).filter(|i| i.len() >= 10) {
        let found = rows(conn, "upper(t.isrc) = ?", vec![isrc.into()])?;
        if let Some(r) = best(found.iter().collect()) {
            return Ok(Match { status: "present".into(), track_id: Some(r.id), score: 100, label: Some(r.label.clone()) });
        }
    }
    if e.title.trim().is_empty() {
        return Ok(Match::missing());
    }
    // Candidats : la recherche tolérante sur l'artiste principal et le titre.
    let main = e.artists.first().cloned().unwrap_or_default();
    let title = bare_title(&e.title);
    let text = format!("{main} {title}");
    let found = crate::search::index(conn)?.search(&text).ids;
    let mut cands: Vec<i64> = found.into_iter().take(60).collect();
    if cands.is_empty() {
        // Le titre seul (artiste mal écrit, ou écrit autrement).
        cands = crate::search::index(conn)?.search(&title).ids.into_iter().take(60).collect();
    }
    if cands.is_empty() {
        return Ok(Match::missing());
    }
    let marks = vec!["?"; cands.len()].join(",");
    let list = rows(conn, &format!("t.id IN ({marks})"), cands.iter().map(|i| (*i).into()).collect())?;
    let want_artists: Vec<String> = e.artists.iter().map(|a| norm(a)).filter(|a| !a.is_empty()).collect();
    let want_family = version_family(e.version.as_deref());
    let artist_ok = |r: &Row| {
        let have: Vec<String> = r.artists.iter().map(|a| norm(a)).collect();
        want_artists.is_empty() || want_artists.iter().any(|w| have.iter().any(|h| h == w || h.contains(w.as_str()) || w.contains(h.as_str())))
    };
    let same_title: Vec<&Row> = list.iter().filter(|r| bare_title(&r.title) == title && artist_ok(r)).collect();
    // 2. Même titre, même artiste.
    if !same_title.is_empty() {
        let same_version: Vec<&Row> = same_title.iter().copied().filter(|r| version_family(r.version.as_deref()) == want_family).collect();
        let close = |r: &&Row| match (e.duration_ms, r.duration_ms) {
            (Some(a), Some(b)) => (a - b).abs() <= 3000,
            _ => true,
        };
        let sure: Vec<&Row> = same_version.iter().copied().filter(close).collect();
        if let Some(r) = best(sure) {
            return Ok(Match { status: "present".into(), track_id: Some(r.id), score: 95, label: Some(r.label.clone()) });
        }
        if let Some(r) = best(same_version) {
            // Même version annoncée mais durée différente : à confirmer.
            return Ok(Match { status: "uncertain".into(), track_id: Some(r.id), score: 75, label: Some(r.label.clone()) });
        }
        let r = best(same_title).expect("non vide");
        return Ok(Match { status: "other_version".into(), track_id: Some(r.id), score: 80, label: Some(r.label.clone()) });
    }
    // 3. Approché : le meilleur candidat de la recherche tolérante, avec un score.
    let r = list.iter().find(|r| r.id == cands[0]).or(list.first());
    let Some(r) = r else { return Ok(Match::missing()) };
    let tw = words(&title);
    let rw = words(&bare_title(&r.title));
    let common = tw.iter().filter(|w| rw.contains(w)).count();
    let score = (40.0 + 50.0 * common as f64 / tw.len().max(rw.len()).max(1) as f64) as u32;
    if score >= 55 && artist_ok(r) {
        return Ok(Match { status: "uncertain".into(), track_id: Some(r.id), score, label: Some(r.label.clone()) });
    }
    Ok(Match::missing())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn db() -> Connection {
        let c = crate::db::open_in_memory().unwrap();
        c.execute("INSERT INTO volumes (id, uid, label) VALUES (1, 'v', 'v')", []).unwrap();
        c
    }

    fn add(c: &Connection, artist: &str, title: &str, version: Option<&str>, dur: i64, format: &str, isrc: Option<&str>) -> i64 {
        c.execute(
            "INSERT INTO tracks (volume_id, rel_path, file_name, format, title, version, artists, main_artist, duration_ms, isrc, bitrate)
             VALUES (1, ?1, ?1, ?2, ?3, ?4, ?5, ?5, ?6, ?7, 320000)",
            rusqlite::params![format!("{artist} {title} {version:?} {format}.x"), format, title, version, artist, dur, isrc],
        )
        .unwrap();
        c.last_insert_rowid()
    }

    fn ext(artist: &str, title: &str, version: Option<&str>, dur: i64) -> Ext {
        Ext { title: title.into(), artists: vec![artist.into()], version: version.map(String::from), duration_ms: Some(dur), isrc: None }
    }

    #[test]
    fn statuts() {
        let c = db();
        let a = add(&c, "Daft Punk", "One More Time", None, 320_000, "mp3", Some("GBDUW0000059"));
        let wav = add(&c, "Daft Punk", "One More Time", None, 320_500, "wav", None);
        let ext_v = add(&c, "Calvin Harris", "Summer", Some("Extended Mix"), 300_000, "mp3", None);
        let _ = a;
        // ISRC identique : toujours présent.
        let m = match_ext(&c, &Ext { isrc: Some("GBDUW0000059".into()), title: "Autre".into(), ..Default::default() }).unwrap();
        assert_eq!((m.status.as_str(), m.track_id), ("present", Some(a)));
        // Même titre, même version, durée proche : le meilleur fichier (WAV).
        let m = match_ext(&c, &ext("Daft Punk", "One More Time (Original Mix)", None, 321_000)).unwrap();
        assert_eq!((m.status.as_str(), m.track_id), ("present", Some(wav)));
        // Radio Edit demandée, Extended possédée : autre version.
        let m = match_ext(&c, &ext("Calvin Harris", "Summer", Some("Radio Edit"), 220_000)).unwrap();
        assert_eq!((m.status.as_str(), m.track_id), ("other_version", Some(ext_v)));
        // Faute de frappe : incertain.
        let m = match_ext(&c, &ext("Calvin Haris", "Sumer Nights", None, 200_000)).unwrap();
        assert_ne!(m.status, "present");
        // Absent.
        assert_eq!(match_ext(&c, &ext("Nobody", "Nothing Here", None, 1)).unwrap().status, "missing");
    }

    #[test]
    fn cinquante_morceaux_connus_jamais_manquants() {
        let c = db();
        let mut wanted = Vec::new();
        for i in 0..50 {
            let artist = format!("Artiste {}", ["Alpha", "Bravo", "Charlie", "Delta", "Echo"][i % 5]);
            let title = format!("Titre {} {}", ["Lumière", "Nuit", "Été", "Rivière", "Ciel"][i % 5], i);
            add(&c, &artist, &title, if i % 3 == 0 { Some("Extended Mix") } else { None }, 300_000 + i as i64, "mp3", None);
            // Écritures différentes : sans accents, majuscules, « feat. », version « Original Mix ».
            let shown = if i % 2 == 0 { title.to_uppercase() } else { crate::search::norm(&title) };
            let v = if i % 3 == 0 { Some("Extended") } else { Some("Original Mix") };
            wanted.push(Ext { title: format!("{shown} (feat. Quelqu'un)"), artists: vec![artist.clone()], version: v.map(String::from), duration_ms: Some(300_000 + i as i64 + 1500), isrc: None });
        }
        for e in &wanted {
            let m = match_ext(&c, e).unwrap();
            assert_eq!(m.status, "present", "{e:?} → {m:?}");
        }
    }

    #[test]
    fn familles_de_versions() {
        assert_eq!(version_family(Some("Original Mix")), "");
        assert_eq!(version_family(None), "");
        assert_eq!(version_family(Some("Radio Edit")), "radio");
        assert_eq!(version_family(Some("Extended Mix")), version_family(Some("extended")));
        assert_ne!(version_family(Some("Dub Mix")), "");
    }
}
