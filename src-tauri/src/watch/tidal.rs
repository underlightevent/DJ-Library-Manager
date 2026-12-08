//! Compte Tidal lié (optionnel), sur le même principe que Spotify.
//!
//! Connexion OAuth 2.1 avec PKCE (aucune clé secrète) : l'utilisateur crée gratuitement une
//! application sur developer.tidal.com, y déclare l'adresse de retour
//! `http://127.0.0.1:43821/callback` et colle son identifiant client dans les réglages.
//! Le navigateur s'ouvre sur la page de connexion de Tidal : le mot de passe n'est jamais tapé
//! dans l'application. Le jeton de renouvellement est rangé dans le trousseau du système ;
//! le jeton d'accès reste en mémoire.
//!
//! 0.9.37 : lier et délier le compte, voir ses playlists. 0.9.39 : importer une playlist
//! (lecture seule). La liste d'envies viendra ensuite (docs/IDEES.md).

use std::net::TcpListener;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;

use super::spotify::{challenge, random_token, wait_for_code, PORT, REDIRECT};
use crate::error::AppError;
use crate::online::http::{encode, Http, NetError};

const SCOPES: &str = "user.read playlists.read collection.read";
const AUTHORIZE: &str = "https://login.tidal.com/authorize";
const TOKEN_URL: &str = "https://auth.tidal.com/v1/oauth2/token";
const API: &str = "https://openapi.tidal.com/v2";
pub const KEY_REFRESH: &str = "tidal_refresh";
const SOURCE: &str = "tidal";

static ACCESS: Mutex<Option<(String, Instant)>> = Mutex::new(None);

pub fn authorize_url(client_id: &str, challenge: &str, state: &str) -> String {
    format!(
        "{AUTHORIZE}?response_type=code&client_id={}&redirect_uri={}&scope={}&code_challenge_method=S256&code_challenge={}&state={}",
        encode(client_id),
        encode(REDIRECT),
        encode(SCOPES),
        encode(challenge),
        encode(state)
    )
}

fn client_id(conn: &Connection) -> Result<String, AppError> {
    crate::settings::get(conn, "tidal_client_id")?
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AppError::InvalidSetting("identifiant client Tidal manquant".into()))
}

fn store_tokens(v: &Value) -> Result<String, AppError> {
    let access = v.get("access_token").and_then(|t| t.as_str()).ok_or_else(|| AppError::Network("jeton absent".into()))?;
    let expires = v.get("expires_in").and_then(|e| e.as_u64()).unwrap_or(3600);
    if let Some(r) = v.get("refresh_token").and_then(|t| t.as_str()) {
        crate::online::key_set(KEY_REFRESH, r)?;
    }
    if let Ok(mut a) = ACCESS.lock() {
        *a = Some((access.to_string(), Instant::now() + Duration::from_secs(expires.saturating_sub(60))));
    }
    Ok(access.to_string())
}

/// Nom du compte dans la réponse de `GET /users/me` (format JSON:API).
pub fn user_name(me: &Value) -> String {
    let attrs = me.get("data").and_then(|d| d.get("attributes"));
    attrs
        .and_then(|a| a.get("username").or_else(|| a.get("firstName")).or_else(|| a.get("email")))
        .and_then(|n| n.as_str())
        .filter(|n| !n.is_empty())
        .or_else(|| me.get("data").and_then(|d| d.get("id")).and_then(|i| i.as_str()))
        .unwrap_or("Tidal")
        .to_string()
}

fn headers(token: &str) -> Vec<(&'static str, String)> {
    vec![("Authorization", format!("Bearer {token}")), ("Accept", "application/vnd.api+json".to_string())]
}

fn get(http: &Http, token: &str, url: &str) -> Result<Value, NetError> {
    let h = headers(token);
    let refs: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
    http.send_json(SOURCE, "GET", url, &refs, None)
}

/// Lie le compte : ouvre la page de connexion de Tidal (`open`) et attend le retour.
/// Renvoie le nom du compte.
pub fn connect(http: &Http, conn: &Connection, open: impl Fn(&str) -> Result<(), String>) -> Result<String, AppError> {
    let id = client_id(conn)?;
    let listener = TcpListener::bind(("127.0.0.1", PORT)).map_err(|_| AppError::Network(format!("le port {PORT} est déjà utilisé sur cet ordinateur")))?;
    let verifier = random_token(64)?;
    let state = random_token(16)?;
    open(&authorize_url(&id, &challenge(&verifier), &state)).map_err(AppError::Network)?;
    let code = wait_for_code(listener, &state, "Tidal")?;
    let v = http.post_form_json(
        SOURCE,
        TOKEN_URL,
        &[("grant_type", "authorization_code"), ("code", &code), ("redirect_uri", REDIRECT), ("client_id", &id), ("code_verifier", &verifier)],
        false,
    )?;
    let token = store_tokens(&v)?;
    let name = get(http, &token, &format!("{API}/users/me")).map(|me| user_name(&me)).unwrap_or_else(|_| "Tidal".into());
    crate::settings::set(conn, "tidal_user", &name)?;
    Ok(name)
}

/// Délie le compte : efface le jeton du trousseau et le nom affiché.
pub fn disconnect(conn: &Connection) -> Result<(), AppError> {
    crate::online::key_set(KEY_REFRESH, "")?;
    if let Ok(mut a) = ACCESS.lock() {
        *a = None;
    }
    crate::settings::set(conn, "tidal_user", "")
}

fn access_token(http: &Http, conn: &Connection) -> Result<String, AppError> {
    if let Ok(a) = ACCESS.lock() {
        if let Some((t, until)) = a.as_ref() {
            if Instant::now() < *until {
                return Ok(t.clone());
            }
        }
    }
    let refresh = crate::online::key_get(KEY_REFRESH).ok_or_else(|| AppError::NotLinked("Tidal".into()))?;
    let id = client_id(conn)?;
    match http.post_form_json(SOURCE, TOKEN_URL, &[("grant_type", "refresh_token"), ("refresh_token", &refresh), ("client_id", &id)], false) {
        Ok(v) => store_tokens(&v),
        Err(NetError::Rejected { status: 400 | 401, .. }) => {
            let _ = disconnect(conn);
            Err(AppError::NotLinked("Tidal".into()))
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
pub fn playlists(http: &Http, conn: &Connection) -> Result<Vec<Playlist>, AppError> {
    let token = access_token(http, conn)?;
    let url = format!("{API}/playlists?filter%5Br.owners.id%5D=me&page%5Blimit%5D=50");
    let v = get(http, &token, &url)?;
    Ok(parse_playlists(&v))
}

pub fn parse_playlists(v: &Value) -> Vec<Playlist> {
    v.get("data")
        .and_then(|d| d.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let attrs = p.get("attributes")?;
                    Some(Playlist {
                        id: p.get("id")?.as_str()?.to_string(),
                        name: attrs.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string(),
                        count: attrs.get("numberOfItems").and_then(|n| n.as_u64()).unwrap_or(0) as u32,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Pays du compte (les morceaux disponibles en dépendent) ; « US » à défaut.
fn country(http: &Http, token: &str) -> String {
    get(http, token, &format!("{API}/users/me"))
        .ok()
        .and_then(|me| me.pointer("/data/attributes/country").and_then(|c| c.as_str()).map(String::from))
        .filter(|c| c.len() == 2)
        .unwrap_or_else(|| "US".into())
}

/// Morceaux d'une playlist du compte (import, lecture seule). Rend son nom et ses lignes.
pub fn playlist_lines(http: &Http, conn: &Connection, id: &str) -> Result<(String, Vec<crate::library::plimport::Line>), AppError> {
    let token = access_token(http, conn)?;
    let cc = country(http, &token);
    let head = get(http, &token, &format!("{API}/playlists/{}?countryCode={cc}", encode(id)))?;
    let name = head.pointer("/data/attributes/name").and_then(|n| n.as_str()).unwrap_or("Tidal").to_string();
    let mut tracks: Vec<(String, crate::library::plimport::Line)> = Vec::new();
    let mut url = Some(format!("{API}/playlists/{}/relationships/items?countryCode={cc}&include=items", encode(id)));
    for _ in 0..200 {
        let Some(u) = url.take() else { break };
        let page = get(http, &token, &u)?;
        let (t, next) = parse_items(&page);
        tracks.extend(t);
        url = next;
    }
    // Noms des artistes, par lots de 20 morceaux ; sans eux, le titre, l'ISRC et la durée
    // suffisent souvent à retrouver le morceau.
    for chunk in tracks.chunks_mut(20) {
        let ids: Vec<&str> = chunk.iter().map(|(i, _)| i.as_str()).collect();
        let u = format!("{API}/tracks?countryCode={cc}&include=artists&filter%5Bid%5D={}", encode(&ids.join(",")));
        if let Ok(v) = get(http, &token, &u) {
            let names = parse_artists(&v);
            for (tid, line) in chunk.iter_mut() {
                if let Some(a) = names.get(tid.as_str()) {
                    line.artists = a.clone();
                    line.raw = format!("{} - {}", a.join(", "), line.raw);
                }
            }
        }
    }
    Ok((name, tracks.into_iter().map(|(_, l)| l).collect()))
}

/// Durée ISO 8601 (« PT4M5S », « PT1H2M ») en millisecondes.
pub fn iso_duration_ms(s: &str) -> Option<i64> {
    let rest = s.strip_prefix("PT")?;
    let (mut total, mut num) = (0f64, String::new());
    for ch in rest.chars() {
        match ch {
            '0'..='9' | '.' => num.push(ch),
            'H' | 'M' | 'S' => {
                let n: f64 = num.parse().ok()?;
                num.clear();
                total += n * match ch { 'H' => 3600.0, 'M' => 60.0, _ => 1.0 };
            }
            _ => return None,
        }
    }
    Some((total * 1000.0).round() as i64)
}

/// Une page d'éléments de playlist (format JSON:API) : morceaux (identifiant, ligne) et page suivante.
pub fn parse_items(v: &Value) -> (Vec<(String, crate::library::plimport::Line)>, Option<String>) {
    let order: Vec<String> = v.get("data").and_then(|d| d.as_array()).map(|a| a.iter().filter(|x| x.get("type").and_then(|t| t.as_str()) == Some("tracks")).filter_map(|x| x.get("id")?.as_str().map(String::from)).collect()).unwrap_or_default();
    let included = v.get("included").and_then(|d| d.as_array()).cloned().unwrap_or_default();
    let out = order
        .into_iter()
        .filter_map(|id| {
            let t = included.iter().find(|x| x.get("type").and_then(|t| t.as_str()) == Some("tracks") && x.get("id").and_then(|i| i.as_str()) == Some(id.as_str()))?;
            let a = t.get("attributes")?;
            let title = a.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if title.is_empty() {
                return None;
            }
            let version = a.get("version").and_then(|x| x.as_str()).filter(|x| !x.is_empty()).map(String::from);
            let raw = match &version { Some(v) => format!("{title} ({v})"), None => title.clone() };
            Some((
                id,
                crate::library::plimport::Line {
                    raw,
                    title,
                    artists: Vec::new(),
                    version,
                    isrc: a.get("isrc").and_then(|x| x.as_str()).map(String::from),
                    duration_ms: a.get("duration").and_then(|d| d.as_str()).and_then(iso_duration_ms),
                },
            ))
        })
        .collect();
    let next = v.pointer("/links/next").and_then(|n| n.as_str()).map(|n| if n.starts_with('/') { format!("{API}{n}") } else { n.to_string() }).filter(|n| n.starts_with(API));
    (out, next)
}

/// Noms des artistes de chaque morceau d'une réponse `/tracks?include=artists`.
pub fn parse_artists(v: &Value) -> std::collections::HashMap<String, Vec<String>> {
    let included = v.get("included").and_then(|d| d.as_array()).cloned().unwrap_or_default();
    let name_of = |id: &str| included.iter().find(|x| x.get("type").and_then(|t| t.as_str()) == Some("artists") && x.get("id").and_then(|i| i.as_str()) == Some(id)).and_then(|x| x.pointer("/attributes/name")?.as_str().map(String::from));
    v.get("data")
        .and_then(|d| d.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| {
                    let id = t.get("id")?.as_str()?.to_string();
                    let names: Vec<String> = t.pointer("/relationships/artists/data")?.as_array()?.iter().filter_map(|r| name_of(r.get("id")?.as_str()?)).collect();
                    (!names.is_empty()).then_some((id, names))
                })
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adresse_de_connexion_et_reponses() {
        let u = authorize_url("abc", "defi", "etat");
        assert!(u.starts_with("https://login.tidal.com/authorize?response_type=code&client_id=abc"));
        assert!(u.contains("code_challenge_method=S256") && u.contains("state=etat"));
        assert!(u.contains(&format!("redirect_uri={}", encode(REDIRECT))));
        let me: Value = serde_json::from_str(r#"{"data":{"id":"123","type":"users","attributes":{"username":"dj_exemple"}}}"#).unwrap();
        assert_eq!(user_name(&me), "dj_exemple");
        let none: Value = serde_json::from_str(r#"{"data":{"id":"123","attributes":{}}}"#).unwrap();
        assert_eq!(user_name(&none), "123");
        let pl: Value = serde_json::from_str(r#"{"data":[{"id":"p1","type":"playlists","attributes":{"name":"Warm-up","numberOfItems":12}}]}"#).unwrap();
        let p = parse_playlists(&pl);
        assert_eq!((p[0].id.as_str(), p[0].name.as_str(), p[0].count), ("p1", "Warm-up", 12));

        assert_eq!(iso_duration_ms("PT4M5S"), Some(245_000));
        assert_eq!(iso_duration_ms("PT1H2M"), Some(3_720_000));
        assert_eq!(iso_duration_ms("PT3M20.5S"), Some(200_500));
        assert_eq!(iso_duration_ms("4:05"), None);
        let items: Value = serde_json::from_str(r#"{
            "data":[{"id":"11","type":"tracks"},{"id":"v1","type":"videos"},{"id":"22","type":"tracks"}],
            "included":[
                {"id":"22","type":"tracks","attributes":{"title":"Summer","version":"Extended Mix","isrc":"GBARL1400311","duration":"PT6M45S"}},
                {"id":"11","type":"tracks","attributes":{"title":"Grey","duration":"PT4M"}}
            ],
            "links":{"next":"/playlists/p1/relationships/items?page%5Bcursor%5D=abc"}}"#).unwrap();
        let (t, next) = parse_items(&items);
        assert_eq!(t.iter().map(|(i, _)| i.as_str()).collect::<Vec<_>>(), ["11", "22"], "ordre de la playlist, vidéos ignorées");
        assert_eq!((t[1].1.version.as_deref(), t[1].1.isrc.as_deref(), t[1].1.duration_ms), (Some("Extended Mix"), Some("GBARL1400311"), Some(405_000)));
        assert_eq!(next.as_deref(), Some("https://openapi.tidal.com/v2/playlists/p1/relationships/items?page%5Bcursor%5D=abc"));
        let piege: Value = serde_json::from_str(r#"{"data":[],"links":{"next":"https://exemple.com/x"}}"#).unwrap();
        assert!(parse_items(&piege).1.is_none());
        let ar: Value = serde_json::from_str(r#"{
            "data":[{"id":"22","type":"tracks","relationships":{"artists":{"data":[{"id":"a1","type":"artists"},{"id":"a2","type":"artists"}]}}}],
            "included":[{"id":"a1","type":"artists","attributes":{"name":"Calvin Harris"}},{"id":"a2","type":"artists","attributes":{"name":"Invité"}}]}"#).unwrap();
        assert_eq!(parse_artists(&ar)["22"], ["Calvin Harris", "Invité"]);
    }
}
