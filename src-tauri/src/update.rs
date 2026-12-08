//! Vérification des mises à jour : demande à GitHub le numéro de la dernière version
//! publiée. Rien n'est envoyé sur l'utilisateur ni sur sa bibliothèque. Désactivable
//! (Réglages › Mises à jour). L'installation reste un geste de l'utilisateur : sous Windows,
//! « Télécharger et installer » récupère l'installateur publié sur GitHub, vérifie son
//! empreinte puis le lance ; ailleurs, la page de téléchargement s'ouvre (D-406, D-893).

use std::time::Duration;

use serde::Serialize;

use crate::error::AppError;

/// Dépôt du projet, renommé « DJ-Library-Manager » en décembre 2026 (ancien nom « app-player »,
/// encore redirigé par GitHub et toujours accepté, D-923).
pub const REPO: &str = "https://github.com/underlightevent/DJ-Library-Manager/";
pub const OLD_REPO: &str = "https://github.com/underlightevent/app-player/";
pub const RELEASES_API: &str = "https://api.github.com/repos/underlightevent/DJ-Library-Manager/releases/latest";
pub const RELEASES_PAGE: &str = "https://github.com/underlightevent/DJ-Library-Manager/releases/latest";

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub newer: bool,
    pub url: String,
    pub notes: Option<String>,
    /// Installateur de cet ordinateur dans la version publiée (Windows : le « -setup.exe »).
    pub installer: Option<Installer>,
    /// Mise à jour signée disponible (Windows et Mac) : installable en un clic (D-909).
    pub signed: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Installer {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Empreinte SHA-256 publiée par GitHub (en hexadécimal).
    pub sha256: Option<String>,
}

/// Seules les adresses de téléchargement des versions publiées de l'application sont acceptées
/// (nouveau et ancien nom du dépôt).
pub fn allowed_download(url: &str) -> bool {
    [REPO, OLD_REPO].iter().any(|r| url.starts_with(&format!("{r}releases/download/")))
}

/// Pages du projet que l'application peut ouvrir dans le navigateur.
pub fn allowed_page(url: &str) -> bool {
    url.starts_with(REPO) || url.starts_with(OLD_REPO)
}

/// L'installateur qui convient à cet ordinateur, parmi les fichiers d'une version publiée.
pub fn pick_installer(assets: &serde_json::Value) -> Option<Installer> {
    let want = |n: &str| if cfg!(windows) { n.ends_with("_x64-setup.exe") } else { false };
    assets.as_array()?.iter().find_map(|a| {
        let name = a["name"].as_str()?;
        let url = a["browser_download_url"].as_str()?;
        if !want(name) || !allowed_download(url) || name.contains(['/', '\\']) {
            return None;
        }
        Some(Installer {
            name: name.to_string(),
            url: url.to_string(),
            size: a["size"].as_u64().unwrap_or(0),
            sha256: a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(|d| d.to_ascii_lowercase()),
        })
    })
}

fn agent(timeout: u64) -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(timeout)))
        .http_status_as_error(false)
        .build()
        .into()
}

/// Télécharge l'installateur dans un dossier temporaire et vérifie sa taille et son empreinte.
/// Rend le chemin du fichier prêt à lancer. Annulable (la tâche suit la progression).
pub fn download(inst: &Installer, task: &crate::tasks::TaskHandle) -> Result<std::path::PathBuf, AppError> {
    use sha2::{Digest, Sha256};
    use std::io::{Read, Write};
    if !allowed_download(&inst.url) || inst.name.contains(['/', '\\']) {
        return Err(AppError::InvalidSetting("adresse refusée".into()));
    }
    let Some(expected) = inst.sha256.clone() else {
        return Err(AppError::Network("empreinte de l'installateur absente".into()));
    };
    let dir = std::env::temp_dir().join("noise-update");
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(&inst.name);
    let mut resp = agent(1800)
        .get(&inst.url)
        .header("User-Agent", format!("noise/{}", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|e| AppError::Network(e.to_string()))?;
    if resp.status() != 200 {
        return Err(AppError::Network(format!("GitHub a répondu {}", resp.status())));
    }
    task.set_total(inst.size);
    let mut reader = resp.body_mut().with_config().limit(500 * 1024 * 1024).reader();
    let mut file = std::fs::File::create(&path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    let res: Result<(), AppError> = (|| {
        loop {
            if task.is_cancelled() {
                return Err(AppError::Cancelled);
            }
            let n = reader.read(&mut buf).map_err(|e| AppError::Network(e.to_string()))?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            hash.update(&buf[..n]);
            done += n as u64;
            task.progress(done);
        }
        file.flush()?;
        let got: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
        if (inst.size > 0 && done != inst.size) || got != expected {
            return Err(AppError::Network("fichier téléchargé incomplet ou modifié : installation annulée".into()));
        }
        Ok(())
    })();
    drop(file);
    if let Err(e) = res {
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

/// « v0.10.2 » → (0, 10, 2). Les suffixes (« -beta ») sont ignorés.
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let core = v.split(['-', '+']).next()?;
    let mut it = core.split('.').map(|p| p.parse::<u64>().ok());
    Some((it.next()??, it.next().flatten().unwrap_or(0), it.next().flatten().unwrap_or(0)))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

pub fn check() -> Result<UpdateInfo, AppError> {
    let mut resp = agent(15)
        .get(RELEASES_API)
        .header("User-Agent", format!("noise/{}", env!("CARGO_PKG_VERSION")))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| AppError::Network(e.to_string()))?;
    if resp.status() != 200 {
        return Err(AppError::Network(format!("GitHub a répondu {}", resp.status())));
    }
    let v: serde_json::Value = resp.body_mut().read_json().map_err(|e| AppError::Network(e.to_string()))?;
    let latest = v["tag_name"].as_str().unwrap_or_default().to_string();
    let current = env!("CARGO_PKG_VERSION").to_string();
    Ok(UpdateInfo {
        newer: is_newer(&latest, &current),
        url: v["html_url"].as_str().unwrap_or(RELEASES_PAGE).to_string(),
        notes: v["body"].as_str().map(|s| s.chars().take(2000).collect()),
        installer: pick_installer(&v["assets"]),
        signed: false,
        latest: latest.trim_start_matches('v').to_string(),
        current,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparaison_des_versions() {
        assert_eq!(parse_version("v0.10.2"), Some((0, 10, 2)));
        assert!(is_newer("v0.5.0", "0.4.0"));
        assert!(is_newer("v0.10.0", "0.9.9"), "comparaison numérique, pas alphabétique");
        assert!(!is_newer("v0.4.0", "0.4.0"));
        assert!(!is_newer("v0.3.0", "0.4.0"));
        assert!(!is_newer("", "0.4.0"));
        assert_eq!(parse_version("1.2.3-beta"), Some((1, 2, 3)));
    }

    #[test]
    fn choix_de_l_installateur() {
        let assets = serde_json::json!([
            { "name": "DJ.Library.Manager_0.9.28_universal.dmg", "size": 1, "digest": "sha256:AA", "browser_download_url": "https://github.com/underlightevent/app-player/releases/download/v0.9.28/DJ.Library.Manager_0.9.28_universal.dmg" },
            { "name": "DJ.Library.Manager_0.9.28_x64-setup.exe", "size": 8775441, "digest": "sha256:0507AB", "browser_download_url": "https://github.com/underlightevent/app-player/releases/download/v0.9.28/DJ.Library.Manager_0.9.28_x64-setup.exe" },
            { "name": "piege_x64-setup.exe", "size": 1, "digest": "sha256:00", "browser_download_url": "https://exemple.com/piege_x64-setup.exe" }
        ]);
        let got = pick_installer(&assets);
        if cfg!(windows) {
            let i = got.unwrap();
            assert_eq!(i.name, "DJ.Library.Manager_0.9.28_x64-setup.exe");
            assert_eq!(i.size, 8775441);
            assert_eq!(i.sha256.as_deref(), Some("0507ab"));
        } else {
            assert!(got.is_none());
        }
        // Nouveau nom du dépôt : accepté aussi ; un autre dépôt du même compte : refusé.
        assert!(allowed_download("https://github.com/underlightevent/DJ-Library-Manager/releases/download/v0.9.38/Noise_0.9.38_x64-setup.exe"));
        assert!(!allowed_download("https://github.com/underlightevent/autre/releases/download/v1/x.exe"));
        assert!(allowed_page("https://github.com/underlightevent/DJ-Library-Manager/releases/tag/v0.9.38"));
        assert!(!allowed_page("https://github.com/underlightevent/DJ-Library-Manager-faux/releases"));
        // Adresse hors de l'application : jamais retenue.
        let only_bad = serde_json::json!([assets[2].clone()]);
        assert!(pick_installer(&only_bad).is_none());
    }

    /// Vrai téléchargement d'un installateur publié (hors CI) : taille et empreinte vérifiées,
    /// fichier jamais lancé. `cargo test vrai_telechargement -- --ignored`
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn vrai_telechargement() {
        let mut resp = agent(30)
            .get("https://api.github.com/repos/underlightevent/DJ-Library-Manager/releases/tags/v0.9.28")
            .header("User-Agent", "dj-library-manager-test")
            .call()
            .unwrap();
        let v: serde_json::Value = resp.body_mut().read_json().unwrap();
        let inst = pick_installer(&v["assets"]).unwrap();
        let tasks = crate::tasks::Tasks::new(None);
        let path = download(&inst, &tasks.start("tasks.update", None)).unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), inst.size);
        // Empreinte fausse : refusé, fichier supprimé.
        let bad = Installer { sha256: Some("00".repeat(32)), ..inst.clone() };
        assert!(download(&bad, &tasks.start("tasks.update", None)).is_err());
        assert!(!path.exists());
    }

    /// Appel réel à GitHub (hors CI) : `cargo test vraie_verification -- --ignored`
    #[test]
    #[ignore]
    fn vraie_verification() {
        let u = check().unwrap();
        assert!(!u.latest.is_empty());
    }
}
