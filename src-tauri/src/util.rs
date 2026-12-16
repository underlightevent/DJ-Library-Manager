//! Petits outils communs.

use base64::Engine;

pub fn b64_encode(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

pub fn b64_decode(s: &str) -> Result<Vec<u8>, String> {
    // Accepte aussi une adresse « data:image/png;base64,… » venue du presse-papiers.
    let payload = s.split_once(";base64,").map(|(_, p)| p).unwrap_or(s);
    base64::engine::general_purpose::STANDARD.decode(payload.trim()).map_err(|e| e.to_string())
}

/// Drapeau « en cours » d'une tâche de fond, rendu à la fin de la tâche même si elle plante :
/// sans cela, l'action restait refusée jusqu'au redémarrage (0.9.46).
pub struct Release<'a>(pub &'a std::sync::atomic::AtomicBool);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        self.0.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Prend le drapeau ; None si la tâche tourne déjà.
pub fn take(flag: &'static std::sync::atomic::AtomicBool) -> Option<Release<'static>> {
    (!flag.swap(true, std::sync::atomic::Ordering::SeqCst)).then(|| Release(flag))
}
