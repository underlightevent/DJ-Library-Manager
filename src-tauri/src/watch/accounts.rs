//! Comptes de streaming liés (optionnels) avec un compte développeur à soi : SoundCloud et
//! YouTube (0.9.38), sur le même principe que Spotify et Tidal (D-921).
//!
//! Connexion OAuth avec PKCE : le navigateur s'ouvre sur la page officielle du service, le mot
//! de passe n'est jamais tapé dans l'application. L'identifiant client est un réglage ; le
//! secret client (exigé par SoundCloud, parfois par Google) et le jeton de renouvellement sont
//! rangés dans le trousseau du système ; le jeton d'accès reste en mémoire.
//!
//! Services écartés (docs/DECISIONS.md, D-921) : Deezer (création d'applications fermée),
//! Amazon Music, Beatport, Qobuz (réservés à des partenaires), Apple Music (à vérifier sur un
//! vrai compte du programme développeur Apple avant de le proposer).

use std::collections::HashMap;
use std::net::TcpListener;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;

use super::spotify::{challenge, random_token, wait_for_code, PORT, REDIRECT};
use crate::error::AppError;
use crate::library::plimport::Line;
use crate::online::http::{encode, Http, NetError};

pub struct Service {
    pub id: &'static str,
    pub name: &'static str,
    authorize: &'static str,
    token: &'static str,
    scopes: &'static str,
    /// Paramètres ajoutés à la page de connexion (Google : jeton de renouvellement).
    extra: &'static str,
    /// « OAuth » (SoundCloud) ou « Bearer ».
    auth_scheme: &'static str,
    me_url: &'static str,
    playlists_url: &'static str,
    /// Le secret client est obligatoire (sinon facultatif, envoyé s'il est renseigné).
    secret_required: bool,
}

pub const SOUNDCLOUD: Service = Service {
    id: "soundcloud",
    name: "SoundCloud",
    authorize: "https://secure.soundcloud.com/authorize",
    token: "https://secure.soundcloud.com/oauth/token",
    scopes: "",
    extra: "",
    auth_scheme: "OAuth",
    me_url: "https://api.soundcloud.com/me",
    playlists_url: "https://api.soundcloud.com/me/playlists?show_tracks=false&linked_partitioning=true&limit=50",
    secret_required: true,
};

pub const YOUTUBE: Service = Service {
    id: "youtube",
    name: "YouTube",
    authorize: "https://accounts.google.com/o/oauth2/v2/auth",
    token: "https://oauth2.googleapis.com/token",
    scopes: "https://www.googleapis.com/auth/youtube.readonly",
    extra: "&access_type=offline&prompt=consent",
    auth_scheme: "Bearer",
    me_url: "https://youtube.googleapis.com/youtube/v3/channels?part=snippet&mine=true",
    playlists_url: "https://youtube.googleapis.com/youtube/v3/playlists?part=snippet%2CcontentDetails&mine=true&maxResults=50",
    secret_required: false,
};

pub fn service(id: &str) -> Option<&'static Service> {
    [&SOUNDCLOUD, &YOUTUBE].into_iter().find(|s| s.id == id)
}

pub fn key_refresh(s: &Service) -> String {
    format!("{}_refresh", s.id)
}
pub fn key_secret(s: &Service) -> String {
    format!("{}_secret", s.id)
}

static ACCESS: Mutex<Option<HashMap<&'static str, (String, Instant)>>> = Mutex::new(None);

pub fn authorize_url(s: &Service, client_id: &str, challenge: &str, state: &str) -> String {
    let scope = if s.scopes.is_empty() { String::new() } else { format!("&scope={}", encode(s.scopes)) };
    format!(
        "{}?response_type=code&client_id={}&redirect_uri={}{scope}&code_challenge_method=S256&code_challenge={}&state={}{}",
        s.authorize,
        encode(client_id),
        encode(REDIRECT),
        encode(challenge),
        encode(state),
        s.extra
    )
}

fn client_id(conn: &Connection, s: &Service) -> Result<String, AppError> {
    crate::settings::get(conn, &format!("{}_client_id", s.id))?
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| AppError::InvalidSetting(format!("identifiant client {} manquant", s.name)))
}

fn secret(s: &Service) -> Result<Option<String>, AppError> {
    match crate::online::key_get(&key_secret(s)) {
        Some(v) => Ok(Some(v)),
        None if s.secret_required => Err(AppError::InvalidSetting(format!("secret client {} manquant", s.name))),
        None => Ok(None),
    }
}

fn store_tokens(s: &Service, v: &Value) -> Result<String, AppError> {
    let access = v.get("access_token").and_then(|t| t.as_str()).ok_or_else(|| AppError::Network("jeton absent".into()))?;
    let expires = v.get("expires_in").and_then(|e| e.as_u64()).unwrap_or(3600);
    // SoundCloud : un jeton de renouvellement ne sert qu'une fois, le nouveau est gardé.
    if let Some(r) = v.get("refresh_token").and_then(|t| t.as_str()) {
        crate::online::key_set(&key_refresh(s), r)?;
    }
    if let Ok(mut a) = ACCESS.lock() {
        a.get_or_insert_with(HashMap::new).insert(s.id, (access.to_string(), Instant::now() + Duration::from_secs(expires.saturating_sub(60))));
    }
    Ok(access.to_string())
}

fn get(http: &Http, s: &Service, token: &str, url: &str) -> Result<Value, NetError> {
    let auth = format!("{} {token}", s.auth_scheme);
    http.send_json(s.id, "GET", url, &[("Authorization", auth.as_str()), ("Accept", "application/json")], None)
}

/// Nom du compte : SoundCloud `/me` (« username »), YouTube : titre de la chaîne.
pub fn user_name(s: &Service, me: &Value) -> String {
    let name = if s.id == "youtube" {
        me.pointer("/items/0/snippet/title").and_then(|v| v.as_str())
    } else {
        me.get("username").or_else(|| me.get("full_name")).and_then(|v| v.as_str())
    };
    name.filter(|n| !n.is_empty()).unwrap_or(s.name).to_string()
}

/// Lie le compte : ouvre la page de connexion du service (`open`) et attend le retour.
pub fn connect(http: &Http, conn: &Connection, s: &Service, open: impl Fn(&str) -> Result<(), String>) -> Result<String, AppError> {
    let id = client_id(conn, s)?;
    let secret = secret(s)?;
    let listener = TcpListener::bind(("127.0.0.1", PORT)).map_err(|_| AppError::Network(format!("le port {PORT} est déjà utilisé sur cet ordinateur")))?;
    let verifier = random_token(64)?;
    let state = random_token(16)?;
    open(&authorize_url(s, &id, &challenge(&verifier), &state)).map_err(AppError::Network)?;
    let code = wait_for_code(listener, &state, s.name)?;
    let mut form = vec![("grant_type", "authorization_code"), ("code", code.as_str()), ("redirect_uri", REDIRECT), ("client_id", id.as_str()), ("code_verifier", verifier.as_str())];
    if let Some(sec) = secret.as_deref() {
        form.push(("client_secret", sec));
    }
    let v = http.post_form_json(s.id, s.token, &form, false)?;
    let token = store_tokens(s, &v)?;
    let name = get(http, s, &token, s.me_url).map(|me| user_name(s, &me)).unwrap_or_else(|_| s.name.into());
    crate::settings::set(conn, &format!("{}_user", s.id), &name)?;
    Ok(name)
}

/// Délie le compte : efface le jeton du trousseau et le nom affiché (le secret client reste).
pub fn disconnect(conn: &Connection, s: &Service) -> Result<(), AppError> {
    crate::online::key_set(&key_refresh(s), "")?;
    if let Ok(mut a) = ACCESS.lock() {
        if let Some(m) = a.as_mut() {
            m.remove(s.id);
        }
    }
    crate::settings::set(conn, &format!("{}_user", s.id), "")
}

fn access_token(http: &Http, conn: &Connection, s: &Service) -> Result<String, AppError> {
    if let Ok(a) = ACCESS.lock() {
        if let Some((t, until)) = a.as_ref().and_then(|m| m.get(s.id)) {
            if Instant::now() < *until {
                return Ok(t.clone());
            }
        }
    }
    let refresh = crate::online::key_get(&key_refresh(s)).ok_or_else(|| AppError::NotLinked(s.name.into()))?;
    let id = client_id(conn, s)?;
    let secret = secret(s)?;
    let mut form = vec![("grant_type", "refresh_token"), ("refresh_token", refresh.as_str()), ("client_id", id.as_str())];
    if let Some(sec) = secret.as_deref() {
        form.push(("client_secret", sec));
    }
    match http.post_form_json(s.id, s.token, &form, false) {
        Ok(v) => store_tokens(s, &v),
        Err(NetError::Rejected { status: 400 | 401, .. }) => {
            let _ = disconnect(conn, s);
            Err(AppError::NotLinked(s.name.into()))
        }
        Err(e) => Err(e.into()),
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub count: u32,
}

/// Playlists du compte (première page, 50 au plus).
pub fn playlists(http: &Http, conn: &Connection, s: &Service) -> Result<Vec<Playlist>, AppError> {
    let token = access_token(http, conn, s)?;
    let v = get(http, s, &token, s.playlists_url)?;
    Ok(parse_playlists(s, &v))
}

pub fn parse_playlists(s: &Service, v: &Value) -> Vec<Playlist> {
    let str_of = |x: Option<&Value>| x.and_then(|v| v.as_str().map(String::from).or_else(|| v.as_u64().map(|n| n.to_string())));
    if s.id == "youtube" {
        let items = v.get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default();
        return items
            .iter()
            .filter_map(|p| {
                Some(Playlist {
                    id: str_of(p.get("id"))?,
                    name: p.pointer("/snippet/title").and_then(|t| t.as_str()).unwrap_or("").to_string(),
                    count: p.pointer("/contentDetails/itemCount").and_then(|n| n.as_u64()).unwrap_or(0) as u32,
                })
            })
            .collect();
    }
    // SoundCloud : liste directe, ou { collection: [...], next_href } avec linked_partitioning.
    let items = v.get("collection").and_then(|c| c.as_array()).or_else(|| v.as_array()).cloned().unwrap_or_default();
    items
        .iter()
        .filter_map(|p| {
            Some(Playlist {
                id: str_of(p.get("urn")).or_else(|| str_of(p.get("id")))?,
                name: p.get("title").and_then(|t| t.as_str()).unwrap_or("").to_string(),
                count: p.get("track_count").and_then(|n| n.as_u64()).unwrap_or(0) as u32,
            })
        })
        .collect()
}

/// Morceaux d'une playlist du compte (import, lecture seule). Rend son nom et ses lignes.
pub fn playlist_lines(http: &Http, conn: &Connection, s: &Service, id: &str) -> Result<(String, Vec<Line>), AppError> {
    let token = access_token(http, conn, s)?;
    let mut lines = Vec::new();
    if s.id == "youtube" {
        let head = get(http, s, &token, &format!("https://youtube.googleapis.com/youtube/v3/playlists?part=snippet&id={}", encode(id)))?;
        let name = head.pointer("/items/0/snippet/title").and_then(|x| x.as_str()).unwrap_or("YouTube").to_string();
        let mut page_token: Option<String> = None;
        for _ in 0..200 {
            let mut u = format!("https://youtube.googleapis.com/youtube/v3/playlistItems?part=snippet&maxResults=50&playlistId={}", encode(id));
            if let Some(t) = &page_token {
                u.push_str(&format!("&pageToken={}", encode(t)));
            }
            let page = get(http, s, &token, &u)?;
            lines.extend(crate::library::plimport::youtube_item_lines(&page));
            page_token = page.get("nextPageToken").and_then(|t| t.as_str()).map(String::from);
            if page_token.is_none() {
                break;
            }
        }
        return Ok((name, lines));
    }
    // SoundCloud : l'identifiant est une URN (« soundcloud:playlists:12 ») ou un nombre.
    let head = get(http, s, &token, &format!("https://api.soundcloud.com/playlists/{}?show_tracks=false", encode(id)))?;
    let name = head.get("title").and_then(|x| x.as_str()).unwrap_or("SoundCloud").to_string();
    let mut url = Some(format!("https://api.soundcloud.com/playlists/{}/tracks?linked_partitioning=true&limit=50", encode(id)));
    for _ in 0..200 {
        let Some(u) = url.take() else { break };
        let page = get(http, s, &token, &u)?;
        let (l, next) = soundcloud_tracks(&page);
        lines.extend(l);
        url = next;
    }
    Ok((name, lines))
}

/// Une page de morceaux SoundCloud : lignes et page suivante (seulement chez SoundCloud).
/// Le titre est souvent « Artiste - Titre » ; sinon l'artiste est celui des métadonnées
/// de l'éditeur, ou le compte qui a publié le morceau.
pub fn soundcloud_tracks(v: &Value) -> (Vec<Line>, Option<String>) {
    let items = v.get("collection").and_then(|c| c.as_array()).or_else(|| v.as_array()).cloned().unwrap_or_default();
    let lines = items
        .iter()
        .filter_map(|t| {
            let raw = t.get("title").and_then(|x| x.as_str()).filter(|x| !x.is_empty())?;
            let owner = t.pointer("/publisher_metadata/artist").and_then(|x| x.as_str()).filter(|x| !x.is_empty()).or_else(|| t.pointer("/user/username").and_then(|x| x.as_str())).unwrap_or("");
            let (artists, title, version) = crate::library::plimport::clean_video_title(raw, owner);
            Some(Line {
                raw: raw.to_string(),
                title,
                artists,
                version,
                isrc: t.pointer("/publisher_metadata/isrc").and_then(|x| x.as_str()).filter(|x| !x.is_empty()).map(String::from),
                duration_ms: t.get("duration").and_then(|d| d.as_i64()),
            })
        })
        .collect();
    let next = v.get("next_href").and_then(|n| n.as_str()).filter(|n| n.starts_with("https://api.soundcloud.com/")).map(String::from);
    (lines, next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresses_de_connexion_et_reponses() {
        let u = authorize_url(&SOUNDCLOUD, "abc", "defi", "etat");
        assert!(u.starts_with("https://secure.soundcloud.com/authorize?response_type=code&client_id=abc"));
        assert!(u.contains("code_challenge_method=S256") && u.contains("state=etat") && !u.contains("scope="));
        let y = authorize_url(&YOUTUBE, "id.apps.googleusercontent.com", "defi", "etat");
        assert!(y.contains("scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fyoutube.readonly"));
        assert!(y.ends_with("&access_type=offline&prompt=consent"), "jeton de renouvellement demandé à Google");
        assert!(y.contains(&format!("redirect_uri={}", encode(REDIRECT))));

        let me: Value = serde_json::from_str(r#"{"id":1,"username":"dj_exemple"}"#).unwrap();
        assert_eq!(user_name(&SOUNDCLOUD, &me), "dj_exemple");
        let ch: Value = serde_json::from_str(r#"{"items":[{"id":"UC1","snippet":{"title":"Chaîne exemple"}}]}"#).unwrap();
        assert_eq!(user_name(&YOUTUBE, &ch), "Chaîne exemple");
        assert_eq!(user_name(&YOUTUBE, &serde_json::json!({"items":[]})), "YouTube");

        let sc: Value = serde_json::from_str(r#"{"collection":[{"urn":"soundcloud:playlists:12","title":"Warm-up","track_count":9}],"next_href":null}"#).unwrap();
        let p = parse_playlists(&SOUNDCLOUD, &sc);
        assert_eq!((p[0].id.as_str(), p[0].name.as_str(), p[0].count), ("soundcloud:playlists:12", "Warm-up", 9));
        let old: Value = serde_json::from_str(r#"[{"id":34,"title":"Peak","track_count":3}]"#).unwrap();
        assert_eq!(parse_playlists(&SOUNDCLOUD, &old)[0].id, "34");
        let yt: Value = serde_json::from_str(r#"{"items":[{"id":"PL1","snippet":{"title":"Sets"},"contentDetails":{"itemCount":21}}]}"#).unwrap();
        let p = parse_playlists(&YOUTUBE, &yt);
        assert_eq!((p[0].id.as_str(), p[0].name.as_str(), p[0].count), ("PL1", "Sets", 21));
        assert!(service("deezer").is_none());

        let tr: Value = serde_json::from_str(r#"{"collection":[
            {"title":"Grey (Extended Mix)","duration":412000,"user":{"username":"Kölsch"},"publisher_metadata":{"isrc":"DEAA11500001"}},
            {"title":"Artiste A - Morceau B","duration":200000,"user":{"username":"un_label"}},
            {"title":"","user":{"username":"x"}}
        ],"next_href":"https://api.soundcloud.com/playlists/12/tracks?cursor=2"}"#).unwrap();
        let (l, next) = soundcloud_tracks(&tr);
        assert_eq!(l.len(), 2, "morceau sans titre ignoré");
        assert_eq!((l[0].artists.clone(), l[0].title.as_str(), l[0].version.as_deref()), (vec!["Kölsch".to_string()], "Grey", Some("Extended Mix")));
        assert_eq!((l[0].isrc.as_deref(), l[0].duration_ms), (Some("DEAA11500001"), Some(412000)));
        assert_eq!((l[1].artists.clone(), l[1].title.as_str()), (vec!["Artiste A".to_string()], "Morceau B"));
        assert!(next.is_some());
        let piege: Value = serde_json::from_str(r#"{"collection":[],"next_href":"https://exemple.com/x"}"#).unwrap();
        assert!(soundcloud_tracks(&piege).1.is_none(), "page suivante hors de SoundCloud refusée");
    }
}
