//! Compte Tidal lié (optionnel), sur le même principe que Spotify.
//!
//! Connexion OAuth 2.1 avec PKCE (aucune clé secrète) : l'utilisateur crée gratuitement une
//! application sur developer.tidal.com, y déclare l'adresse de retour
//! `http://127.0.0.1:43821/callback` et colle son identifiant client dans les réglages.
//! Le navigateur s'ouvre sur la page de connexion de Tidal : le mot de passe n'est jamais tapé
//! dans l'application. Le jeton de renouvellement est rangé dans le trousseau du système ;
//! le jeton d'accès reste en mémoire.
//!
//! Première étape (0.9.37) : lier et délier le compte, voir ses playlists. Les autres usages
//! (import de playlists, liste d'envies) viendront ensuite (docs/IDEES.md).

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
    }
}
