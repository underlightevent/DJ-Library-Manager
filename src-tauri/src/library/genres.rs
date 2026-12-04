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
    rename_in_tree(conn, old.trim(), &kept)?;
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

// =====================================================================
// Arborescence des genres (lot A3)
// =====================================================================
//
// L'arbre n'existe que dans l'application (le fichier garde son genre précis). Il est rangé
// dans le réglage partagé « genre_tree » (enfant → parent, JSON) : il suit sur les autres
// ordinateurs par la bibliothèque partagée. Les propositions refusées sont dans
// « genre_refused ». Trois niveaux au plus : famille, genre, sous-genre.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub const TREE_KEY: &str = "genre_tree";
pub const REFUSED_KEY: &str = "genre_refused";
const MAX_DEPTH: usize = 3;
const DEFAULT_TAXONOMY: &str = include_str!("../../resources/genre_taxonomy.json");

fn fold(s: &str) -> String {
    crate::search::norm(s)
}

fn read_json<T: serde::de::DeserializeOwned + Default>(conn: &Connection, key: &str) -> T {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}

fn write_json<T: Serialize>(conn: &Connection, key: &str, v: &T) -> Result<(), AppError> {
    let s = serde_json::to_string(v).map_err(|e| AppError::InvalidSetting(e.to_string()))?;
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, unixepoch())
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, s],
    )?;
    Ok(())
}

/// Arbre : genre → parent (écritures du catalogue).
pub fn tree(conn: &Connection) -> BTreeMap<String, String> {
    read_json(conn, TREE_KEY)
}

fn refused(conn: &Connection) -> HashSet<String> {
    read_json::<Vec<String>>(conn, REFUSED_KEY).into_iter().collect()
}

fn pair_key(genre: &str, parent: &str) -> String {
    format!("{}>{}", fold(genre), fold(parent))
}

/// Parent d'un genre (sans tenir compte des majuscules ni des accents).
fn parent_of<'a>(t: &'a BTreeMap<String, String>, g: &str) -> Option<&'a String> {
    let f = fold(g);
    t.iter().find(|(k, _)| fold(k) == f).map(|(_, v)| v)
}

fn depth(t: &BTreeMap<String, String>, g: &str) -> usize {
    let mut d = 1;
    let mut cur = g.to_string();
    while let Some(p) = parent_of(t, &cur) {
        d += 1;
        cur = p.clone();
        if d > 10 {
            break;
        }
    }
    d
}

/// Hauteur du sous-arbre d'un genre (1 : pas d'enfant).
fn height(t: &BTreeMap<String, String>, g: &str) -> usize {
    let f = fold(g);
    1 + t.iter().filter(|(_, p)| fold(p) == f).map(|(c, _)| height(t, c)).max().unwrap_or(0)
}

/// Le genre et tous ses descendants (écritures telles qu'elles sont dans l'arbre).
pub fn descendants(t: &BTreeMap<String, String>, g: &str) -> Vec<String> {
    let mut out = vec![g.to_string()];
    let mut i = 0;
    while i < out.len() {
        let f = fold(&out[i]);
        for (c, p) in t {
            if fold(p) == f && !out.iter().any(|o| fold(o) == fold(c)) {
                out.push(c.clone());
            }
        }
        i += 1;
    }
    out
}

/// Genres à chercher pour un filtre : chaque genre choisi, avec ses sous-genres si demandé.
pub fn expand(conn: &Connection, names: &[String], with_sub: bool) -> Vec<String> {
    if !with_sub {
        return names.to_vec();
    }
    let t = tree(conn);
    let mut out: Vec<String> = Vec::new();
    for n in names {
        for d in descendants(&t, n) {
            if !out.iter().any(|o| o.eq_ignore_ascii_case(&d)) {
                out.push(d);
            }
        }
    }
    out
}

/// Rattache (ou détache, `None`) un genre. Refuse une boucle et plus de trois niveaux.
pub fn set_parent(conn: &Connection, genre: &str, parent: Option<&str>) -> Result<(), AppError> {
    let mut t = tree(conn);
    let g = add(conn, genre)?;
    t.retain(|k, _| fold(k) != fold(&g));
    if let Some(p) = parent {
        let p = add(conn, p)?;
        if descendants(&t, &g).iter().any(|d| fold(d) == fold(&p)) {
            return Err(AppError::InvalidSetting("genre_loop".into()));
        }
        if depth(&t, &p) + height(&t, &g) > MAX_DEPTH {
            return Err(AppError::InvalidSetting("genre_depth".into()));
        }
        t.insert(g, p);
    }
    write_json(conn, TREE_KEY, &t)
}

/// Un nœud de l'arbre affiché.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GenreNode {
    pub name: String,
    pub parent: Option<String>,
    /// Morceaux de ce genre exactement.
    pub count: i64,
    /// Morceaux de ce genre et de ses sous-genres.
    pub total: i64,
}

pub fn nodes(conn: &Connection) -> Result<Vec<GenreNode>, AppError> {
    let t = tree(conn);
    // Les genres de l'arbre partagé entrent au catalogue.
    for (c, p) in &t {
        conn.execute("INSERT OR IGNORE INTO genres (name) VALUES (?1)", [c])?;
        conn.execute("INSERT OR IGNORE INTO genres (name) VALUES (?1)", [p])?;
    }
    let flat = list(conn)?;
    let counts: HashMap<String, i64> = flat.iter().map(|g| (fold(&g.name), g.count)).collect();
    Ok(flat
        .iter()
        .map(|g| {
            let total = descendants(&t, &g.name).iter().map(|d| counts.get(&fold(d)).copied().unwrap_or(0)).sum();
            GenreNode { name: g.name.clone(), parent: parent_of(&t, &g.name).cloned(), count: g.count, total }
        })
        .collect())
}

// ---------- Propositions de rattachement ----------

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub genre: String,
    pub parent: String,
    /// « taxonomy » (taxonomie de départ) ou « name » (le nom contient celui du parent).
    pub reason: String,
    /// Morceaux du genre.
    pub count: i64,
}

/// Taxonomie de départ : copiée dans le dossier de l'application au premier usage, puis lue
/// depuis ce fichier (modifiable). Renvoie genre → parent.
pub fn taxonomy(data_dir: Option<&Path>) -> HashMap<String, String> {
    let text = data_dir
        .map(|d| d.join("genre_taxonomy.json"))
        .and_then(|p| {
            if !p.exists() {
                let _ = std::fs::write(&p, DEFAULT_TAXONOMY);
            }
            std::fs::read_to_string(p).ok()
        })
        .unwrap_or_else(|| DEFAULT_TAXONOMY.to_string());
    let v: serde_json::Value = serde_json::from_str(&text).or_else(|_| serde_json::from_str(DEFAULT_TAXONOMY)).unwrap_or_default();
    let mut out = HashMap::new();
    fn walk(parent: Option<&str>, v: &serde_json::Value, out: &mut HashMap<String, String>) {
        match v {
            serde_json::Value::Object(m) => {
                for (k, child) in m {
                    if k.starts_with('_') {
                        continue;
                    }
                    if let Some(p) = parent {
                        out.entry(k.clone()).or_insert_with(|| p.to_string());
                    }
                    walk(Some(k), child, out);
                }
            }
            serde_json::Value::Array(a) => {
                for x in a.iter().filter_map(|x| x.as_str()) {
                    if let Some(p) = parent {
                        out.entry(x.to_string()).or_insert_with(|| p.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    walk(None, &v, &mut out);
    out
}

/// Propositions : genres de la bibliothèque sans parent, rattachés d'après la taxonomie de
/// départ, sinon d'après leur nom (« Afro House » sous « House »). Les refus ne reviennent pas.
pub fn proposals(conn: &Connection, data_dir: Option<&Path>) -> Result<Vec<Proposal>, AppError> {
    let t = tree(conn);
    let refused = refused(conn);
    let tax = taxonomy(data_dir);
    let tax_f: HashMap<String, &String> = tax.iter().map(|(k, v)| (fold(k), v)).collect();
    // Genres connus : catalogue et morceaux.
    let mut known: Vec<(String, i64)> = list(conn)?.into_iter().map(|g| (g.name, g.count)).collect();
    {
        let mut st = conn.prepare(
            "SELECT trim(genre), COUNT(*) FROM tracks WHERE genre IS NOT NULL AND trim(genre) != '' AND status != 'quarantined'
             GROUP BY trim(genre) COLLATE NOCASE",
        )?;
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
            let (g, n) = r?;
            if !known.iter().any(|(k, _)| fold(k) == fold(&g)) {
                known.push((g, n));
            }
        }
    }
    let known_names: Vec<String> = known.iter().map(|(k, _)| k.clone()).collect();
    let spelled = |name: &str| known_names.iter().find(|k| fold(k) == fold(name)).cloned().unwrap_or_else(|| name.to_string());
    let mut out = Vec::new();
    for (g, count) in &known {
        if parent_of(&t, g).is_some() {
            continue;
        }
        let fg = fold(g);
        let by_tax = tax_f.get(&fg).map(|p| (spelled(p), "taxonomy"));
        let by_name = || {
            // Le plus long genre connu (ou de la taxonomie) qui termine ou commence le nom.
            known_names
                .iter()
                .chain(tax.keys())
                .chain(tax.values())
                .map(|p| (p, fold(p)))
                .filter(|(_, fp)| !fp.is_empty() && *fp != fg && (fg.ends_with(&format!(" {fp}")) || fg.starts_with(&format!("{fp} "))))
                .max_by_key(|(_, fp)| fp.len())
                .map(|(p, _)| (spelled(p), "name"))
        };
        let Some((parent, reason)) = by_tax.or_else(by_name) else { continue };
        if refused.contains(&pair_key(g, &parent)) {
            continue;
        }
        // Pas de boucle ni de quatrième niveau.
        if descendants(&t, g).iter().any(|d| fold(d) == fold(&parent)) || depth(&t, &parent) + height(&t, g) > MAX_DEPTH {
            continue;
        }
        out.push(Proposal { genre: g.clone(), parent, reason: reason.into(), count: *count });
    }
    out.sort_by(|a, b| a.parent.to_lowercase().cmp(&b.parent.to_lowercase()).then(a.genre.to_lowercase().cmp(&b.genre.to_lowercase())));
    Ok(out)
}

pub fn refuse(conn: &Connection, genre: &str, parent: &str) -> Result<(), AppError> {
    let mut r: Vec<String> = read_json(conn, REFUSED_KEY);
    let k = pair_key(genre, parent);
    if !r.contains(&k) {
        r.push(k);
    }
    write_json(conn, REFUSED_KEY, &r)
}

/// Garde l'arbre à jour quand un genre est renommé ou fusionné.
fn rename_in_tree(conn: &Connection, old: &str, new: &str) -> Result<(), AppError> {
    let t = tree(conn);
    let fo = fold(old);
    if !t.iter().any(|(c, p)| fold(c) == fo || fold(p) == fo) {
        return Ok(());
    }
    let mut n = BTreeMap::new();
    for (c, p) in t {
        let c = if fold(&c) == fo { new.to_string() } else { c };
        let p = if fold(&p) == fo { new.to_string() } else { p };
        if fold(&c) != fold(&p) {
            n.entry(c).or_insert(p);
        }
    }
    write_json(conn, TREE_KEY, &n)
}

/// Export de l'arbre (JSON lisible : genre → parent).
pub fn export_tree(conn: &Connection) -> Result<String, AppError> {
    serde_json::to_string_pretty(&serde_json::json!({ "format": "dj-library-manager/genre-tree", "version": 1, "tree": tree(conn) }))
        .map_err(|e| AppError::InvalidSetting(e.to_string()))
}

/// Import d'un arbre exporté : chaque rattachement valide est appliqué. Renvoie leur nombre.
pub fn import_tree(conn: &Connection, json: &str) -> Result<usize, AppError> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| AppError::InvalidSetting("genre_tree_file".into()))?;
    let m = v.get("tree").and_then(|x| x.as_object()).ok_or_else(|| AppError::InvalidSetting("genre_tree_file".into()))?;
    let mut n = 0;
    for (c, p) in m {
        if let Some(p) = p.as_str() {
            if set_parent(conn, c, Some(p)).is_ok() {
                n += 1;
            }
        }
    }
    Ok(n)
}

fn data_dir_of(lib: &crate::library::Library) -> Option<std::path::PathBuf> {
    lib.db_path().parent().map(|p| p.to_path_buf())
}

#[tauri::command]
pub async fn genre_tree(state: State<'_, AppState>) -> Result<Vec<GenreNode>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || nodes(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
pub async fn genre_set_parent(state: State<'_, AppState>, genre: String, parent: Option<String>) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || set_parent(&db::open_worker(lib.db_path())?, &genre, parent.as_deref())).await
}

#[tauri::command]
pub async fn genre_proposals(state: State<'_, AppState>) -> Result<Vec<Proposal>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || proposals(&db::open_worker(lib.db_path())?, data_dir_of(&lib).as_deref())).await
}

/// Accepte des propositions (genre, parent).
#[tauri::command]
pub async fn genre_accept(state: State<'_, AppState>, pairs: Vec<(String, String)>) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    blocking(move || {
        let c = db::open_worker(lib.db_path())?;
        let mut n = 0;
        for (g, p) in pairs {
            if set_parent(&c, &g, Some(&p)).is_ok() {
                n += 1;
            }
        }
        Ok(n)
    })
    .await
}

#[tauri::command]
pub async fn genre_refuse(state: State<'_, AppState>, genre: String, parent: String) -> Result<(), AppError> {
    let lib = state.library()?.clone();
    blocking(move || refuse(&db::open_worker(lib.db_path())?, &genre, &parent)).await
}

#[tauri::command]
pub async fn genre_tree_export(state: State<'_, AppState>) -> Result<String, AppError> {
    let lib = state.library()?.clone();
    blocking(move || export_tree(&db::open_worker(lib.db_path())?)).await
}

#[tauri::command]
pub async fn genre_tree_import(state: State<'_, AppState>, json: String) -> Result<usize, AppError> {
    let lib = state.library()?.clone();
    blocking(move || import_tree(&db::open_worker(lib.db_path())?, &json)).await
}

#[cfg(test)]
mod tree_tests {
    use super::*;

    fn conn() -> Connection {
        let mut c = Connection::open_in_memory().unwrap();
        crate::db::migrate(&mut c).unwrap();
        c.execute("INSERT INTO volumes (id, uid, label) VALUES (1, 'v', 'v')", []).unwrap();
        for (i, g) in ["House", "Deep House", "Tech House", "Afro House", "Techno", "Hard Techno", "Hip-Hop", "Deep House"].iter().enumerate() {
            c.execute(
                "INSERT INTO tracks (volume_id, rel_path, file_name, format, genre) VALUES (1, ?1, ?1, 'mp3', ?2)",
                params![format!("f{i}.mp3"), g],
            )
            .unwrap();
        }
        c
    }

    #[test]
    fn propositions_sur_validation() {
        let c = conn();
        let p = proposals(&c, None).unwrap();
        let has = |g: &str, parent: &str| p.iter().any(|x| x.genre == g && x.parent == parent);
        assert!(has("Afro House", "House") && has("Deep House", "House") && has("Hard Techno", "Techno"));
        // Rien n'est rattaché sans validation.
        assert!(tree(&c).is_empty());
        // Refus mémorisé : la proposition ne revient pas.
        refuse(&c, "Afro House", "House").unwrap();
        assert!(!proposals(&c, None).unwrap().iter().any(|x| x.genre == "Afro House"));
        set_parent(&c, "Deep House", Some("House")).unwrap();
        assert!(!proposals(&c, None).unwrap().iter().any(|x| x.genre == "Deep House"));
        // Un nouveau genre arrivé par une édition déclenche une proposition.
        c.execute("UPDATE tracks SET genre = 'Melodic Techno' WHERE rel_path = 'f6.mp3'", []).unwrap();
        assert!(proposals(&c, None).unwrap().iter().any(|x| x.genre == "Melodic Techno" && x.parent == "Techno"));
    }

    #[test]
    fn descendants_boucles_et_niveaux() {
        let c = conn();
        set_parent(&c, "Deep House", Some("House")).unwrap();
        set_parent(&c, "Tech House", Some("House")).unwrap();
        set_parent(&c, "Afro House", Some("House")).unwrap();
        let mut e = expand(&c, &["house".into()], true);
        e.sort();
        assert_eq!(e, ["Afro House", "Deep House", "Tech House", "house"]);
        assert_eq!(expand(&c, &["House".into()], false), ["House"]);
        assert!(set_parent(&c, "House", Some("Deep House")).is_err(), "boucle refusée");
        set_parent(&c, "House", Some("Electronic")).unwrap();
        assert!(set_parent(&c, "Electronic", Some("Musique")).is_err(), "quatre niveaux refusés");
        let n = nodes(&c).unwrap();
        let house = n.iter().find(|x| x.name == "House").unwrap();
        assert_eq!((house.count, house.total), (1, 5));
        // Renommer garde l'arbre ; export puis import.
        rename(&c, "Deep House", "Deep-House").unwrap();
        assert_eq!(tree(&c).get("Deep-House").map(String::as_str), Some("House"));
        let json = export_tree(&c).unwrap();
        c.execute("DELETE FROM settings WHERE key = ?1", [TREE_KEY]).unwrap();
        assert_eq!(import_tree(&c, &json).unwrap(), 4);
    }

    #[test]
    fn taxonomie_de_depart() {
        let t = taxonomy(None);
        assert_eq!(t.get("Deep House").map(String::as_str), Some("House"));
        assert_eq!(t.get("Goa Trance").map(String::as_str), Some("Psytrance"));
    }
}

// ---------- Genre le plus proche du catalogue ----------

/// Genre du catalogue le plus proche d'un genre venu d'ailleurs (recherche en ligne, saisie) :
/// 1. même nom (sans majuscules, accents ni ponctuation : « Drum & Bass » = « drum and bass ») ;
/// 2. un parent dans l'arborescence du catalogue ou dans la taxonomie de départ
///    (« Afro House » → « House ») ;
/// 3. un genre du catalogue contenu dans le nom, mot entier, le plus long (« Melodic Techno
///    Peak » → « Melodic Techno ») ;
/// 4. sinon des mots en commun (au moins la moitié).
/// `None` si rien n'est assez proche : le genre n'est alors jamais écrit.
pub fn nearest_in(catalog: &[String], tree: &BTreeMap<String, String>, tax: &HashMap<String, String>, input: &str) -> Option<String> {
    let key = |s: &str| fold(&s.replace('&', " and ").replace(['\'', '’'], " ")).replace(" n ", " and ");
    let k = key(input);
    if k.is_empty() || catalog.is_empty() {
        return None;
    }
    let in_cat = |name: &str| {
        let kn = key(name);
        catalog.iter().find(|c| key(c) == kn).cloned()
    };
    if let Some(c) = in_cat(input) {
        return Some(c);
    }
    // Parents : d'abord l'arborescence de l'utilisateur, puis la taxonomie de départ.
    let tax_k: HashMap<String, &String> = tax.iter().map(|(g, p)| (key(g), p)).collect();
    let tree_k: HashMap<String, &String> = tree.iter().map(|(g, p)| (key(g), p)).collect();
    let mut cur = k.clone();
    for _ in 0..6 {
        let Some(p) = tree_k.get(&cur).or_else(|| tax_k.get(&cur)) else { break };
        if let Some(c) = in_cat(p) {
            return Some(c);
        }
        cur = key(p);
    }
    // Genre du catalogue contenu dans le nom (mots entiers), le plus long.
    let padded = format!(" {k} ");
    if let Some(c) = catalog.iter().filter(|c| padded.contains(&format!(" {} ", key(c)))).max_by_key(|c| key(c).len()) {
        return Some(c.clone());
    }
    // Mots en commun.
    let words: HashSet<&str> = k.split(' ').filter(|w| w.len() > 2 && *w != "and" && *w != "music").collect();
    if words.is_empty() {
        return None;
    }
    catalog
        .iter()
        .filter_map(|c| {
            let kc = key(c);
            let cw: HashSet<&str> = kc.split(' ').filter(|w| w.len() > 2 && *w != "and" && *w != "music").collect();
            let common = words.intersection(&cw).count();
            let union = words.union(&cw).count().max(1);
            (common * 2 >= union && common > 0).then_some((common * 1000 / union, std::cmp::Reverse(kc.len()), c.clone()))
        })
        .max()
        .map(|(_, _, c)| c)
}

/// Genre le plus proche dans le catalogue de la base (voir `nearest_in`).
pub fn nearest(conn: &Connection, data_dir: Option<&Path>, input: &str) -> Option<String> {
    let catalog: Vec<String> = list(conn).ok()?.into_iter().map(|g| g.name).collect();
    nearest_in(&catalog, &tree(conn), &taxonomy(data_dir), input)
}

#[tauri::command]
pub async fn genre_nearest(state: State<'_, AppState>, input: String) -> Result<Option<String>, AppError> {
    let lib = state.library()?.clone();
    blocking(move || Ok(nearest(&db::open_worker(lib.db_path())?, data_dir_of(&lib).as_deref(), &input))).await
}

#[cfg(test)]
mod nearest_tests {
    use super::*;

    #[test]
    fn genre_le_plus_proche_du_catalogue() {
        let cat: Vec<String> = ["House", "Melodic Techno", "Techno", "Drum & Bass", "Hip-Hop", "Trance"].iter().map(|s| s.to_string()).collect();
        let tax = taxonomy(None);
        let tree = BTreeMap::new();
        let n = |s: &str| nearest_in(&cat, &tree, &tax, s);
        assert_eq!(n("house").as_deref(), Some("House"));
        assert_eq!(n("Drum and Bass").as_deref(), Some("Drum & Bass"));
        assert_eq!(n("Drum'n'Bass").as_deref(), Some("Drum & Bass"));
        assert_eq!(n("Hip Hop").as_deref(), Some("Hip-Hop"));
        assert_eq!(n("Afro House").as_deref(), Some("House"), "parent de la taxonomie");
        assert_eq!(n("Melodic Techno Peak Time").as_deref(), Some("Melodic Techno"), "le plus long contenu");
        assert_eq!(n("Classical"), None, "rien de proche : jamais écrit");
        assert_eq!(nearest_in(&[], &tree, &tax, "House"), None, "catalogue vide");
        // L'arborescence de l'utilisateur passe avant la taxonomie.
        let mut t = BTreeMap::new();
        t.insert("Afro House".to_string(), "Trance".to_string());
        assert_eq!(nearest_in(&cat, &t, &tax, "Afro House").as_deref(), Some("Trance"));
    }
}
