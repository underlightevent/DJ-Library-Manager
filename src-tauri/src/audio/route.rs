//! Sorties audio (lot C2) : sortie principale (la salle) et sortie casque facultative.
//! Priorité sur la sortie principale : lecture continue, puis Studio, puis lecteur et extraits.
//! Tant que la lecture continue est active, le lecteur, les extraits et le Studio ne jouent
//! que sur la sortie casque, ou sont bloqués.

use std::sync::Mutex;

use rodio::cpal::traits::HostTrait;

struct Route {
    continuous: bool,
    headphone: Option<String>,
}

static ROUTE: Mutex<Route> = Mutex::new(Route { continuous: false, headphone: None });

pub fn set_continuous(on: bool) {
    if let Ok(mut r) = ROUTE.lock() {
        r.continuous = on;
    }
}

pub fn set_headphone(name: Option<String>) {
    if let Ok(mut r) = ROUTE.lock() {
        r.headphone = name.filter(|n| !n.trim().is_empty());
    }
}

/// Lecture continue en cours ?
#[allow(dead_code)]
pub fn continuous() -> bool {
    ROUTE.lock().map(|r| r.continuous).unwrap_or(false)
}

/// Sortie à utiliser par le lecteur, les extraits et le Studio : `Ok(None)` sortie principale
/// (par défaut), `Ok(Some(nom))` sortie casque, `Err` bloqué (lecture continue sans casque).
pub fn secondary_output() -> Result<Option<String>, ()> {
    let r = ROUTE.lock().map_err(|_| ())?;
    if !r.continuous {
        return Ok(None);
    }
    match &r.headphone {
        Some(n) => Ok(Some(n.clone())),
        None => Err(()),
    }
}

/// Noms des sorties audio de l'ordinateur.
pub fn output_names() -> Vec<String> {
    let host = rodio::cpal::default_host();
    host.output_devices().map(|d| d.map(|x| x.to_string()).collect()).unwrap_or_default()
}

/// Ouvre une sortie : par son nom, ou la sortie par défaut. Une sortie introuvable donne la
/// sortie par défaut (`fell_back` vrai).
pub fn open(name: Option<&str>) -> Result<(rodio::MixerDeviceSink, bool), String> {
    open_watched(name, None)
}

/// Comme `open`, et `lost` passe à vrai si la sortie disparaît (carte son débranchée).
pub fn open_watched(name: Option<&str>, lost: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>) -> Result<(rodio::MixerDeviceSink, bool), String> {
    let mut device = None;
    let mut fell_back = false;
    if let Some(n) = name.filter(|n| !n.trim().is_empty()) {
        let host = rodio::cpal::default_host();
        device = host.output_devices().ok().and_then(|mut devs| devs.find(|d| d.to_string() == n));
        fell_back = device.is_none();
    }
    let builder = match device {
        Some(d) => rodio::DeviceSinkBuilder::from_device(d),
        None => rodio::DeviceSinkBuilder::from_default_device(),
    }
    .map_err(|e| e.to_string())?;
    let flag = lost.clone();
    let mut s = builder
        .with_error_callback(move |e| {
            log::warn!("Sortie son : {e}");
            if let Some(f) = &flag {
                f.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        })
        .open_stream()
        .map_err(|e| e.to_string())?;
    s.log_on_drop(false);
    Ok((s, fell_back))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn priorites() {
        set_headphone(None);
        set_continuous(false);
        assert_eq!(secondary_output(), Ok(None));
        set_continuous(true);
        assert_eq!(secondary_output(), Err(()), "lecture continue sans casque : bloqué");
        set_headphone(Some("Casque".into()));
        assert_eq!(secondary_output(), Ok(Some("Casque".into())));
        set_continuous(false);
        set_headphone(None);
    }
}
