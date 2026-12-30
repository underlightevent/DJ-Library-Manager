//! Recherche, tri et filtres du tableau des morceaux.
//!
//! Le tableau ne charge pas 100 000 morceaux d'un coup : il demande d'abord la
//! liste ordonnée des identifiants (rapide), puis les lignes visibles par paquets.

use std::collections::HashMap;
use std::path::PathBuf;

use rusqlite::{params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::AppError;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Query {
    pub search: String,
    pub formats: Vec<String>,
    pub no_cover: bool,
    pub min_rating: u8,
    /// "ok", "missing", "unreadable", "problems" (illisibles + manquants)
    pub status: Option<String>,
    pub root_id: Option<i64>,
    /// Dossier (chemin relatif au volume) : morceaux de ce dossier et de ses sous-dossiers.
    pub folder: Option<(i64, String)>,
    /// Compteur du tableau de bord « Santé de la bibliothèque » (no_cover, suspect…).
    pub health: Option<String>,
    /// Playlist ou filtre intelligent.
    pub playlist: Option<i64>,
    /// Morceaux présents dans Rekordbox (badge) ; « reload » : à recharger dans Rekordbox.
    pub rekordbox: Option<String>,
    /// Étiquette personnelle (phase 6).
    pub tag: Option<i64>,
    /// Historique de jeu : « never » (jamais joué) ou « recent » (joué ces 30 derniers jours).
    pub played: Option<String>,
    pub sort: Vec<SortKey>,
    // ---------- Filtres rapides (lot A4) ----------
    pub years: Option<Range>,
    pub genres: Vec<String>,
    pub genres_not: Vec<String>,
    /// Décoche « Inclure les sous-genres ».
    pub genre_no_sub: bool,
    /// Codes ISO 639-1 (« fr », « en »…).
    pub languages: Vec<String>,
    pub languages_not: Vec<String>,
    pub bpm: Option<Range>,
    /// Clés Camelot (« 8A »…).
    pub keys: Vec<String>,
    pub energy: Option<Range>,
    /// Durée en secondes.
    pub duration: Option<Range>,
    pub formats_not: Vec<String>,
    pub has_cover: bool,
    /// Qualité suspecte (vrai) ou non suspecte (faux).
    pub suspect: Option<bool>,
    /// Complétés en ligne et validés (vrai), ou pas encore (faux).
    pub online_done: Option<bool>,
    /// Ajoutés ces N derniers jours.
    pub added_days: Option<i64>,
    /// Pas joués depuis N jours.
    pub not_played_days: Option<i64>,
    pub artists: Vec<String>,
    pub artists_not: Vec<String>,
}

/// Plage de valeurs (bornes comprises ; borne absente : pas de limite).
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
pub struct Range {
    pub min: Option<f64>,
    pub max: Option<f64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SortKey {
    pub field: String,
    #[serde(default)]
    pub desc: bool,
}

/// Colonne SQL de chaque champ triable (liste fermée : aucune injection possible).
fn sort_column(field: &str) -> Option<&'static str> {
    Some(match field {
        "title" => "t.title COLLATE NOCASE",
        "version" => "t.version COLLATE NOCASE",
        "mainArtist" => "t.main_artist COLLATE NOCASE",
        "artists" => "t.artists COLLATE NOCASE",
        "latin" => "t.latin COLLATE NOCASE",
        "album" => "t.album COLLATE NOCASE",
        "year" => "t.year",
        "genre" => "t.genre COLLATE NOCASE",
        "bpm" => "t.bpm",
        "key" => "t.musical_key",
        "rating" => "t.rating",
        "format" => "t.format",
        "quality" => "t.bitrate",
        "duration" => "t.duration_ms",
        "fileName" => "t.file_name COLLATE NOCASE",
        "added" => "coalesce(t.added_at, 0)",
        "language" => "t.languages COLLATE NOCASE",
        "plays" => "(SELECT count(*) FROM plays p WHERE p.track_id = t.id)",
        "lastPlayed" => "(SELECT max(played_at) FROM plays p WHERE p.track_id = t.id)",
        "lufs" => "(SELECT lufs FROM loudness l WHERE l.track_id = t.id)",
        "energy" => "(SELECT energy FROM analysis a WHERE a.track_id = t.id)",
        "onlineDone" => "(SELECT count(*) FROM online_results o WHERE o.track_id = t.id AND o.done_at IS NOT NULL)",
        _ => return None,
    })
}

/// Conditions SQL d'une requête (modèle de filtres commun, lot A4) : réutilisées par le
/// tableau, les compteurs des filtres, les filtres intelligents enregistrés, la recherche en
/// langage courant et le générateur de set list.
pub struct Cond {
    /// Morceaux trouvés par la recherche texte, du plus pertinent au moins pertinent (JSON).
    pub ranked: Option<String>,
    pub wheres: Vec<String>,
    pub args: Vec<rusqlite::types::Value>,
    /// Compteur de santé calculé hors SQL.
    pub computed: Option<std::collections::HashSet<i64>>,
    pub playlist_order: Option<i64>,
    /// La recherche texte ne trouve rien : aucun morceau.
    pub empty: bool,
}

impl Cond {
    /// Condition unique (pour un filtre intelligent) et ses paramètres.
    pub fn single(self) -> (String, Vec<rusqlite::types::Value>) {
        let mut parts = Vec::new();
        let mut args = Vec::new();
        if self.empty {
            return ("0".into(), args);
        }
        if let Some(r) = self.ranked {
            parts.push("t.id IN (SELECT value FROM json_each(?))".to_string());
            args.push(r.into());
        }
        parts.extend(self.wheres);
        args.extend(self.args);
        if parts.is_empty() {
            return ("1".into(), args);
        }
        (parts.join(" AND "), args)
    }
}

fn range_sql(col: &str, r: &Option<Range>, wheres: &mut Vec<String>, args: &mut Vec<rusqlite::types::Value>) {
    let Some(r) = r else { return };
    if let Some(min) = r.min {
        wheres.push(format!("{col} >= ?"));
        args.push(min.into());
    }
    if let Some(max) = r.max {
        wheres.push(format!("{col} <= ?"));
        args.push(max.into());
    }
}

/// Clé Camelot d'une tonalité telle qu'elle est rangée (« Am » ou « 8A »).
pub fn camelot_of(raw: &str) -> Option<String> {
    crate::tags::text::normalize_key(raw).and_then(|k| crate::tags::text::to_camelot(&k))
}

/// Valeurs brutes de tonalité de la bibliothèque qui correspondent à des clés Camelot.
fn raw_keys(conn: &Connection, camelot: &[String]) -> Result<Vec<String>, AppError> {
    let want: Vec<String> = camelot.iter().map(|k| k.trim().to_uppercase()).collect();
    let mut st = conn.prepare("SELECT DISTINCT musical_key FROM tracks WHERE musical_key IS NOT NULL AND musical_key != ''")?;
    let all = st.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
    Ok(all.into_iter().filter(|k| camelot_of(k).map(|c| want.contains(&c.to_uppercase())).unwrap_or(false)).collect())
}

fn in_list(col: &str, values: &[String], not: bool, wheres: &mut Vec<String>, args: &mut Vec<rusqlite::types::Value>) {
    if values.is_empty() {
        return;
    }
    let marks = vec!["?"; values.len()].join(",");
    if not {
        wheres.push(format!("coalesce({col}, '') NOT IN ({marks})"));
    } else {
        wheres.push(format!("{col} IN ({marks})"));
    }
    for v in values {
        args.push(v.to_lowercase().into());
    }
}

/// Construit les conditions d'une requête ; `skip` : filtre ignoré (compteurs des valeurs
/// d'un filtre, calculés selon les autres filtres actifs).
pub fn conditions(conn: &Connection, q: &Query, skip: &str) -> Result<Cond, AppError> {
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    let mut wheres: Vec<String> = Vec::new();
    let mut c = Cond { ranked: None, wheres: vec![], args: vec![], computed: None, playlist_order: None, empty: false };

    // Recherche tolérante (lot A2) : l'index donne les morceaux du plus pertinent au moins
    // pertinent ; la requête garde cet ordre quand aucun tri n'est choisi.
    if !crate::search::words(&q.search).is_empty() {
        let found = crate::search::index(conn)?.search(&q.search).ids;
        if found.is_empty() {
            c.empty = true;
            return Ok(c);
        }
        c.ranked = Some(serde_json::to_string(&found).unwrap_or_else(|_| "[]".into()));
    }
    if skip != "formats" {
        in_list("lower(t.format)", &q.formats, false, &mut wheres, &mut args);
        in_list("lower(t.format)", &q.formats_not, true, &mut wheres, &mut args);
    }
    if q.no_cover {
        wheres.push("t.cover_count = 0".into());
    }
    if q.has_cover {
        wheres.push("t.cover_count > 0".into());
    }
    if q.min_rating > 0 && skip != "rating" {
        wheres.push("t.rating >= ?".into());
        args.push((q.min_rating as i64).into());
    }
    match q.status.as_deref() {
        Some("problems") => wheres.push("t.status IN ('missing', 'unreadable')".into()),
        Some(s) => {
            wheres.push("t.status = ?".into());
            args.push(s.to_string().into());
        }
        // Les morceaux en quarantaine n'apparaissent que dans l'écran Quarantaine.
        // Les fichiers introuvables non plus (écran Quarantaine › Fichiers introuvables),
        // sauf pour le compteur « fichiers manquants » de la Santé.
        None if q.health.as_deref() == Some("missing") => wheres.push("t.status != 'quarantined'".into()),
        None => wheres.push("t.status NOT IN ('quarantined', 'missing')".into()),
    }
    if let Some(root) = q.root_id {
        wheres.push("t.root_id = ?".into());
        args.push(root.into());
    }
    if let Some(key) = &q.health {
        match crate::quality::health_sql(key, crate::quality::low_bitrate_setting(conn), crate::quality::min_cover_setting(conn)) {
            Some(cond) => wheres.push(format!("({cond})")),
            None => {
                c.computed = Some(crate::quality::computed_ids(conn, key)?.unwrap_or_default().into_iter().collect());
            }
        }
    }
    if let Some(pid) = q.playlist {
        let p = crate::playlists::get(conn, pid)?;
        if p.kind == "smart" {
            let (cond, a) = crate::playlists::rules_sql(conn, &p.rules.unwrap_or_default())?;
            wheres.push(format!("({cond})"));
            args.extend(a);
        } else {
            wheres.push("t.id IN (SELECT track_id FROM playlist_tracks WHERE playlist_id = ?)".into());
            args.push(pid.into());
            c.playlist_order = Some(pid);
        }
    }
    match q.rekordbox.as_deref() {
        Some("reload") => wheres.push("t.id IN (SELECT track_id FROM rekordbox_reload)".into()),
        Some("in") => wheres.push("t.id IN (SELECT track_id FROM rekordbox_tracks)".into()),
        Some("out") => wheres.push("t.id NOT IN (SELECT track_id FROM rekordbox_tracks)".into()),
        _ => {}
    }
    if let Some(tag) = q.tag {
        wheres.push("t.id IN (SELECT track_id FROM track_user_tags WHERE tag_id = ?)".into());
        args.push(tag.into());
    }
    if skip != "played" {
        match q.played.as_deref() {
            Some("never") => wheres.push("t.id NOT IN (SELECT track_id FROM plays)".into()),
            Some("recent") => wheres.push("t.id IN (SELECT track_id FROM plays WHERE played_at >= date('now', '-30 days'))".into()),
            _ => {}
        }
        if let Some(d) = q.not_played_days {
            wheres.push(format!("t.id NOT IN (SELECT track_id FROM plays WHERE played_at >= date('now', '-{} days'))", d.max(0)));
        }
    }
    if let Some((vol, folder)) = &q.folder {
        wheres.push("t.volume_id = ? AND substr(t.rel_path, 1, length(?)) = ?".into());
        let prefix = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        args.push((*vol).into());
        args.push(prefix.clone().into());
        args.push(prefix.into());
    }
    // ---------- Filtres rapides (lot A4) ----------
    if skip != "years" {
        range_sql("t.year", &q.years, &mut wheres, &mut args);
    }
    if skip != "genres" {
        // Genre choisi : ses sous-genres compris (arbre du lot A3), sauf si décoché.
        let with_sub = !q.genre_no_sub;
        let inc = crate::library::genres::expand(conn, &q.genres, with_sub);
        let exc = crate::library::genres::expand(conn, &q.genres_not, with_sub);
        in_list("lower(trim(t.genre))", &inc, false, &mut wheres, &mut args);
        in_list("lower(trim(t.genre))", &exc, true, &mut wheres, &mut args);
    }
    if skip != "languages" {
        if !q.languages.is_empty() {
            let parts: Vec<String> = q.languages.iter().map(|_| "(',' || coalesce(t.languages, '') || ',') LIKE ?".to_string()).collect();
            wheres.push(format!("({})", parts.join(" OR ")));
            for l in &q.languages {
                args.push(format!("%,{},%", l.to_lowercase()).into());
            }
        }
        for l in &q.languages_not {
            wheres.push("(',' || coalesce(t.languages, '') || ',') NOT LIKE ?".into());
            args.push(format!("%,{},%", l.to_lowercase()).into());
        }
    }
    if skip != "bpm" {
        range_sql("t.bpm", &q.bpm, &mut wheres, &mut args);
    }
    if skip != "keys" && !q.keys.is_empty() {
        let raw = raw_keys(conn, &q.keys)?;
        if raw.is_empty() {
            wheres.push("0".into());
        } else {
            let marks = vec!["?"; raw.len()].join(",");
            wheres.push(format!("t.musical_key IN ({marks})"));
            args.extend(raw.into_iter().map(Into::into));
        }
    }
    if skip != "energy" {
        range_sql("(SELECT energy FROM analysis a WHERE a.track_id = t.id)", &q.energy, &mut wheres, &mut args);
    }
    if skip != "duration" {
        range_sql("(t.duration_ms / 1000.0)", &q.duration, &mut wheres, &mut args);
    }
    match q.suspect {
        Some(true) => wheres.push("t.id IN (SELECT track_id FROM quality WHERE verdict IN ('suspect', 'corrupt'))".into()),
        Some(false) => wheres.push("t.id NOT IN (SELECT track_id FROM quality WHERE verdict IN ('suspect', 'corrupt'))".into()),
        None => {}
    }
    if let Some(done) = q.online_done {
        let not = if done { "" } else { "NOT " };
        wheres.push(format!("t.id {not}IN (SELECT track_id FROM online_results WHERE done_at IS NOT NULL)"));
    }
    if let Some(d) = q.added_days {
        wheres.push(format!("coalesce(t.added_at, 0) >= unixepoch() - {} * 86400", d.max(0)));
    }
    for (list, not) in [(&q.artists, false), (&q.artists_not, true)] {
        for a in list {
            wheres.push(format!("t.id {}IN (SELECT track_id FROM track_artists WHERE name = ? COLLATE NOCASE)", if not { "NOT " } else { "" }));
            args.push(a.clone().into());
        }
    }
    c.wheres = wheres;
    c.args = args;
    Ok(c)
}

/// Identifiants des morceaux correspondant à la requête, dans l'ordre d'affichage.
pub fn ids(conn: &Connection, q: &Query) -> Result<Vec<i64>, AppError> {
    let c = conditions(conn, q, "")?;
    if c.empty {
        return Ok(vec![]);
    }
    let mut sql = String::from("SELECT t.id FROM tracks t");
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    let ranked = c.ranked.is_some();
    if let Some(r) = c.ranked {
        sql.push_str(" JOIN json_each(?) je ON je.value = t.id");
        args.push(r.into());
    }
    if !c.wheres.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&c.wheres.join(" AND "));
    }
    args.extend(c.args);
    let mut order: Vec<String> = Vec::new();
    for k in &q.sort {
        // Tri aléatoire, stable pour une même graine (« random:1234 »).
        if let Some(seed) = k.field.strip_prefix("random") {
            let seed: i64 = seed.trim_start_matches(':').parse().unwrap_or(7);
            order.push(format!("((t.id * 2654435761 + {}) % 4294967291)", seed.rem_euclid(1_000_000_007)));
            continue;
        }
        if let Some(col) = sort_column(&k.field) {
            let bare = col.split(' ').next().unwrap_or(col);
            // Valeurs vides toujours en fin de liste (sous-requêtes : pas de découpage).
            if col.starts_with('(') {
                order.push(format!("({col} IS NULL)"));
            } else {
                order.push(format!("({bare} IS NULL)"));
            }
            order.push(format!("{col} {}", if k.desc { "DESC" } else { "ASC" }));
        }
    }
    if order.is_empty() && ranked {
        order.push("je.key".into());
    }
    if order.is_empty() {
        if let Some(pid) = c.playlist_order {
            // Playlist : dans l'ordre où les morceaux y ont été ajoutés.
            order.push(format!("(SELECT position FROM playlist_tracks WHERE playlist_id = {pid} AND track_id = t.id)"));
        }
        order.push("(t.main_artist IS NULL)".into());
        order.push("t.main_artist COLLATE NOCASE".into());
        order.push("t.title COLLATE NOCASE".into());
    }
    order.push("t.id".into());
    sql.push_str(" ORDER BY ");
    sql.push_str(&order.join(", "));

    let mut stmt = conn.prepare(&sql)?;
    let mut rows = stmt.query_map(params_from_iter(args.iter()), |r| r.get(0))?.collect::<Result<Vec<i64>, _>>()?;
    if let Some(set) = c.computed {
        rows.retain(|id| set.contains(id));
    }
    Ok(rows)
}

/// Une valeur d'un filtre et son nombre de morceaux.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Facet {
    pub value: String,
    pub count: i64,
}

/// Compteurs des filtres rapides : pour chaque filtre, le nombre de morceaux de chaque valeur
/// selon les autres filtres actifs.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Facets {
    pub years: Vec<Facet>,
    pub genres: Vec<Facet>,
    pub languages: Vec<Facet>,
    pub formats: Vec<Facet>,
    pub keys: Vec<Facet>,
    pub rating: Vec<Facet>,
    pub energy: Vec<Facet>,
}

fn facet(conn: &Connection, q: &Query, skip: &str, expr: &str) -> Result<Vec<(Option<String>, i64)>, AppError> {
    let c = conditions(conn, q, skip)?;
    if c.empty {
        return Ok(vec![]);
    }
    let mut sql = format!("SELECT CAST({expr} AS TEXT), count(*) FROM tracks t");
    let mut args: Vec<rusqlite::types::Value> = Vec::new();
    if let Some(r) = c.ranked {
        sql.push_str(" JOIN json_each(?) je ON je.value = t.id");
        args.push(r.into());
    }
    if !c.wheres.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&c.wheres.join(" AND "));
    }
    args.extend(c.args);
    sql.push_str(&format!(" GROUP BY CAST({expr} AS TEXT) COLLATE NOCASE"));
    let mut st = conn.prepare(&sql)?;
    let rows = st.query_map(params_from_iter(args.iter()), |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn sorted(m: HashMap<String, i64>) -> Vec<Facet> {
    let mut v: Vec<Facet> = m.into_iter().map(|(value, count)| Facet { value, count }).collect();
    v.sort_by(|a, b| b.count.cmp(&a.count).then(a.value.cmp(&b.value)));
    v
}

pub fn facets(conn: &Connection, q: &Query) -> Result<Facets, AppError> {
    let plain = |skip: &str, expr: &str| -> Result<Vec<Facet>, AppError> {
        let mut m: HashMap<String, i64> = HashMap::new();
        for (v, n) in facet(conn, q, skip, expr)? {
            if let Some(v) = v.filter(|v| !v.trim().is_empty()) {
                *m.entry(v.trim().to_string()).or_default() += n;
            }
        }
        Ok(sorted(m))
    };
    let mut f = Facets {
        years: plain("years", "t.year")?,
        genres: plain("genres", "trim(t.genre)")?,
        formats: plain("formats", "lower(t.format)")?,
        rating: plain("rating", "t.rating")?,
        energy: plain("energy", "(SELECT energy FROM analysis a WHERE a.track_id = t.id)")?,
        ..Default::default()
    };
    let mut langs: HashMap<String, i64> = HashMap::new();
    for (v, n) in facet(conn, q, "languages", "t.languages")? {
        for l in v.unwrap_or_default().split(',').map(str::trim).filter(|l| !l.is_empty()) {
            *langs.entry(l.to_lowercase()).or_default() += n;
        }
    }
    f.languages = sorted(langs);
    let mut keys: HashMap<String, i64> = HashMap::new();
    for (v, n) in facet(conn, q, "keys", "t.musical_key")? {
        if let Some(c) = v.as_deref().and_then(camelot_of) {
            *keys.entry(c).or_default() += n;
        }
    }
    f.keys = sorted(keys);
    Ok(f)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackRow {
    pub id: i64,
    pub title: Option<String>,
    pub version: Option<String>,
    pub artists: Vec<String>,
    pub main_artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<i64>,
    pub genre: Option<String>,
    pub bpm: Option<f64>,
    pub key: Option<String>,
    pub rating: i64,
    pub format: String,
    pub codec: Option<String>,
    pub bitrate: Option<i64>,
    pub sample_rate: Option<i64>,
    pub bit_depth: Option<i64>,
    pub channels: Option<i64>,
    pub duration_ms: Option<i64>,
    pub size: i64,
    pub file_name: String,
    pub rel_path: String,
    pub volume_id: i64,
    pub volume_label: String,
    pub status: String,
    pub error: Option<String>,
    pub online: bool,
    pub path: Option<String>,
    pub cover_count: i64,
    pub cover_width: Option<i64>,
    pub wav_desync: bool,
    pub locked: Vec<String>,
    /// Présent dans la collection Rekordbox importée.
    pub in_rekordbox: bool,
    /// Tags modifiés depuis : à recharger dans Rekordbox.
    pub reload: bool,
    /// Étiquettes personnelles (phase 6).
    pub user_tags: Vec<UserTagRef>,
    pub play_count: i64,
    pub last_played: Option<String>,
    pub lufs: Option<f64>,
    pub energy: Option<i64>,
    /// Nom latin (lot A2) et son origine : « auto », « musicbrainz » ou « manual ».
    pub latin: Option<String>,
    pub latin_source: Option<String>,
    /// Langues du morceau (lot A4), codes ISO 639-1.
    pub languages: Vec<String>,
    /// Date d'ajout à la bibliothèque (secondes).
    pub added_at: Option<i64>,
    /// Complété par la recherche en ligne et validé (badge ; plus relu en lot).
    pub online_done: bool,
}

/// Langues d'un morceau, saisies à la main ou en lot (jamais devinées) : « set » remplace,
/// « add » ajoute, « remove » retire.
pub fn set_languages(conn: &Connection, ids: &[i64], langs: &[String], mode: &str) -> Result<usize, AppError> {
    let clean: Vec<String> = langs.iter().map(|l| l.trim().to_lowercase()).filter(|l| l.len() >= 2 && l.len() <= 3 && l.chars().all(|c| c.is_ascii_alphabetic())).collect();
    let mut n = 0;
    for &id in ids {
        let cur: Option<String> = conn.query_row("SELECT languages FROM tracks WHERE id = ?1", [id], |r| r.get(0)).optional()?.flatten();
        let mut set: Vec<String> = cur.unwrap_or_default().split(',').filter(|x| !x.is_empty()).map(String::from).collect();
        match mode {
            "add" => {
                for l in &clean {
                    if !set.contains(l) {
                        set.push(l.clone());
                    }
                }
            }
            "remove" => set.retain(|l| !clean.contains(l)),
            _ => set = clean.clone(),
        }
        let v = if set.is_empty() { None } else { Some(set.join(",")) };
        n += conn.execute("UPDATE tracks SET languages = ?2, languages_at = unixepoch() WHERE id = ?1", rusqlite::params![id, v])?;
    }
    Ok(n)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserTagRef {
    pub id: i64,
    pub name: String,
    pub color: String,
}

/// Lignes demandées, dans l'ordre des identifiants fournis.
pub fn rows(conn: &Connection, ids: &[i64], mounts: &HashMap<i64, PathBuf>) -> Result<Vec<TrackRow>, AppError> {
    if ids.is_empty() {
        return Ok(vec![]);
    }
    let marks = vec!["?"; ids.len()].join(",");
    let sql = format!(
        "SELECT t.id, t.title, t.version, t.main_artist, t.album, t.year, t.genre, t.bpm, t.musical_key, t.rating,
                t.format, t.codec, t.bitrate, t.sample_rate, t.bit_depth, t.channels, t.duration_ms, t.size,
                t.file_name, t.rel_path, t.volume_id, v.label, t.status, t.error, t.cover_count, t.cover_width,
                t.wav_desync,
                EXISTS (SELECT 1 FROM rekordbox_tracks rb WHERE rb.track_id = t.id),
                EXISTS (SELECT 1 FROM rekordbox_reload rr WHERE rr.track_id = t.id),
                (SELECT count(*) FROM plays p WHERE p.track_id = t.id),
                (SELECT max(played_at) FROM plays p WHERE p.track_id = t.id),
                (SELECT lufs FROM loudness l WHERE l.track_id = t.id),
                (SELECT energy FROM analysis a WHERE a.track_id = t.id),
                t.latin, t.latin_source, t.languages, t.added_at,
                EXISTS (SELECT 1 FROM online_results o WHERE o.track_id = t.id AND o.done_at IS NOT NULL)
         FROM tracks t JOIN volumes v ON v.id = t.volume_id WHERE t.id IN ({marks})"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut map: HashMap<i64, TrackRow> = HashMap::new();
    let iter = stmt.query_map(params_from_iter(ids.iter()), |r| {
        let volume_id: i64 = r.get(20)?;
        let rel_path: String = r.get(19)?;
        let mount = mounts.get(&volume_id);
        Ok(TrackRow {
            id: r.get(0)?,
            title: r.get(1)?,
            version: r.get(2)?,
            artists: vec![],
            main_artist: r.get(3)?,
            album: r.get(4)?,
            year: r.get(5)?,
            genre: r.get(6)?,
            bpm: r.get(7)?,
            key: r.get(8)?,
            rating: r.get(9)?,
            format: r.get(10)?,
            codec: r.get(11)?,
            bitrate: r.get(12)?,
            sample_rate: r.get(13)?,
            bit_depth: r.get(14)?,
            channels: r.get(15)?,
            duration_ms: r.get(16)?,
            size: r.get(17)?,
            file_name: r.get(18)?,
            path: mount.map(|m| super::volumes::join_rel(m, &rel_path).to_string_lossy().into_owned()),
            online: mount.is_some(),
            rel_path,
            volume_id,
            volume_label: r.get(21)?,
            status: r.get(22)?,
            error: r.get(23)?,
            cover_count: r.get(24)?,
            cover_width: r.get(25)?,
            wav_desync: r.get(26)?,
            locked: vec![],
            in_rekordbox: r.get(27)?,
            reload: r.get(28)?,
            user_tags: vec![],
            play_count: r.get(29)?,
            last_played: r.get(30)?,
            lufs: r.get(31)?,
            energy: r.get(32)?,
            latin: r.get(33)?,
            latin_source: r.get(34)?,
            languages: r.get::<_, Option<String>>(35)?.map(|l| l.split(',').filter(|x| !x.is_empty()).map(String::from).collect()).unwrap_or_default(),
            added_at: r.get(36)?,
            online_done: r.get(37)?,
        })
    })?;
    for row in iter {
        let row = row?;
        map.insert(row.id, row);
    }
    // Artistes ordonnés et champs verrouillés.
    {
        let mut st = conn.prepare(&format!(
            "SELECT track_id, name FROM track_artists WHERE track_id IN ({marks}) ORDER BY track_id, position"
        ))?;
        let it = st.query_map(params_from_iter(ids.iter()), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for x in it {
            let (id, name) = x?;
            if let Some(row) = map.get_mut(&id) {
                row.artists.push(name);
            }
        }
        let mut st = conn.prepare(&format!(
            "SELECT tt.track_id, g.id, g.name, g.color FROM track_user_tags tt JOIN user_tags g ON g.id = tt.tag_id
             WHERE tt.track_id IN ({marks}) ORDER BY g.name COLLATE NOCASE"
        ))?;
        let it = st.query_map(params_from_iter(ids.iter()), |r| {
            Ok((r.get::<_, i64>(0)?, UserTagRef { id: r.get(1)?, name: r.get(2)?, color: r.get(3)? }))
        })?;
        for x in it {
            let (id, tag) = x?;
            if let Some(row) = map.get_mut(&id) {
                row.user_tags.push(tag);
            }
        }
        let mut st = conn.prepare(&format!(
            "SELECT track_id, field FROM field_state WHERE locked = 1 AND track_id IN ({marks})"
        ))?;
        let it = st.query_map(params_from_iter(ids.iter()), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for x in it {
            let (id, f) = x?;
            if let Some(row) = map.get_mut(&id) {
                row.locked.push(f);
            }
        }
    }
    Ok(ids.iter().filter_map(|id| map.remove(id)).collect())
}

/// Genres déjà utilisés (suggestions de saisie).
pub fn genres(conn: &Connection) -> Result<Vec<String>, AppError> {
    let mut st = conn.prepare(
        "SELECT genre FROM tracks WHERE genre IS NOT NULL AND genre != '' GROUP BY genre COLLATE NOCASE ORDER BY count(*) DESC LIMIT 200",
    )?;
    let rows = st.query_map([], |r| r.get(0))?.collect::<Result<Vec<String>, _>>()?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;
    use crate::library::index::{store, upsert_volume};
    use crate::library::volumes::MountedVolume;
    use crate::tags::FileInfo;
    use std::time::Instant;

    fn fill(conn: &mut Connection, n: usize) -> i64 {
        let vol = upsert_volume(conn, &MountedVolume { uid: "t".into(), label: "T".into(), mount: "/".into() }).unwrap();
        let tx = conn.transaction().unwrap();
        for i in 0..n {
            let mut info = FileInfo { format: if i % 3 == 0 { "wav".into() } else { "mp3".into() }, ..Default::default() };
            info.tags.title = Some(format!("Morceau {i}"));
            info.tags.artists = vec![format!("Artiste {}", i % 500), "Invité".into()];
            info.tags.genre = Some(if i % 2 == 0 { "Techno".into() } else { "House".into() });
            info.tags.rating = (i % 6) as u8;
            store(&tx, vol, None, &format!("dossier{}/f{i}.mp3", i % 50), 1, 1, Ok(info)).unwrap();
        }
        tx.commit().unwrap();
        vol
    }

    #[test]
    fn recherche_tri_filtres() {
        let mut conn = open_in_memory().unwrap();
        fill(&mut conn, 300);
        let q = Query { search: "morceau 12".into(), ..Default::default() };
        let r = ids(&conn, &q).unwrap();
        assert!(!r.is_empty());
        let q = Query { search: "invite".into(), ..Default::default() }; // sans accent
        assert_eq!(ids(&conn, &q).unwrap().len(), 300);
        let q = Query { formats: vec!["wav".into()], ..Default::default() };
        assert_eq!(ids(&conn, &q).unwrap().len(), 100);
        let q = Query { min_rating: 5, ..Default::default() };
        assert_eq!(ids(&conn, &q).unwrap().len(), 50);
        let q = Query { sort: vec![SortKey { field: "rating".into(), desc: true }], ..Default::default() };
        let r = ids(&conn, &q).unwrap();
        let first = rows(&conn, &r[..1], &HashMap::new()).unwrap();
        assert_eq!(first[0].rating, 5);
        assert_eq!(first[0].artists.len(), 2);
        let q = Query { sort: vec![SortKey { field: "nimportequoi; DROP TABLE".into(), desc: false }], ..Default::default() };
        assert_eq!(ids(&conn, &q).unwrap().len(), 300);
    }

    /// Remplissage rapide (SQL direct) pour le test de performance.
    fn fill_fast(conn: &mut Connection, n: usize) {
        let vol = upsert_volume(conn, &MountedVolume { uid: "t".into(), label: "T".into(), mount: "/".into() }).unwrap();
        let tx = conn.transaction().unwrap();
        {
            let mut st = tx
                .prepare(
                    "INSERT INTO tracks (volume_id, rel_path, file_name, title, artists, main_artist, genre, rating, format)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'mp3')",
                )
                .unwrap();
            for i in 0..n {
                let artist = format!("Artiste {}", i % 500);
                st.execute(rusqlite::params![
                    vol,
                    format!("d{}/f{i}.mp3", i % 50),
                    format!("f{i}.mp3"),
                    format!("Morceau {i}"),
                    format!("{artist}, Invité"),
                    artist,
                    "Techno",
                    (i % 6) as i64
                ])
                .unwrap();
            }
        }
        tx.commit().unwrap();
    }

    #[test]
    fn lignes_rapides_sur_100000_morceaux() {
        let mut conn = open_in_memory().unwrap();
        fill_fast(&mut conn, 100_000);
        let mounts = HashMap::new();
        let ids: Vec<i64> = (50_000..50_400).collect();
        let t = Instant::now();
        let r = rows(&conn, &ids, &mounts).unwrap();
        let ms = t.elapsed().as_millis();
        eprintln!("400 lignes : {ms} ms");
        assert_eq!(r.len(), 400);
        assert!(ms < 200, "{ms} ms");
    }

    #[test]
    fn recherche_rapide_sur_100000_morceaux() {
        let mut conn = open_in_memory().unwrap();
        fill_fast(&mut conn, 100_000);
        // L'index de recherche se construit une fois (à la première recherche), puis sert à toutes.
        crate::search::index(&conn).unwrap();
        let t = Instant::now();
        let r = ids(&conn, &Query { search: "artiste 42".into(), ..Default::default() }).unwrap();
        let elapsed = t.elapsed();
        assert!(!r.is_empty());
        // Cible : moins de 200 ms (marge pour les machines de CI en mode debug).
        assert!(elapsed.as_millis() < 1000, "recherche trop lente : {elapsed:?}");
        let t = Instant::now();
        let all = ids(&conn, &Query { sort: vec![SortKey { field: "title".into(), desc: false }], ..Default::default() }).unwrap();
        assert_eq!(all.len(), 100_000);
        assert!(t.elapsed().as_millis() < 3000, "tri trop lent : {:?}", t.elapsed());
        let page = rows(&conn, &all[50_000..50_200], &HashMap::new()).unwrap();
        assert_eq!(page.len(), 200);
    }


    /// Bibliothèque de filtres : (genre, année, note, langue, tonalité).
    fn filtres_db() -> Connection {
        let c = open_in_memory().unwrap();
        c.execute("INSERT INTO volumes (id, uid, label) VALUES (1, 'v', 'v')", []).unwrap();
        let rows = [
            ("House", 2012, 4, "fr", "8A"),
            ("Deep House", 2014, 5, "fr", "9A"),
            ("Tech House", 2011, 4, "en", "8A"),
            ("Afro House", 2016, 5, "fr", "8A"),
            ("House", 2013, 2, "fr", "3B"),
            ("Hip-Hop", 2012, 5, "fr", "8A"),
            ("Techno", 2010, 4, "", "8B"),
        ];
        for (i, (g, y, r, l, k)) in rows.iter().enumerate() {
            c.execute(
                "INSERT INTO tracks (volume_id, rel_path, file_name, format, genre, year, rating, languages, musical_key)
                 VALUES (1, ?1, ?1, 'mp3', ?2, ?3, ?4, nullif(?5, ''), ?6)",
                rusqlite::params![format!("f{i}.mp3"), g, y, r, l, k],
            )
            .unwrap();
        }
        for (g, p) in [("Deep House", "House"), ("Tech House", "House"), ("Afro House", "House")] {
            crate::library::genres::set_parent(&c, g, Some(p)).unwrap();
        }
        c
    }

    #[test]
    fn filtres_rapides_combines() {
        let c = filtres_db();
        let range = |a: f64, b: f64| Some(Range { min: Some(a), max: Some(b) });
        // Années 2010-2015, House (sous-genres compris), 4 étoiles ou plus.
        let q = Query { years: range(2010.0, 2015.0), genres: vec!["House".into()], min_rating: 4, ..Default::default() };
        assert_eq!(ids(&c, &q).unwrap().len(), 3, "House 2012, Deep House 2014, Tech House 2011");
        // Sans les sous-genres : seulement House.
        let q2 = Query { genre_no_sub: true, ..q.clone() };
        assert_eq!(ids(&c, &q2).unwrap().len(), 1);
        // Genre sauf Hip-Hop.
        let q3 = Query { genres_not: vec!["Hip-Hop".into()], ..Default::default() };
        assert_eq!(ids(&c, &q3).unwrap().len(), 6);
        // Langue, tonalité Camelot, valeurs d'un même filtre en OU.
        let q4 = Query { languages: vec!["fr".into()], keys: vec!["8A".into(), "9A".into()], ..Default::default() };
        assert_eq!(ids(&c, &q4).unwrap().len(), 4);
        // Compteurs : chaque filtre compté selon les autres.
        let f = facets(&c, &q).unwrap();
        let years: Vec<&str> = f.years.iter().map(|x| x.value.as_str()).collect();
        assert!(years.contains(&"2016") && !years.contains(&"2013"), "les années comptent selon les autres filtres (note 4+)");
        assert!(f.genres.iter().any(|g| g.value == "Hip-Hop"), "le filtre Genre compte aussi les genres non choisis");
        assert_eq!(f.languages.iter().find(|l| l.value == "fr").map(|l| l.count), Some(2));
        // Langues en lot.
        set_languages(&c, &[7], &["es".into(), "EN".into()], "set").unwrap();
        assert_eq!(ids(&c, &Query { languages: vec!["es".into()], ..Default::default() }).unwrap(), vec![7]);
    }

    #[test]
    fn filtre_enregistre_mis_a_jour() {
        let c = filtres_db();
        let q = Query { genres: vec!["House".into()], min_rating: 4, ..Default::default() };
        let rules = crate::playlists::Rules { match_all: true, rules: vec![crate::playlists::Rule { field: "filters".into(), op: "is".into(), value: serde_json::to_string(&q).unwrap() }] };
        let pid = crate::playlists::create(&c, "House 4+", Some(&rules)).unwrap();
        let p = crate::playlists::get(&c, pid).unwrap();
        assert_eq!(crate::playlists::track_ids(&c, &p).unwrap().len(), 4);
        c.execute("INSERT INTO tracks (volume_id, rel_path, file_name, format, genre, rating) VALUES (1, 'n.mp3', 'n.mp3', 'mp3', 'Deep House', 5)", []).unwrap();
        assert_eq!(crate::playlists::track_ids(&c, &p).unwrap().len(), 5, "un nouveau morceau qui correspond entre tout seul");
    }

    #[test]
    fn filtres_rapides_sur_100000_morceaux() {
        let mut conn = open_in_memory().unwrap();
        fill_fast(&mut conn, 100_000);
        conn.execute("UPDATE tracks SET year = 2000 + (id % 25), bpm = 110 + (id % 30), languages = CASE WHEN id % 3 = 0 THEN 'fr' ELSE 'en' END", []).unwrap();
        let q = Query {
            years: Some(Range { min: Some(2010.0), max: Some(2015.0) }),
            genres: vec!["Techno".into()],
            min_rating: 3,
            languages: vec!["fr".into()],
            bpm: Some(Range { min: Some(120.0), max: Some(130.0) }),
            ..Default::default()
        };
        let t = Instant::now();
        let r = ids(&conn, &q).unwrap();
        let elapsed = t.elapsed();
        assert!(!r.is_empty());
        eprintln!("filtres sur 100 000 morceaux : {elapsed:?}");
        if !cfg!(debug_assertions) {
            assert!(elapsed.as_millis() < 200, "{elapsed:?}");
        }
    }
}
