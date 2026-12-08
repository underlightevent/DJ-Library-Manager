//! Import de playlists externes (lot D1) : lien Deezer, YouTube, Spotify ou Apple Music, liste
//! collée (« Artiste - Titre »), fichier CSV, TXT ou M3U. Chaque morceau est relié à la
//! bibliothèque (brique d'appariement du lot B1). Seul le lien de la playlist part sur internet.

use std::collections::HashSet;

use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::matching::{match_ext, Ext, Match};
use crate::error::AppError;
use crate::online::http::{encode, Http, NetError};
use crate::tags::text::{split_artists, split_title_version};

/// Service reconnu d'après l'adresse.
#[derive(Debug, Clone, PartialEq)]
pub enum Link {
    Deezer(String),
    YouTube(String),
    Spotify(String),
    Apple(String),
}

pub fn detect(url: &str) -> Option<Link> {
    let u = url.trim();
    let re = |p: &str| Regex::new(p).expect("motif");
    if let Some(c) = re(r"deezer\.com/(?:[a-z]{2}/)?playlist/(\d+)").captures(u) {
        return Some(Link::Deezer(c[1].to_string()));
    }
    if let Some(c) = re(r"(?:youtube\.com|youtu\.be)/.*[?&]list=([A-Za-z0-9_-]+)").captures(u) {
        return Some(Link::YouTube(c[1].to_string()));
    }
    if let Some(c) = re(r"open\.spotify\.com/(?:intl-[a-z]+/)?playlist/([A-Za-z0-9]+)").captures(u) {
        return Some(Link::Spotify(c[1].to_string()));
    }
    if let Some(c) = re(r"music\.apple\.com/.*/playlist/[^/]*/?(pl\.[A-Za-z0-9.-]+)").captures(u) {
        return Some(Link::Apple(c[1].to_string()));
    }
    None
}

/// Une ligne de la playlist importée.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Line {
    pub title: String,
    pub artists: Vec<String>,
    pub version: Option<String>,
    pub isrc: Option<String>,
    pub duration_ms: Option<i64>,
    /// Texte d'origine (titre de vidéo, ligne collée).
    pub raw: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportItem {
    #[serde(flatten)]
    pub line: Line,
    #[serde(rename = "match")]
    pub matched: Match,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    /// « deezer », « youtube », « spotify », « apple », « text », « csv », « m3u ».
    pub service: String,
    pub name: String,
    pub items: Vec<ImportItem>,
    /// Lien déjà importé : morceaux ajoutés et retirés depuis.
    pub added_since: Vec<String>,
    pub removed_since: Vec<String>,
    pub reimport: bool,
    /// Identifiant de la source (lien, « account:service:id »…), pour la suivre (0.9.40).
    pub source: String,
    /// Explication quand le service ne permet pas l'import (« spotify_forbidden »,
    /// « spotify_not_linked », « apple_no_token », « youtube_no_key », « offline »…).
    pub hint: Option<String>,
}

// ---------- Nettoyage des titres de vidéos ----------

fn video_junk() -> &'static [Regex] {
    use std::sync::OnceLock;
    static P: OnceLock<Vec<Regex>> = OnceLock::new();
    P.get_or_init(|| {
        let ci = |p: &str| regex::RegexBuilder::new(p).case_insensitive(true).build().expect("motif");
        vec![
            ci(r"[\[(][^\])]*\b(official|officiel|officielle|video|vid[ée]o|clip|lyrics?|paroles|audio|visuali[sz]er|hd|hq|4k|remastered|live session)\b[^\])]*[\])]"),
            ci(r"\s[|｜].*$"),
            ci(r"#\S+"),
        ]
    })
}

/// « Artiste - Titre (Official Video) [HD] » → (artistes, titre, version). Une chaîne
/// « Artiste - Topic » donne l'artiste quand le titre n'en contient pas.
pub fn clean_video_title(title: &str, channel: &str) -> (Vec<String>, String, Option<String>) {
    let mut t = title.to_string();
    for re in video_junk() {
        t = re.replace_all(&t, " ").into_owned();
    }
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let topic = channel.trim().strip_suffix(" - Topic").map(|a| a.trim().to_string());
    let (artist, rest) = match t.split_once(" - ").or_else(|| t.split_once(" – ")).or_else(|| t.split_once(" — ")) {
        Some((a, r)) if topic.is_none() || !a.trim().is_empty() => (a.trim().to_string(), r.trim().to_string()),
        _ => (topic.clone().unwrap_or_else(|| channel.trim().to_string()), t.clone()),
    };
    let (title, version) = split_title_version(rest.trim_matches(|c| c == '"' || c == '\''), None);
    (split_artists(&artist, &[]), title, version)
}

// ---------- Sources ----------

fn deezer(http: &Http, id: &str) -> Result<(String, Vec<Line>), NetError> {
    let head = http.get_json("deezer", &format!("https://api.deezer.com/playlist/{id}"), &[], false)?;
    if head.get("error").is_some() {
        return Err(NetError::NotFound);
    }
    let name = head.get("title").and_then(|x| x.as_str()).unwrap_or("Deezer").to_string();
    let mut lines = Vec::new();
    let mut url = Some(format!("https://api.deezer.com/playlist/{id}/tracks?limit=100&index=0"));
    let mut guard = 0;
    while let Some(u) = url.take() {
        guard += 1;
        if guard > 100 {
            break;
        }
        let page = http.get_json("deezer", &u, &[], false)?;
        for t in page.get("data").and_then(|d| d.as_array()).cloned().unwrap_or_default() {
            let c = crate::online::deezer::parse_track(&t);
            lines.push(Line {
                raw: format!("{} - {}", c.artists.join(", "), c.title.clone().unwrap_or_default()),
                title: c.title.unwrap_or_default(),
                artists: c.artists,
                version: c.version,
                isrc: c.isrc,
                duration_ms: c.duration_ms.map(|d| d as i64),
            });
        }
        url = page.get("next").and_then(|n| n.as_str()).filter(|n| n.starts_with("https://api.deezer.com/")).map(String::from);
    }
    Ok((name, lines))
}

fn youtube(http: &Http, id: &str, key: &str) -> Result<(String, Vec<Line>), NetError> {
    let head = http.get_json("youtube", &format!("https://www.googleapis.com/youtube/v3/playlists?part=snippet&id={}&key={}", encode(id), encode(key)), &[], false)?;
    let name = head.pointer("/items/0/snippet/title").and_then(|x| x.as_str()).unwrap_or("YouTube").to_string();
    let mut lines = Vec::new();
    let mut token: Option<String> = None;
    for _ in 0..40 {
        let mut u = format!("https://www.googleapis.com/youtube/v3/playlistItems?part=snippet&maxResults=50&playlistId={}&key={}", encode(id), encode(key));
        if let Some(t) = &token {
            u.push_str(&format!("&pageToken={}", encode(t)));
        }
        let page = http.get_json("youtube", &u, &[], false)?;
        lines.extend(youtube_item_lines(&page));
        token = page.get("nextPageToken").and_then(|t| t.as_str()).map(String::from);
        if token.is_none() {
            break;
        }
    }
    Ok((name, lines))
}

/// Morceaux d'une page `playlistItems` de YouTube (vidéos supprimées ou privées ignorées).
pub fn youtube_item_lines(page: &serde_json::Value) -> Vec<Line> {
    let mut lines = Vec::new();
    for it in page.get("items").and_then(|d| d.as_array()).cloned().unwrap_or_default() {
        let title = it.pointer("/snippet/title").and_then(|x| x.as_str()).unwrap_or("");
        if title.is_empty() || title == "Deleted video" || title == "Private video" {
            continue;
        }
        let channel = it.pointer("/snippet/videoOwnerChannelTitle").and_then(|x| x.as_str()).unwrap_or("");
        let (artists, t, version) = clean_video_title(title, channel);
        lines.push(Line { raw: title.to_string(), title: t, artists, version, ..Default::default() });
    }
    lines
}

// ---------- Texte, CSV, M3U ----------

/// Une ligne « Artiste - Titre » (ou « Titre » seul).
pub fn parse_line(s: &str) -> Option<Line> {
    let s = Regex::new(r"^\d{1,3}[.)]\s+").expect("motif").replace(s.trim(), "").to_string();
    if s.is_empty() || s.starts_with('#') {
        return None;
    }
    let (artists, title, version) = clean_video_title(&s, "");
    Some(Line { raw: s.clone(), title, artists, version, ..Default::default() })
}

pub fn parse_text(text: &str) -> Vec<Line> {
    text.lines().filter_map(parse_line).collect()
}

/// CSV avec une ligne d'en-tête (titre / title, artiste / artist, version, isrc, durée).
pub fn parse_csv(text: &str) -> Vec<Line> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let Some(head) = lines.next() else { return vec![] };
    let sep = if head.matches(';').count() > head.matches(',').count() { ';' } else { ',' };
    let split = |l: &str| -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut quoted = false;
        for c in l.chars() {
            match c {
                '"' => quoted = !quoted,
                c if c == sep && !quoted => out.push(std::mem::take(&mut cur)),
                c => cur.push(c),
            }
        }
        out.push(cur);
        out.into_iter().map(|x| x.trim().to_string()).collect()
    };
    let cols: Vec<String> = split(head).into_iter().map(|c| crate::search::norm(&c)).collect();
    let find = |names: &[&str]| cols.iter().position(|c| names.iter().any(|n| c.contains(n)));
    let (ti, ar) = (find(&["title", "titre", "track name", "name"]), find(&["artist", "artiste"]));
    let (ve, is, du) = (find(&["version", "mix"]), find(&["isrc"]), find(&["duration", "duree", "length"]));
    if ti.is_none() {
        // Pas d'en-tête reconnu : une ligne « Artiste - Titre » par ligne.
        return parse_text(text);
    }
    lines
        .filter_map(|l| {
            let f = split(l);
            let get = |i: Option<usize>| i.and_then(|i| f.get(i)).cloned().filter(|x| !x.is_empty());
            let raw_title = get(ti)?;
            let (title, v2) = split_title_version(&raw_title, None);
            let dur = get(du).and_then(|d| {
                if let Some((m, s)) = d.split_once(':') {
                    Some(m.parse::<i64>().ok()? * 60_000 + s.parse::<i64>().ok()? * 1000)
                } else {
                    d.parse::<f64>().ok().map(|x| if x > 10_000.0 { x as i64 } else { (x * 1000.0) as i64 })
                }
            });
            Some(Line { raw: l.to_string(), title, artists: get(ar).map(|a| split_artists(&a, &[])).unwrap_or_default(), version: get(ve).or(v2), isrc: get(is), duration_ms: dur })
        })
        .collect()
}

/// M3U / M3U8 : « #EXTINF:durée,Artiste - Titre », sinon le nom du fichier.
pub fn parse_m3u(text: &str) -> Vec<Line> {
    let mut out = Vec::new();
    let mut pending: Option<(Option<i64>, String)> = None;
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(info) = l.strip_prefix("#EXTINF:") {
            let (d, name) = info.split_once(',').unwrap_or(("-1", info));
            let d = d.trim().parse::<i64>().ok().filter(|d| *d > 0).map(|d| d * 1000);
            pending = Some((d, name.trim().to_string()));
        } else if l.starts_with('#') {
            continue;
        } else {
            let (d, name) = pending.take().unwrap_or_else(|| {
                let file = l.rsplit(['/', '\\']).next().unwrap_or(l);
                let stem = file.rsplit_once('.').map(|x| x.0).unwrap_or(file);
                (None, stem.to_string())
            });
            if let Some(mut line) = parse_line(&name) {
                line.duration_ms = d;
                out.push(line);
            }
        }
    }
    out
}

// ---------- Appariement, comparaison ----------

fn key(l: &Line) -> String {
    super::universal::merge_key(&l.artists, &l.title, l.version.as_deref())
}

fn label(l: &Line) -> String {
    format!("{} - {}{}", l.artists.join(", "), l.title, l.version.as_deref().map(|v| format!(" ({v})")).unwrap_or_default())
}

/// Relie chaque ligne à la bibliothèque et compare avec l'import précédent du même lien.
pub fn finish(conn: &Connection, service: &str, source: &str, name: String, lines: Vec<Line>) -> Result<ImportResult, AppError> {
    let mut items = Vec::with_capacity(lines.len());
    for l in lines {
        let m = match_ext(conn, &Ext { title: l.title.clone(), artists: l.artists.clone(), version: l.version.clone(), isrc: l.isrc.clone(), duration_ms: l.duration_ms })?;
        items.push(ImportItem { line: l, matched: m });
    }
    let mut r = ImportResult { service: service.into(), name, source: source.into(), ..Default::default() };
    if !source.is_empty() {
        let prev: Option<String> = conn.query_row("SELECT items FROM playlist_imports WHERE source = ?1", [source], |x| x.get(0)).optional()?;
        let now: Vec<Line> = items.iter().map(|i| i.line.clone()).collect();
        if let Some(prev) = prev {
            let old: Vec<Line> = serde_json::from_str(&prev).unwrap_or_default();
            let ok: HashSet<String> = old.iter().map(key).collect();
            let nk: HashSet<String> = now.iter().map(key).collect();
            r.reimport = true;
            r.added_since = now.iter().filter(|l| !ok.contains(&key(l))).map(label).collect();
            r.removed_since = old.iter().filter(|l| !nk.contains(&key(l))).map(label).collect();
        }
        conn.execute(
            "INSERT INTO playlist_imports (source, name, items, fetched_at) VALUES (?1, ?2, ?3, unixepoch())
             ON CONFLICT(source) DO UPDATE SET name = excluded.name, items = excluded.items, fetched_at = excluded.fetched_at",
            params![source, r.name, serde_json::to_string(&now).unwrap_or_default()],
        )?;
    }
    r.items = items;
    Ok(r)
}

// ---------- Playlists suivies (0.9.40) ----------

/// Playlist externe suivie : relue régulièrement, ses nouveaux morceaux présents dans la
/// bibliothèque sont ajoutés à la playlist locale `playlist_id`.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Followed {
    pub source: String,
    pub name: String,
    pub playlist_id: i64,
    /// Morceaux déjà ajoutés (un morceau retiré à la main n'est pas remis).
    pub known: Vec<i64>,
    pub checked_at: i64,
}

/// Seules les sources relisables sont suivies : liens web et playlists des comptes liés.
pub fn followable(source: &str) -> bool {
    source.starts_with("account:") || source.starts_with("https://") || source.starts_with("http://")
}

pub fn followed(conn: &Connection) -> Vec<Followed> {
    crate::settings::get(conn, "followed_imports").ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
}

fn save_followed(conn: &Connection, list: &[Followed]) -> Result<(), AppError> {
    crate::settings::set(conn, "followed_imports", &serde_json::to_string(list).unwrap_or_else(|_| "[]".into()))
}

/// Suivre (ou ne plus suivre, `playlist_id` absent) une playlist importée.
pub fn set_followed(conn: &Connection, source: &str, name: &str, playlist_id: Option<i64>, known: &[i64]) -> Result<(), AppError> {
    let mut list = followed(conn);
    list.retain(|f| f.source != source);
    if let Some(pid) = playlist_id {
        if !followable(source) {
            return Err(AppError::InvalidSetting("cette source ne peut pas être suivie".into()));
        }
        list.push(Followed { source: source.into(), name: name.into(), playlist_id: pid, known: known.to_vec(), checked_at: crate::library::cloud::now() });
    }
    save_followed(conn, &list)
}

/// Relit une playlist suivie ; renvoie (morceaux ajoutés à la playlist locale, nouveaux
/// morceaux de la playlist externe depuis la dernière lecture).
pub fn refresh_followed(conn: &Connection, http: &Http, f: &mut Followed) -> Result<(usize, usize), AppError> {
    let r = if let Some(rest) = f.source.strip_prefix("account:") {
        let (service, id) = rest.split_once(':').ok_or_else(|| AppError::InvalidSetting("source inconnue".into()))?;
        from_account(conn, http, service, id)?
    } else {
        from_link(conn, http, &f.source)?
    };
    if let Some(h) = r.hint {
        return Err(AppError::Network(h));
    }
    f.checked_at = crate::library::cloud::now();
    let exists: bool = conn.query_row("SELECT count(*) FROM playlists WHERE id = ?1 AND kind = 'static'", [f.playlist_id], |x| x.get::<_, i64>(0))? > 0;
    if !exists {
        return Err(AppError::InvalidSetting("playlist locale supprimée".into()));
    }
    let new: Vec<i64> = r.items.iter().filter(|i| i.matched.status == "present").filter_map(|i| i.matched.track_id).filter(|id| !f.known.contains(id)).collect();
    let added = if new.is_empty() { 0 } else { crate::playlists::add_tracks(conn, f.playlist_id, &new)? };
    f.known.extend(new);
    Ok((added, r.added_since.len()))
}

/// Relit toutes les playlists suivies et enregistre où on en est.
pub fn refresh_all(conn: &Connection, http: &Http) -> Vec<(String, usize, usize)> {
    let mut list = followed(conn);
    let mut out = Vec::new();
    for f in list.iter_mut() {
        match refresh_followed(conn, http, f) {
            Ok((added, new)) => out.push((f.name.clone(), added, new)),
            Err(e) => log::warn!("Playlist suivie « {} » : {e}", f.name),
        }
    }
    // La liste a pu changer pendant la lecture (suivi ajouté ou retiré) : seules les entrées
    // encore suivies sont mises à jour.
    let mut now = followed(conn);
    for n in now.iter_mut() {
        if let Some(f) = list.iter().find(|f| f.source == n.source) {
            n.known = f.known.clone();
            n.checked_at = f.checked_at;
        }
    }
    let _ = save_followed(conn, &now);
    out
}

/// Lecture d'une playlist par son lien.
pub fn from_link(conn: &Connection, http: &Http, url: &str) -> Result<ImportResult, AppError> {
    let hint = |h: &str, service: &str| Ok(ImportResult { service: service.into(), hint: Some(h.into()), ..Default::default() });
    let Some(link) = detect(url) else { return hint("unknown_link", "") };
    let fetched = match &link {
        Link::Deezer(id) => deezer(http, id).map(|x| ("deezer", x)),
        Link::YouTube(id) => match crate::online::key_get("youtube_api_key") {
            // Sans clé, le compte YouTube lié (s'il y en a un) lit la playlist.
            None if crate::online::key_get(&crate::watch::accounts::key_refresh(&crate::watch::accounts::YOUTUBE)).is_some() => {
                return from_account(conn, http, "youtube", id).map(|mut r| {
                    r.service = "youtube".into();
                    r
                });
            }
            None => return hint("youtube_no_key", "youtube"),
            Some(k) => youtube(http, id, &k).map(|x| ("youtube", x)),
        },
        Link::Spotify(id) => {
            return match crate::watch::spotify::playlist_lines(http, conn, id) {
                Ok((name, lines)) => finish(conn, "spotify", url.trim(), name, lines),
                Err(AppError::NotLinked(_)) => hint("spotify_not_linked", "spotify"),
                Err(e) => {
                    log::warn!("Import Spotify : {e}");
                    hint("spotify_forbidden", "spotify")
                }
            };
        }
        Link::Apple(_) => return hint("apple_no_token", "apple"),
    };
    match fetched {
        Ok((service, (name, lines))) => finish(conn, service, url.trim(), name, lines),
        Err(NetError::Offline) => hint("offline", ""),
        Err(NetError::NotFound) => hint("not_found", ""),
        Err(NetError::Rejected { status: 403, .. }) => hint("youtube_quota", "youtube"),
        Err(e) => Err(e.into()),
    }
}

/// Playlist d'un compte de streaming lié (Spotify, Tidal, SoundCloud, YouTube), choisie dans la
/// liste de ses playlists. Rien n'est modifié chez le service : lecture seule.
pub fn from_account(conn: &Connection, http: &Http, service: &str, id: &str) -> Result<ImportResult, AppError> {
    let hint = |h: &str| Ok(ImportResult { service: service.into(), hint: Some(h.into()), ..Default::default() });
    let got = match service {
        "spotify" => crate::watch::spotify::playlist_lines(http, conn, id),
        "tidal" => crate::watch::tidal::playlist_lines(http, conn, id),
        other => match crate::watch::accounts::service(other) {
            Some(s) => crate::watch::accounts::playlist_lines(http, conn, s, id),
            None => return hint("unknown_link"),
        },
    };
    match got {
        Ok((name, lines)) => finish(conn, service, &format!("account:{service}:{id}"), name, lines),
        Err(AppError::NotLinked(_)) => hint("account_not_linked"),
        Err(e) if service == "spotify" => {
            log::warn!("Import Spotify : {e}");
            hint("spotify_forbidden")
        }
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn liens_reconnus() {
        assert_eq!(detect("https://www.deezer.com/fr/playlist/908622995"), Some(Link::Deezer("908622995".into())));
        assert_eq!(detect("https://www.youtube.com/playlist?list=PLx0sYbCqOb8TBPRdmBHs5Iftvv9TPboYG"), Some(Link::YouTube("PLx0sYbCqOb8TBPRdmBHs5Iftvv9TPboYG".into())));
        assert_eq!(detect("https://music.youtube.com/playlist?list=RDCLAK5uy_abc"), Some(Link::YouTube("RDCLAK5uy_abc".into())));
        assert_eq!(detect("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=1"), Some(Link::Spotify("37i9dQZF1DXcBWIGoYBM5M".into())));
        assert_eq!(detect("https://music.apple.com/fr/playlist/todays-hits/pl.f4d106fed2bd41149aaacabb233eb5eb"), Some(Link::Apple("pl.f4d106fed2bd41149aaacabb233eb5eb".into())));
        assert_eq!(detect("https://exemple.com"), None);
    }

    #[test]
    fn titres_de_videos_nettoyes() {
        let (a, t, v) = clean_video_title("Daft Punk - One More Time (Official Video) [HD]", "Daft Punk");
        assert_eq!((a, t, v), (vec!["Daft Punk".to_string()], "One More Time".to_string(), None));
        let (a, t, v) = clean_video_title("Kölsch - Grey (Extended Mix) | Kompakt", "Kompakt");
        assert_eq!((a, t.as_str(), v.as_deref()), (vec!["Kölsch".to_string()], "Grey", Some("Extended Mix")));
        let (a, t, _) = clean_video_title("Innerbloom", "RÜFÜS DU SOL - Topic");
        assert_eq!((a, t.as_str()), (vec!["RÜFÜS DU SOL".to_string()], "Innerbloom"));
        let (_, t, _) = clean_video_title("Stromae - Alors on danse (Clip Officiel) #stromae", "");
        assert_eq!(t, "Alors on danse");
    }

    #[test]
    fn texte_csv_m3u() {
        let t = parse_text("1. Daft Punk - One More Time\n\nCalvin Harris - Summer (Radio Edit)\n");
        assert_eq!(t.len(), 2);
        assert_eq!(t[1].version.as_deref(), Some("Radio Edit"));
        let c = parse_csv("Titre;Artiste;ISRC;Durée\n\"One More Time\";Daft Punk;GBDUW0000059;5:20\n");
        assert_eq!((c[0].isrc.as_deref(), c[0].duration_ms), (Some("GBDUW0000059"), Some(320_000)));
        let m = parse_m3u("#EXTM3U\n#EXTINF:320,Daft Punk - One More Time\nE:/Musique/x.mp3\nE:/Musique/Kölsch - Grey.flac\n");
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].duration_ms, Some(320_000));
        assert_eq!(m[1].artists, ["Kölsch"]);
    }

    #[test]
    fn texte_colle_comme_un_lien_et_reimport() {
        let c = crate::db::open_in_memory().unwrap();
        c.execute("INSERT INTO volumes (id, uid, label) VALUES (1, 'v', 'v')", []).unwrap();
        c.execute(
            "INSERT INTO tracks (volume_id, rel_path, file_name, format, title, version, artists, main_artist, isrc) VALUES (1, 'a', 'a', 'mp3', 'Summer', 'Extended Mix', 'Calvin Harris', 'Calvin Harris', 'GBARL1400311')",
            [],
        )
        .unwrap();
        let lines = parse_text("Calvin Harris - Summer (Radio Edit)\nNobody - Nothing");
        let r = finish(&c, "text", "lien", "Ma liste".into(), lines).unwrap();
        assert_eq!(r.items[0].matched.status, "other_version", "Radio Edit demandé, Extended possédée");
        assert_eq!(r.items[1].matched.status, "missing");
        // ISRC identique : toujours présent.
        let r = finish(&c, "csv", "", "x".into(), vec![Line { title: "Autre titre".into(), isrc: Some("GBARL1400311".into()), ..Default::default() }]).unwrap();
        assert_eq!(r.items[0].matched.status, "present");
        // Réimport du même lien : ajoutés et retirés depuis.
        let r = finish(&c, "text", "lien", "Ma liste".into(), parse_text("Calvin Harris - Summer (Radio Edit)\nDaft Punk - Around the World")).unwrap();
        assert!(r.reimport);
        assert_eq!(r.added_since.len(), 1);
        assert_eq!(r.removed_since.len(), 1);
    }
}
