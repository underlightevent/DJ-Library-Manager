//! Glisser des morceaux hors de la fenêtre (Explorateur, Finder, clé USB, autre logiciel) : le
//! système en fait une COPIE. Le déplacement n'est jamais proposé au système, l'original reste donc
//! toujours en place (D-953).

use std::path::PathBuf;

use serde::Serialize;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DragOut {
    /// Morceaux confiés au système.
    pub count: usize,
    /// Morceaux laissés de côté : disque débranché ou fichier introuvable.
    pub missing: usize,
}

/// Garde les fichiers réellement présents ; compte les autres.
pub fn available(paths: Vec<Option<PathBuf>>) -> (Vec<PathBuf>, usize) {
    let total = paths.len();
    let found: Vec<PathBuf> = paths.into_iter().flatten().filter(|p| p.is_file()).collect();
    let missing = total - found.len();
    (found, missing)
}

/// Le pointeur est-il au-dessus d'une autre application (ou du bureau, de la barre des tâches) ?
/// Vrai aussi quand l'autre fenêtre est posée par-dessus la nôtre. `None` : le système ne le dit
/// pas, l'interface se fie alors au bord de la fenêtre.
#[cfg(windows)]
pub fn over_other_app() -> Option<bool> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetAncestor, GetCursorPos, GetWindowThreadProcessId, WindowFromPoint, GA_ROOT};
    let mut pt = POINT { x: 0, y: 0 };
    let mut pid = 0u32;
    // SAFETY : simples lectures de l'état du système, avec des adresses locales valides.
    unsafe {
        if GetCursorPos(&mut pt) == 0 {
            return None;
        }
        let w = WindowFromPoint(pt);
        if w.is_null() {
            return None;
        }
        GetWindowThreadProcessId(GetAncestor(w, GA_ROOT), &mut pid);
    }
    (pid != 0).then(|| pid != std::process::id())
}

#[cfg(not(windows))]
pub fn over_other_app() -> Option<bool> {
    None
}

/// Confie les fichiers au glisser-déposer du système et attend le relâchement de la souris.
#[cfg(any(windows, target_os = "macos"))]
pub fn run(window: &tauri::WebviewWindow, files: Vec<PathBuf>) -> Result<(), AppError> {
    let fail = |e: String| AppError::Io(std::io::Error::other(e));
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    let w = window.clone();
    window
        .run_on_main_thread(move || {
            let done = tx.clone();
            // La bibliothèque peut paniquer si Windows refuse un fichier : l'application continue.
            let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                drag::start_drag(
                    &w,
                    drag::DragItem::Files(files),
                    drag::Image::Raw(include_bytes!("../icons/32x32.png").to_vec()),
                    move |_, _| {
                        let _ = done.send(Ok(()));
                    },
                    drag::Options { mode: drag::DragMode::Copy, ..Default::default() },
                )
            }));
            match res {
                Ok(Ok(())) => {}
                Ok(Err(e)) => {
                    let _ = tx.send(Err(e.to_string()));
                }
                Err(_) => {
                    let _ = tx.send(Err("glisser refusé par le système".into()));
                }
            }
        })
        .map_err(|e| fail(e.to_string()))?;
    match rx.recv_timeout(std::time::Duration::from_secs(600)) {
        Ok(r) => r.map_err(fail),
        Err(_) => Ok(()),
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn run(_window: &tauri::WebviewWindow, _files: Vec<PathBuf>) -> Result<(), AppError> {
    Err(AppError::InvalidSetting("glisser non disponible sur ce système".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fichiers_absents_laisses_de_cote() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a.aiff");
        std::fs::write(&a, b"x").unwrap();
        let (found, missing) = available(vec![Some(a.clone()), Some(dir.path().join("absent.wav")), None, Some(dir.path().to_path_buf())]);
        assert_eq!(found, [a]);
        assert_eq!(missing, 3);
    }
}
