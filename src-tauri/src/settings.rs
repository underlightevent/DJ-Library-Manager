//! Réglages de l'application, rangés dans la table `settings`.
//!
//! Seules les clés connues sont acceptées, avec une liste de valeurs permises,
//! pour qu'une erreur de l'interface ne puisse pas enregistrer n'importe quoi.

use std::collections::BTreeMap;

use rusqlite::{params, Connection};

use crate::error::AppError;

/// (clé, valeurs permises, valeur par défaut)
const KNOWN: &[(&str, &[&str], &str)] = &[
    ("theme", &["light", "dark", "system"], "light"),
    // Lecteur du bas : répétition, lecture aléatoire, enchaînement automatique.
    ("player_repeat", &["off", "all", "one"], "off"),
    ("player_shuffle", &["true", "false"], "false"),
    ("player_autonext", &["true", "false"], "true"),
    // Lot A1 : raccourcis système (quand l'application n'est pas au premier plan).
    ("shortcuts_system", &["true", "false"], "false"),
    // Aide intégrée (lot F).
    ("tours_off", &["true", "false"], "false"),
    ("tips_off", &["true", "false"], "false"),
    ("task_overlay", &["true", "false"], "true"),
    // Lecture continue (lot C2).
    ("continuous_fade", &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"], "6"),
    ("continuous_space_lock", &["true", "false"], "true"),
    ("continuous_locked", &["true", "false"], "true"),
    ("continuous_fallback", &["true", "false"], "true"),
    ("continuous_target", &["-6", "-7", "-8", "-9", "-10", "-11", "-12", "-14"], "-9"),
    ("continuous_transition", &["fade", "filter", "echo", "cut"], "fade"),
    ("continuous_match_bpm", &["true", "false"], "true"),
    // Phase 8 : export XML vers Rekordbox (repères et étiquettes), dossier surveillé.
    ("rb_export_cues", &["off", "memory", "memory_hot"], "off"),
    ("rb_export_tags_comment", &["true", "false"], "false"),
    // 0.9.40 : enchaînements des sets exportés comme repères mémoire.
    ("rb_export_set_cues", &["true", "false"], "false"),
    ("downloads_watch", &["true", "false"], "false"),
    ("language", &["fr", "en"], "fr"),
    ("onboarding_done", &["true", "false"], "false"),
    ("table_density", &["compact", "comfortable"], "compact"),
    ("key_notation", &["camelot", "musical"], "camelot"),
    // 0.9.46 : taille du texte (en pourcentage).
    ("text_scale", &["90", "100", "110", "120", "130"], "100"),
    ("version_in_title", &["true", "false"], "true"),
    ("artist_in_title", &["true", "false"], "false"),
    ("artist_separator", &["comma", "ampersand", "semicolon"], "comma"),
    ("bpm_decimals", &["true", "false"], "false"),
    ("single_cover", &["true", "false"], "true"),
    ("cover_size", &["500", "600", "1000", "1400"], "1000"),
    // 0.9.40 : formes d'onde calculées dès l'indexation (sinon à la première écoute).
    ("waveform_on_index", &["true", "false"], "false"),
    // 0.9.40 : dossiers cloud, remettre « en ligne seulement » un morceau après son écoute.
    ("cloud_free_after_play", &["true", "false"], "false"),
    // Recherche en ligne (docs/SOURCES.md : Deezer et iTunes désactivés par défaut)
    ("src_musicbrainz", &["true", "false"], "true"),
    ("src_coverartarchive", &["true", "false"], "true"),
    ("src_acoustid", &["true", "false"], "true"),
    ("src_deezer", &["true", "false"], "false"),
    ("src_itunes", &["true", "false"], "false"),
    ("auto_threshold", &["70", "75", "80", "85", "90", "95", "100"], "90"),
    ("review_threshold", &["40", "45", "50", "55", "60", "65", "70"], "60"),
    ("replace_existing", &["true", "false"], "false"),
    ("auto_rename", &["inbox", "library", "never"], "inbox"),
    // Doublons et qualité (phase 3)
    (
        "duplicate_order",
        &["aiff,wav,flac", "aiff,flac,wav", "wav,aiff,flac", "wav,flac,aiff", "flac,aiff,wav", "flac,wav,aiff"],
        "aiff,wav,flac",
    ),
    ("low_bitrate", &["128", "160", "192", "256", "320"], "320"),
    // 0.9.40 : largeur minimale d'une pochette correcte.
    ("min_cover", &["300", "500", "600", "800", "1000", "1400"], "500"),
    // Rekordbox et mises à jour (phase 4)
    ("rekordbox_protected", &["true", "false"], "true"),
    ("update_check", &["true", "false"], "true"),
    // Phase 6 : rappel de sauvegarde (jours), colonne des pochettes.
    ("backup_remind", &["off", "7", "14", "30"], "off"),
    // Veille musicale (phase 5) : sources désactivées par défaut.
    ("watch_apple", &["true", "false"], "false"),
    ("watch_deezer", &["true", "false"], "false"),
    ("watch_musicbrainz", &["true", "false"], "false"),
    // Extraits de 30 s (au clic sur ▶ seulement) et site d'ouverture des titres.
    ("watch_preview", &["deezer", "apple", "off"], "deezer"),
    (
        "watch_open_with",
        &["source", "apple", "deezer", "spotify", "youtube", "youtube_music", "soundcloud", "beatport"],
        "source",
    ),
];

/// Réglages en texte libre (modèles, règles), avec leur valeur par défaut.
const FREE_TEXT: &[(&str, &str)] = &[
    ("rename_template", crate::rename::template::DEFAULT_TEMPLATE),
    ("rename_templates", "[]"),
    ("parse_pattern", "{artistes} - {titre}"),
    ("clean_rules", ""),
    ("online_contact", ""),
    ("inbox_last_target", ""),
    // 0.9.40 : « Après validation, déplacer vers [dossier] » (« disque|dossier », vide = désactivé).
    ("inbox_auto_target", ""),
    // 0.9.40 : playlists importées suivies (liste JSON).
    ("followed_imports", "[]"),
    ("spotify_client_id", ""),
    ("spotify_user", ""),
    ("watch_last", ""),
    // Labels favoris (liste JSON) et labels ajoutés par l'utilisateur.
    ("watch_labels_fav", "[]"),
    ("watch_labels_custom", "[]"),
    // Sauvegarde (phase 6) : dossier de destination et date de la dernière sauvegarde.
    ("backup_dest", ""),
    ("backup_last", ""),
    // Remaster : préréglages de l'utilisateur (liste JSON [{name, settings}]).
    ("remaster_presets", "[]"),
    // Phase 8 : dossier de téléchargements surveillé (vers l'Inbox).
    ("downloads_dir", ""),
    // 0.9.11 : logiciels DJ proposés à l'export (oublié dans la liste : n'était pas gardé).
    ("dj_software", "rekordbox"),
    // Lot A1 : raccourcis modifiés (JSON { action: [combinaisons] }).
    ("shortcuts", "{}"),
    ("audio_main_output", ""),
    ("audio_headphone_output", ""),
    // 0.9.40 : remplacements des caractères interdits choisis par l'utilisateur (JSON).
    ("char_replacements", "{}"),
    // 0.9.46 : couleurs choisies (JSON { accent, light: { bg, surface, text }, dark: {…} }).
    ("colors", "{}"),
];
const MAX_FREE_TEXT: usize = 100_000;

fn validate(key: &str, value: &str) -> Result<(), AppError> {
    if key == "char_replacements" {
        crate::rename::template::parse_replacements(value).map_err(AppError::InvalidSetting)?;
    }
    if key == "inbox_auto_target" && !value.is_empty() && value.split_once('|').and_then(|(v, _)| v.parse::<i64>().ok()).is_none() {
        return Err(AppError::InvalidSetting(format!("{key} = {value}")));
    }
    if FREE_TEXT.iter().any(|(k, _)| *k == key) {
        return if value.len() <= MAX_FREE_TEXT { Ok(()) } else { Err(AppError::InvalidSetting(format!("{key} trop long"))) };
    }
    match KNOWN.iter().find(|(k, _, _)| *k == key) {
        Some((_, allowed, _)) if allowed.contains(&value) => Ok(()),
        Some(_) => Err(AppError::InvalidSetting(format!("{key} = {value}"))),
        None => Err(AppError::InvalidSetting(key.to_string())),
    }
}

/// Tous les réglages, valeurs par défaut comprises.
pub fn get_all(conn: &Connection) -> Result<BTreeMap<String, String>, AppError> {
    let mut map: BTreeMap<String, String> = KNOWN
        .iter()
        .map(|(k, _, d)| (k.to_string(), d.to_string()))
        .chain(FREE_TEXT.iter().map(|(k, d)| (k.to_string(), d.to_string())))
        .collect();
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (key, value) = row?;
        // Une valeur devenue invalide (ancienne version) est ignorée au profit du défaut.
        if validate(&key, &value).is_ok() {
            map.insert(key, value);
        }
    }
    Ok(map)
}

/// Valeur d'un réglage (valeur par défaut comprise).
pub fn get(conn: &Connection, key: &str) -> Result<Option<String>, AppError> {
    Ok(get_all(conn)?.remove(key))
}

pub fn set(conn: &Connection, key: &str, value: &str) -> Result<(), AppError> {
    validate(key, value)?;
    conn.execute(
        "INSERT INTO settings (key, value, updated_at) VALUES (?1, ?2, unixepoch())
         ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
        params![key, value],
    )?;
    if key == "char_replacements" {
        crate::rename::template::set_user_replacements(value);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::open_in_memory;

    #[test]
    fn valeurs_par_defaut() {
        let conn = open_in_memory().unwrap();
        let all = get_all(&conn).unwrap();
        assert_eq!(all["theme"], "light");
        assert_eq!(all["language"], "fr");
    }

    #[test]
    fn enregistrer_puis_relire() {
        let conn = open_in_memory().unwrap();
        set(&conn, "theme", "dark").unwrap();
        set(&conn, "language", "en").unwrap();
        set(&conn, "theme", "system").unwrap();
        let all = get_all(&conn).unwrap();
        assert_eq!(all["theme"], "system");
        assert_eq!(all["language"], "en");
    }

    #[test]
    fn valeur_ou_cle_inconnue_refusee() {
        let conn = open_in_memory().unwrap();
        assert!(set(&conn, "theme", "rose").is_err());
        assert!(set(&conn, "inconnu", "x").is_err());
        assert_eq!(get_all(&conn).unwrap()["theme"], "light");
    }
}
