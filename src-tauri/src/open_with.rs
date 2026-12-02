//! Ouvrir un fichier audio avec l'application (lecteur par défaut de l'ordinateur).
//!
//! Le fichier est seulement lu : jamais modifié, déplacé ni ajouté à la bibliothèque.
//! Les chemins reçus (au démarrage, depuis une seconde ouverture, ou du Finder sur Mac)
//! sont mis de côté ; l'interface les reprend dès qu'elle est prête.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::Connection;
use tauri::{AppHandle, Emitter, Manager};

use crate::library::Library;

static PENDING: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Fichiers audio existants parmi les arguments de lancement (le premier est le programme).
pub fn audio_args(args: impl IntoIterator<Item = String>, cwd: Option<&Path>) -> Vec<String> {
    args.into_iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .map(|a| {
            let p = PathBuf::from(&a);
            match cwd {
                Some(dir) if p.is_relative() => dir.join(p),
                _ => p,
            }
        })
        .filter(|p| p.is_file() && crate::tags::is_audio_path(p))
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// Fichiers reçus : mis de côté, l'interface est prévenue et la fenêtre passe devant.
pub fn received(app: &AppHandle, files: Vec<String>) {
    if files.is_empty() {
        return;
    }
    log::info!("Ouverture de {} fichier(s) depuis le système", files.len());
    if let Ok(mut p) = PENDING.lock() {
        p.extend(files);
    }
    let _ = app.emit("open-files", ());
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Fichiers en attente (vidés à la lecture).
pub fn take() -> Vec<String> {
    PENDING.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default()
}

fn norm(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.trim_end_matches('/').to_string();
    if cfg!(any(windows, target_os = "macos")) {
        s.to_lowercase()
    } else {
        s
    }
}

/// Le morceau de la bibliothèque qui est exactement ce fichier (même chemin complet).
pub fn library_id(lib: &Library, conn: &Connection, path: &Path) -> Option<i64> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let mounts = lib.mounts();
    let want = norm(path);
    let mut st = conn
        .prepare("SELECT id, volume_id, rel_path FROM tracks WHERE file_name = ?1 COLLATE NOCASE AND status != 'quarantined'")
        .ok()?;
    let rows = st.query_map([&name], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?))).ok()?;
    for (id, vol, rel) in rows.flatten() {
        if let Some(m) = mounts.get(&vol) {
            if norm(&crate::library::volumes::join_rel(m, &rel)) == want {
                return Some(id);
            }
        }
    }
    None
}

/// Ouvre les réglages « Applications par défaut » de l'ordinateur (Windows).
/// Windows ne laisse pas une application se déclarer lecteur par défaut toute seule :
/// c'est l'utilisateur qui choisit, dans cette fenêtre.
pub fn open_default_apps() -> bool {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer").arg("ms-settings:defaultapps").spawn().is_ok()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_existing_audio_files() {
        let dir = std::env::temp_dir().join(format!("djlm-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mp3 = dir.join("a.mp3");
        let txt = dir.join("b.txt");
        std::fs::write(&mp3, b"x").unwrap();
        std::fs::write(&txt, b"x").unwrap();
        let args = vec!["prog.exe".to_string(), "--flag".into(), "a.mp3".into(), txt.to_string_lossy().into_owned(), dir.join("missing.wav").to_string_lossy().into_owned()];
        let got = audio_args(args, Some(&dir));
        assert_eq!(got, vec![mp3.to_string_lossy().into_owned()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn paths_compare_without_case_or_slash_differences() {
        if cfg!(windows) {
            assert_eq!(norm(Path::new("E:\\Musics\\A.mp3")), norm(Path::new("e:/musics/a.MP3")));
        }
    }
}
