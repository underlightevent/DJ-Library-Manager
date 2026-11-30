//! Recherche universelle (lot B1) : bibliothèque, liste de téléchargement et catalogue en ligne
//! (Deezer en source principale, complété par iTunes Search). Seul le texte de la recherche
//! part sur internet. Les extraits sont cherchés au moment de l'écoute, jamais gardés.

use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;

use super::matching::{match_ext, Ext, Match};
use crate::error::AppError;
use crate::online::http::{encode, Http, NetError};
use crate::online::model::Candidate;
use crate::watch::{self, Item, ShopLink, WishItem};

/// Un résultat en ligne, avec son appariement à la bibliothèque.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineHit {
    pub item: Item,
    pub album: Option<String>,
    pub year: Option<i32>,
    pub duration_ms: Option<u64>,
    #[serde(rename = "match")]
    pub matched: Match,
    pub shops: Vec<ShopLink>,
    /// Clé de fusion des doublons (artiste, titre et version normalisés).
    pub key: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineResults {
    pub hits: Vec<OnlineHit>,
    /// Pas de réseau : seules les sections locales s'affichent.
    pub offline: bool,
}

fn to_item(c: &Candidate, source_url: Option<String>, cover: Option<String>) -> Item {
    Item {
        title: c.title.clone().unwrap_or_default(),
        artists: c.artists.clone(),
        version: c.version.clone(),
        isrc: c.isrc.clone(),
        cover_url: cover.or_else(|| c.covers.first().map(|x| x.url.clone())),
        source: c.source.clone(),
        source_url,
        kind: "track".into(),
        release_date: c.year.map(|y| y.to_string()),
        ..Default::default()
    }
}

pub fn merge_key(artists: &[String], title: &str, version: Option<&str>) -> String {
    format!(
        "{}|{}|{}",
        crate::search::norm(artists.first().map(String::as_str).unwrap_or("")),
        crate::search::norm(&watch::strip_featuring(title)),
        super::matching::version_family(version)
    )
}

/// Résultats Deezer (sans cache : ses conditions interdisent la copie locale).
pub fn deezer(http: &Http, text: &str) -> Result<Vec<(Candidate, Option<String>, Option<String>)>, NetError> {
    let v = http.get_json("deezer", &format!("https://api.deezer.com/search?q={}&limit=15", encode(text)), &[], false)?;
    Ok(parse_deezer(&v))
}

pub fn parse_deezer(v: &Value) -> Vec<(Candidate, Option<String>, Option<String>)> {
    v.get("data")
        .and_then(|d| d.as_array())
        .map(|a| {
            a.iter()
                .map(|t| {
                    let c = crate::online::deezer::parse_track(t);
                    let link = t.get("link").and_then(|x| x.as_str()).map(String::from);
                    let cover = t.get("album").and_then(|al| al.get("cover_medium")).and_then(|x| x.as_str()).map(String::from);
                    (c, link, cover)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Résultats iTunes Search (gardés 24 heures ; environ 20 appels par minute au plus).
pub fn itunes(http: &Http, text: &str) -> Result<Vec<(Candidate, Option<String>, Option<String>)>, NetError> {
    let url = format!("https://itunes.apple.com/search?media=music&entity=song&limit=15&term={}", encode(text));
    let v = http.get_json_ttl("itunes", &url, &[], 86_400)?;
    Ok(parse_itunes(&v))
}

pub fn parse_itunes(v: &Value) -> Vec<(Candidate, Option<String>, Option<String>)> {
    v.get("results")
        .and_then(|d| d.as_array())
        .map(|a| {
            a.iter()
                .map(|t| {
                    let c = crate::online::itunes::parse_track(t);
                    let link = t.get("trackViewUrl").and_then(|x| x.as_str()).map(String::from);
                    let cover = t.get("artworkUrl100").and_then(|x| x.as_str()).map(String::from);
                    (c, link, cover)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Résultats d'une source, appariés à la bibliothèque et marqués « dans la liste ».
pub fn hits(conn: &Connection, found: Vec<(Candidate, Option<String>, Option<String>)>) -> Result<Vec<OnlineHit>, AppError> {
    let mut items: Vec<Item> = found.iter().map(|(c, l, cov)| to_item(c, l.clone(), cov.clone())).collect();
    watch::mark(conn, &mut items)?;
    let mut out: Vec<OnlineHit> = Vec::new();
    for ((c, _, _), item) in found.iter().zip(items) {
        if item.title.is_empty() {
            continue;
        }
        let key = merge_key(&item.artists, &item.title, item.version.as_deref());
        if out.iter().any(|h| h.key == key) {
            continue;
        }
        let matched = match_ext(
            conn,
            &Ext { title: item.title.clone(), artists: item.artists.clone(), version: item.version.clone(), isrc: item.isrc.clone(), duration_ms: c.duration_ms.map(|d| d as i64) },
        )?;
        out.push(OnlineHit { shops: watch::shop_links(&item), album: c.album.clone(), year: c.year, duration_ms: c.duration_ms, matched, key, item });
    }
    Ok(out)
}

/// Éléments de la liste de téléchargement qui répondent à la recherche (recherche tolérante).
pub fn wishlist_hits(conn: &Connection, text: &str) -> Result<Vec<WishItem>, AppError> {
    let q = crate::search::words(text);
    if q.is_empty() {
        return Ok(vec![]);
    }
    let all = watch::wishlist_list(conn)?;
    let docs: Vec<crate::search::Doc> = all
        .iter()
        .enumerate()
        .map(|(i, w)| crate::search::Doc {
            id: i as i64,
            fields: [Some(w.item.title.clone()), Some(w.item.artists.join(", ")), None, w.item.version.clone(), w.item.label.clone(), None, None],
        })
        .collect();
    let idx = crate::search::Index::build(docs);
    Ok(idx.search_ids(text).into_iter().filter_map(|i| all.get(i as usize).cloned()).take(10).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reponses_enregistrees_et_fusion() {
        let dz: Value = serde_json::from_str(
            r#"{"data":[{"id":1,"title":"One More Time","title_short":"One More Time","duration":320,"link":"https://www.deezer.com/track/1",
                "artist":{"name":"Daft Punk"},"album":{"title":"Discovery","cover_medium":"https://e/c.jpg"}}]}"#,
        )
        .unwrap();
        let it: Value = serde_json::from_str(
            r#"{"results":[{"trackId":2,"trackName":"One More Time","artistName":"Daft Punk","collectionName":"Discovery","trackTimeMillis":320000,
                "releaseDate":"2001-03-12T08:00:00Z","trackViewUrl":"https://music.apple.com/x"}]}"#,
        )
        .unwrap();
        let a = parse_deezer(&dz);
        let b = parse_itunes(&it);
        assert_eq!(a[0].1.as_deref(), Some("https://www.deezer.com/track/1"));
        let ka = merge_key(&a[0].0.artists, a[0].0.title.as_deref().unwrap(), a[0].0.version.as_deref());
        let kb = merge_key(&b[0].0.artists, b[0].0.title.as_deref().unwrap(), b[0].0.version.as_deref());
        assert_eq!(ka, kb, "même morceau sur les deux sources : fusionné");
        let c = crate::db::open_in_memory().unwrap();
        c.execute("INSERT INTO volumes (id, uid, label) VALUES (1, 'v', 'v')", []).unwrap();
        c.execute(
            "INSERT INTO tracks (volume_id, rel_path, file_name, format, title, artists, main_artist, duration_ms) VALUES (1, 'a.mp3', 'a.mp3', 'mp3', 'One More Time', 'Daft Punk', 'Daft Punk', 320500)",
            [],
        )
        .unwrap();
        let h = hits(&c, a.into_iter().chain(b).collect()).unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].matched.status, "present");
    }
}
