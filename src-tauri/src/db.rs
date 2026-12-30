//! Base de données locale SQLite et ses migrations.
//!
//! Chaque migration est une étape numérotée. Le numéro de la dernière étape
//! appliquée est rangé dans `PRAGMA user_version`. On n'efface ni ne modifie
//! jamais une migration déjà publiée : on en ajoute une nouvelle à la fin.

use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::error::AppError;

/// Liste ordonnée des migrations. L'index + 1 donne le numéro de version.
const MIGRATIONS: &[&str] = &[
    // 1 — Réglages de l'application (thème, langue, etc.).
    "CREATE TABLE settings (
        key        TEXT PRIMARY KEY NOT NULL,
        value      TEXT NOT NULL,
        updated_at INTEGER NOT NULL DEFAULT (unixepoch())
    );",
    // 2 — Bibliothèque : volumes, racines, morceaux, artistes, état des champs.
    "CREATE TABLE volumes (
        id         INTEGER PRIMARY KEY,
        uid        TEXT NOT NULL UNIQUE,
        label      TEXT NOT NULL DEFAULT '',
        last_mount TEXT
    );
    CREATE TABLE roots (
        id        INTEGER PRIMARY KEY,
        volume_id INTEGER NOT NULL REFERENCES volumes(id),
        rel_path  TEXT NOT NULL,
        kind      TEXT NOT NULL DEFAULT 'library',
        added_at  INTEGER NOT NULL DEFAULT (unixepoch()),
        UNIQUE (volume_id, rel_path)
    );
    CREATE TABLE tracks (
        id           INTEGER PRIMARY KEY,
        volume_id    INTEGER NOT NULL REFERENCES volumes(id),
        rel_path     TEXT NOT NULL,
        file_name    TEXT NOT NULL,
        root_id      INTEGER REFERENCES roots(id) ON DELETE SET NULL,
        size         INTEGER NOT NULL DEFAULT 0,
        mtime        INTEGER NOT NULL DEFAULT 0,
        format       TEXT NOT NULL DEFAULT '',
        codec        TEXT,
        bitrate      INTEGER,
        sample_rate  INTEGER,
        bit_depth    INTEGER,
        channels     INTEGER,
        duration_ms  INTEGER,
        audio_hash   TEXT,
        title        TEXT,
        version      TEXT,
        artists      TEXT,
        main_artist  TEXT,
        album        TEXT,
        year         INTEGER,
        genre        TEXT,
        bpm          REAL,
        musical_key  TEXT,
        rating       INTEGER NOT NULL DEFAULT 0,
        remixer      TEXT,
        label        TEXT,
        cover_count  INTEGER NOT NULL DEFAULT 0,
        cover_width  INTEGER,
        cover_height INTEGER,
        wav_desync   INTEGER NOT NULL DEFAULT 0,
        status       TEXT NOT NULL DEFAULT 'ok',
        error        TEXT,
        indexed_at   INTEGER,
        UNIQUE (volume_id, rel_path)
    );
    CREATE INDEX tracks_root ON tracks(root_id);
    CREATE INDEX tracks_status ON tracks(status);
    CREATE INDEX tracks_hash ON tracks(audio_hash);
    CREATE TABLE track_artists (
        track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        name     TEXT NOT NULL,
        PRIMARY KEY (track_id, position)
    );
    CREATE TABLE field_state (
        track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
        field    TEXT NOT NULL,
        locked   INTEGER NOT NULL DEFAULT 0,
        source   TEXT NOT NULL DEFAULT 'file',
        PRIMARY KEY (track_id, field)
    );
    CREATE TABLE artist_exceptions (
        name TEXT PRIMARY KEY COLLATE NOCASE
    );
    INSERT INTO artist_exceptions(name) VALUES
        ('Above & Beyond'), ('Simon & Garfunkel'), ('Earth, Wind & Fire'),
        ('Crosby, Stills, Nash & Young'), ('Chase & Status'), ('Sigma & Example'),
        ('Mumford & Sons'), ('Florence + The Machine'), ('Lost & Found');
    CREATE VIRTUAL TABLE tracks_fts USING fts5(
        title, version, artists, album, genre, file_name,
        content='tracks', content_rowid='id',
        tokenize='unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER tracks_ai AFTER INSERT ON tracks BEGIN
        INSERT INTO tracks_fts(rowid, title, version, artists, album, genre, file_name)
        VALUES (new.id, new.title, new.version, new.artists, new.album, new.genre, new.file_name);
    END;
    CREATE TRIGGER tracks_ad AFTER DELETE ON tracks BEGIN
        INSERT INTO tracks_fts(tracks_fts, rowid, title, version, artists, album, genre, file_name)
        VALUES ('delete', old.id, old.title, old.version, old.artists, old.album, old.genre, old.file_name);
    END;
    CREATE TRIGGER tracks_au AFTER UPDATE OF title, version, artists, album, genre, file_name ON tracks BEGIN
        INSERT INTO tracks_fts(tracks_fts, rowid, title, version, artists, album, genre, file_name)
        VALUES ('delete', old.id, old.title, old.version, old.artists, old.album, old.genre, old.file_name);
        INSERT INTO tracks_fts(rowid, title, version, artists, album, genre, file_name)
        VALUES (new.id, new.title, new.version, new.artists, new.album, new.genre, new.file_name);
    END;",
    // 3 — Historique des opérations (annulation, même après redémarrage).
    "CREATE TABLE history_batches (
        id         INTEGER PRIMARY KEY,
        label      TEXT NOT NULL,
        detail     TEXT,
        created_at INTEGER NOT NULL DEFAULT (unixepoch()),
        undone     INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE history_ops (
        id       INTEGER PRIMARY KEY,
        batch_id INTEGER NOT NULL REFERENCES history_batches(id) ON DELETE CASCADE,
        kind     TEXT NOT NULL,
        track_id INTEGER,
        before   TEXT NOT NULL,
        after    TEXT NOT NULL
    );
    CREATE INDEX history_ops_batch ON history_ops(batch_id);
    CREATE TABLE history_blobs (
        hash TEXT PRIMARY KEY,
        mime TEXT NOT NULL,
        data BLOB NOT NULL
    );",
    // 4 — Formes d'onde en cache.
    "CREATE TABLE waveforms (
        track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        size     INTEGER NOT NULL,
        mtime    INTEGER NOT NULL,
        data     BLOB NOT NULL
    );",
    // 5 — Recherche en ligne : empreintes, cache, journal des appels, résultats, file d'attente, Inbox.
    "CREATE TABLE fingerprints (
        track_id    INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        size        INTEGER NOT NULL,
        mtime       INTEGER NOT NULL,
        duration_s  INTEGER NOT NULL,
        fingerprint TEXT NOT NULL,
        raw         BLOB
    );
    CREATE TABLE online_cache (
        key        TEXT PRIMARY KEY,
        body       BLOB NOT NULL,
        fetched_at INTEGER NOT NULL
    );
    CREATE TABLE online_calls (
        id          INTEGER PRIMARY KEY,
        ts_ms       INTEGER NOT NULL,
        source      TEXT NOT NULL,
        status      INTEGER NOT NULL,
        duration_ms INTEGER NOT NULL,
        cached      INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX online_calls_ts ON online_calls(ts_ms);
    CREATE TABLE online_results (
        track_id   INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        status     TEXT NOT NULL,
        score      INTEGER NOT NULL DEFAULT 0,
        candidates TEXT NOT NULL DEFAULT '[]',
        applied    TEXT,
        detail     TEXT,
        updated_at INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE INDEX online_results_status ON online_results(status);
    CREATE TABLE online_queue (
        track_id     INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        requested_at INTEGER NOT NULL DEFAULT (unixepoch()),
        attempts     INTEGER NOT NULL DEFAULT 0
    );
    CREATE TABLE inbox_items (
        track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        state    TEXT NOT NULL DEFAULT 'pending',
        added_at INTEGER NOT NULL DEFAULT (unixepoch())
    );",
    // 6 — Doublons, quarantaine et contrôle qualité (phase 3).
    "CREATE TABLE quarantine (
        id        INTEGER PRIMARY KEY,
        track_id  INTEGER UNIQUE REFERENCES tracks(id) ON DELETE SET NULL,
        volume_id INTEGER NOT NULL REFERENCES volumes(id),
        orig_rel  TEXT NOT NULL,
        quar_rel  TEXT NOT NULL,
        size      INTEGER NOT NULL DEFAULT 0,
        reason    TEXT,
        added_at  INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE duplicate_groups (
        id            INTEGER PRIMARY KEY,
        kind          TEXT NOT NULL,
        keeper_id     INTEGER,
        keeper_manual INTEGER NOT NULL DEFAULT 0,
        created_at    INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE duplicate_members (
        group_id   INTEGER NOT NULL REFERENCES duplicate_groups(id) ON DELETE CASCADE,
        track_id   INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
        similarity REAL,
        PRIMARY KEY (group_id, track_id)
    );
    CREATE INDEX duplicate_members_track ON duplicate_members(track_id);
    CREATE TABLE not_duplicates (
        a INTEGER NOT NULL,
        b INTEGER NOT NULL,
        PRIMARY KEY (a, b)
    );
    CREATE TABLE quality (
        track_id     INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        size         INTEGER NOT NULL,
        mtime        INTEGER NOT NULL,
        verdict      TEXT NOT NULL,
        cutoff_hz    INTEGER,
        decode_errors INTEGER NOT NULL DEFAULT 0,
        truncated    INTEGER NOT NULL DEFAULT 0,
        detail       TEXT,
        analyzed_at  INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE INDEX quality_verdict ON quality(verdict);",
    // 7 — Rekordbox, journal des chemins, playlists et filtres intelligents (phase 4).
    "CREATE TABLE rekordbox_tracks (
        track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        rb_id    TEXT,
        location TEXT NOT NULL
    );
    CREATE TABLE rekordbox_import (
        id          INTEGER PRIMARY KEY CHECK (id = 1),
        file        TEXT NOT NULL,
        imported_at INTEGER NOT NULL,
        xml_tracks  INTEGER NOT NULL,
        matched     INTEGER NOT NULL
    );
    CREATE TABLE rekordbox_reload (
        track_id   INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        changed_at INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE path_journal (
        id           INTEGER PRIMARY KEY,
        track_id     INTEGER,
        old_path     TEXT NOT NULL,
        new_path     TEXT NOT NULL,
        in_rekordbox INTEGER NOT NULL DEFAULT 0,
        at           INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE playlists (
        id         INTEGER PRIMARY KEY,
        name       TEXT NOT NULL,
        kind       TEXT NOT NULL DEFAULT 'static',
        rules      TEXT,
        created_at INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE playlist_tracks (
        playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
        track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
        position    INTEGER NOT NULL,
        PRIMARY KEY (playlist_id, track_id)
    );",
    // 8 — MP3 : le tag ID3v2 est désormais sauté avant le décodage (docs/DECISIONS.md, D-413).
    // Quelques MP3 étaient décodés de travers (pochette prise pour du son) : leurs empreintes,
    // formes d'onde et analyses de qualité sont recalculées. Aucune donnée de l'utilisateur
    // n'est perdue (ce sont des calculs refaits automatiquement ou à la demande).
    "UPDATE tracks SET audio_hash = NULL WHERE format = 'mp3';
    DELETE FROM fingerprints WHERE track_id IN (SELECT id FROM tracks WHERE format = 'mp3');
    DELETE FROM waveforms WHERE track_id IN (SELECT id FROM tracks WHERE format = 'mp3');
    DELETE FROM quality WHERE track_id IN (SELECT id FROM tracks WHERE format = 'mp3');",
    // 9 — Relecture de tous les fichiers au prochain scan, même inchangés : les titres
    // « Artiste - Titre » sont désormais séparés à la lecture (docs/DECISIONS.md, D-414).
    // Les champs verrouillés ne sont jamais remplacés par une relecture.
    "ALTER TABLE tracks ADD COLUMN reread INTEGER NOT NULL DEFAULT 0;
    UPDATE tracks SET reread = 1;",
    // 10 — Veille musicale : liste d'envies (phase 5).
    "CREATE TABLE wishlist (
        id           INTEGER PRIMARY KEY,
        title        TEXT NOT NULL,
        artists      TEXT NOT NULL DEFAULT '',
        version      TEXT,
        label        TEXT,
        release_date TEXT,
        isrc         TEXT,
        cover_url    TEXT,
        source       TEXT NOT NULL,
        source_url   TEXT,
        kind         TEXT NOT NULL DEFAULT 'track',
        status       TEXT NOT NULL DEFAULT 'wanted',
        track_id     INTEGER REFERENCES tracks(id) ON DELETE SET NULL,
        match_key    TEXT NOT NULL,
        added_at     INTEGER NOT NULL DEFAULT (unixepoch()),
        deleted      INTEGER NOT NULL DEFAULT 0
    );
    CREATE INDEX wishlist_key ON wishlist(match_key);",
    // 11 — Outils du DJ (phase 6) : étiquettes, historique de jeu, volume perçu, analyse.
    "CREATE TABLE user_tags (
        id    INTEGER PRIMARY KEY,
        name  TEXT NOT NULL UNIQUE COLLATE NOCASE,
        color TEXT NOT NULL DEFAULT 'gray'
    );
    CREATE TABLE track_user_tags (
        track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
        tag_id   INTEGER NOT NULL REFERENCES user_tags(id) ON DELETE CASCADE,
        PRIMARY KEY (track_id, tag_id)
    );
    CREATE INDEX track_user_tags_tag ON track_user_tags(tag_id);
    CREATE TABLE plays (
        id        INTEGER PRIMARY KEY,
        track_id  INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
        played_at TEXT NOT NULL,
        source    TEXT NOT NULL,
        UNIQUE (track_id, played_at, source)
    );
    CREATE INDEX plays_track ON plays(track_id);
    CREATE TABLE loudness (
        track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        size     INTEGER NOT NULL,
        mtime    INTEGER NOT NULL,
        lufs     REAL,
        peak_db  REAL,
        analyzed_at INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE analysis (
        track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        size     INTEGER NOT NULL,
        mtime    INTEGER NOT NULL,
        bpm      REAL,
        musical_key TEXT,
        energy   INTEGER,
        analyzed_at INTEGER NOT NULL DEFAULT (unixepoch())
    );",
    // 12 — Remaster (phase 7) : réglages utilisés par morceau.
    "CREATE TABLE remaster (
        track_id   INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        settings   TEXT NOT NULL,
        updated_at INTEGER NOT NULL DEFAULT (unixepoch())
    );",
    // 13 — Phase 8 : structure des morceaux (grille, sections, repères, silences, profil) et part de voix.
    "CREATE TABLE structure (
        track_id        INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        size            INTEGER NOT NULL,
        mtime           INTEGER NOT NULL,
        data            TEXT NOT NULL,
        lead_silence_ms INTEGER,
        tail_silence_ms INTEGER,
        analyzed_at     INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE vocals (
        track_id    INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        size        INTEGER NOT NULL,
        mtime       INTEGER NOT NULL,
        ratio       REAL NOT NULL,
        analyzed_at INTEGER NOT NULL DEFAULT (unixepoch())
    );",
    // 14 — Langue et paroles retranscrites (détection des voix).
    "ALTER TABLE vocals ADD COLUMN language TEXT;
    ALTER TABLE vocals ADD COLUMN lang_conf REAL;
    ALTER TABLE vocals ADD COLUMN lyrics TEXT;",
    // 15 — Paroles trouvées en ligne ; catalogue des genres (rempli avec ceux de la
    // bibliothèque, l'écriture la plus fréquente d'abord).
    "CREATE TABLE lyrics (
        track_id     INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        found        INTEGER NOT NULL,
        instrumental INTEGER NOT NULL DEFAULT 0,
        language     TEXT,
        text         TEXT,
        source       TEXT,
        searched_at  INTEGER NOT NULL DEFAULT (unixepoch())
    );
    CREATE TABLE genres (
        name       TEXT PRIMARY KEY COLLATE NOCASE,
        created_at INTEGER NOT NULL DEFAULT (unixepoch())
    );
    INSERT OR IGNORE INTO genres (name)
        SELECT trim(genre) FROM tracks WHERE genre IS NOT NULL AND trim(genre) <> ''
        GROUP BY trim(genre) ORDER BY COUNT(*) DESC;",
    // 16 — Réglages des enchaînements d'un set ; fichiers d'export écrits par l'application
    // (pour ne jamais écraser un fichier qui ne vient pas d'elle).
    "CREATE TABLE set_mixes (
        playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
        a_id        INTEGER NOT NULL,
        b_id        INTEGER NOT NULL,
        opts        TEXT NOT NULL,
        PRIMARY KEY (playlist_id, a_id, b_id)
    );
    CREATE TABLE export_files (
        path TEXT PRIMARY KEY,
        sha  TEXT NOT NULL
    );",
    // 17 — Dossiers cloud et bibliothèque partagée entre ordinateurs (phase 9) : service du
    // dossier, identifiant partagé ; playlists identifiées et datées ; suppressions retenues ;
    // dernier fichier repris de chaque autre ordinateur ; morceaux repris (date).
    "ALTER TABLE roots ADD COLUMN cloud TEXT;
    ALTER TABLE roots ADD COLUMN share_uid TEXT;
    ALTER TABLE tracks ADD COLUMN shared_at INTEGER;
    ALTER TABLE playlists ADD COLUMN uid TEXT;
    ALTER TABLE playlists ADD COLUMN updated_at INTEGER;
    UPDATE playlists SET uid = lower(hex(randomblob(12))), updated_at = created_at;
    CREATE UNIQUE INDEX playlists_uid ON playlists(uid);
    CREATE TRIGGER playlists_uid_new AFTER INSERT ON playlists WHEN NEW.uid IS NULL
        BEGIN UPDATE playlists SET uid = lower(hex(randomblob(12))), updated_at = unixepoch() WHERE id = NEW.id; END;
    CREATE TRIGGER playlists_changed AFTER UPDATE OF name, kind, rules ON playlists
        BEGIN UPDATE playlists SET updated_at = unixepoch() WHERE id = NEW.id; END;
    CREATE TRIGGER playlist_tracks_add AFTER INSERT ON playlist_tracks
        BEGIN UPDATE playlists SET updated_at = unixepoch() WHERE id = NEW.playlist_id; END;
    CREATE TRIGGER playlist_tracks_del AFTER DELETE ON playlist_tracks
        BEGIN UPDATE playlists SET updated_at = unixepoch() WHERE id = OLD.playlist_id; END;
    CREATE TRIGGER playlist_tracks_move AFTER UPDATE ON playlist_tracks
        BEGIN UPDATE playlists SET updated_at = unixepoch() WHERE id = NEW.playlist_id; END;
    CREATE TABLE shared_deleted (
        uid        TEXT PRIMARY KEY,
        deleted_at INTEGER NOT NULL
    );
    CREATE TRIGGER playlists_gone BEFORE DELETE ON playlists WHEN OLD.uid IS NOT NULL
        BEGIN INSERT OR REPLACE INTO shared_deleted (uid, deleted_at) VALUES (OLD.uid, unixepoch()); END;
    CREATE TABLE shared_imports (
        computer   TEXT PRIMARY KEY,
        name       TEXT,
        written_at INTEGER NOT NULL
    );",
    // 18 — Recherche tolérante et noms latins (lot A2) : nom latin, son origine (auto,
    // musicbrainz, manual), date de la dernière saisie, recalcul à faire ; repère des
    // modifications cherchables (l'index de recherche en mémoire se reconstruit quand il change).
    "ALTER TABLE tracks ADD COLUMN latin TEXT;
    ALTER TABLE tracks ADD COLUMN latin_source TEXT;
    ALTER TABLE tracks ADD COLUMN latin_at INTEGER;
    ALTER TABLE tracks ADD COLUMN latin_dirty INTEGER NOT NULL DEFAULT 1;
    CREATE INDEX tracks_latin_dirty ON tracks(latin_dirty) WHERE latin_dirty = 1;
    CREATE TRIGGER tracks_latin_dirty AFTER UPDATE OF title, artists, album ON tracks
        WHEN OLD.title IS NOT NEW.title OR OLD.artists IS NOT NEW.artists OR OLD.album IS NOT NEW.album
        BEGIN UPDATE tracks SET latin_dirty = 1 WHERE id = NEW.id; END;
    CREATE TABLE search_token (
        id    INTEGER PRIMARY KEY CHECK (id = 1),
        token TEXT NOT NULL
    );
    INSERT INTO search_token VALUES (1, lower(hex(randomblob(8))));
    CREATE TABLE search_log (
        seq      INTEGER PRIMARY KEY AUTOINCREMENT,
        track_id INTEGER NOT NULL
    );
    CREATE TRIGGER search_log_ins AFTER INSERT ON tracks BEGIN INSERT INTO search_log (track_id) VALUES (NEW.id); END;
    CREATE TRIGGER search_log_del AFTER DELETE ON tracks BEGIN INSERT INTO search_log (track_id) VALUES (OLD.id); END;
    CREATE TRIGGER search_log_upd AFTER UPDATE OF title, version, artists, album, genre, file_name, latin ON tracks
        WHEN OLD.title IS NOT NEW.title OR OLD.version IS NOT NEW.version OR OLD.artists IS NOT NEW.artists
          OR OLD.album IS NOT NEW.album OR OLD.genre IS NOT NEW.genre OR OLD.file_name IS NOT NEW.file_name
          OR OLD.latin IS NOT NEW.latin
        BEGIN INSERT INTO search_log (track_id) VALUES (NEW.id); END;",
    // 19 — Filtres rapides (lot A4) : langues du morceau (codes ISO séparés par des virgules,
    // jamais devinées) et leur date (partage) ; date d'ajout à la bibliothèque.
    "ALTER TABLE tracks ADD COLUMN languages TEXT;
    ALTER TABLE tracks ADD COLUMN languages_at INTEGER;
    ALTER TABLE tracks ADD COLUMN added_at INTEGER;
    UPDATE tracks SET added_at = coalesce(indexed_at, unixepoch());
    CREATE TRIGGER tracks_added AFTER INSERT ON tracks WHEN NEW.added_at IS NULL
        BEGIN UPDATE tracks SET added_at = unixepoch() WHERE id = NEW.id; END;",
    // 20 — Recherche universelle (lot B1) : ISRC lu dans les fichiers (appariement sûr).
    "ALTER TABLE tracks ADD COLUMN isrc TEXT;
    CREATE INDEX tracks_isrc ON tracks(isrc) WHERE isrc IS NOT NULL;",
    // 21 — Lecture continue et Studio (lots C2 et E) : grilles (TEMPO) et repères
    // (POSITION_MARK) importés du XML Rekordbox, en JSON.
    "CREATE TABLE rekordbox_cues (
        track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        tempo    TEXT NOT NULL DEFAULT '[]',
        marks    TEXT NOT NULL DEFAULT '[]'
    );",
    // 22 — Import de playlists externes (lot D1) : dernier import de chaque lien, pour
    // montrer les morceaux ajoutés et retirés depuis.
    "CREATE TABLE playlist_imports (
        source     TEXT PRIMARY KEY,
        name       TEXT NOT NULL DEFAULT '',
        items      TEXT NOT NULL DEFAULT '[]',
        fetched_at INTEGER NOT NULL
    );",
    // 23 — Studio (lot E) : grilles réglées à la main (jamais envoyées à Rekordbox) et
    // transitions enregistrées (morceaux, points, tempo, gestes, note, commentaire).
    "CREATE TABLE studio_grids (
        track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
        start    REAL NOT NULL,
        bpm      REAL NOT NULL
    );
    CREATE TABLE studio_transitions (
        id         INTEGER PRIMARY KEY,
        uid        TEXT NOT NULL UNIQUE,
        a_id       INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
        b_id       INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
        data       TEXT NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE INDEX studio_transitions_a ON studio_transitions(a_id);
    CREATE INDEX studio_transitions_b ON studio_transitions(b_id);",
    // 24 — Sécurité (0.9.46) : annulation reprise opération par opération ; playlists et étiquettes
    // retenues quand un dossier est retiré ; fichiers déplacés en dehors de Noise retrouvés.
    "ALTER TABLE history_ops ADD COLUMN undone INTEGER NOT NULL DEFAULT 0;
    UPDATE history_ops SET undone = 1 WHERE batch_id IN (SELECT id FROM history_batches WHERE undone != 0);
    CREATE TABLE root_memory (
        volume_id   INTEGER NOT NULL,
        rel_path    TEXT NOT NULL,
        playlist_id INTEGER REFERENCES playlists(id) ON DELETE CASCADE,
        tag_id      INTEGER REFERENCES user_tags(id) ON DELETE CASCADE,
        position    INTEGER
    );
    CREATE INDEX root_memory_path ON root_memory(volume_id, rel_path);
    CREATE INDEX tracks_size_mtime ON tracks(size, mtime);",
    // 25 — Titres complétés par la recherche en ligne et validés (badge, plus relus en lot).
    // Colonne à part de l'état : une nouvelle recherche demandée à la main ne l'efface pas.
    "ALTER TABLE online_results ADD COLUMN done_at INTEGER;
    UPDATE online_results SET done_at = updated_at WHERE status IN ('auto', 'accepted');",
];

/// Ouvre une connexion supplémentaire (tâches de fond). La base doit déjà exister et être migrée.
pub fn open_worker(path: &Path) -> Result<Connection, AppError> {
    let conn = Connection::open(path)?;
    configure(&conn)?;
    Ok(conn)
}

/// Numéro de la dernière migration connue de cette version de l'application.
pub fn latest_version() -> i64 {
    MIGRATIONS.len() as i64
}

/// Version actuelle d'une base ouverte.
pub fn current_version(conn: &Connection) -> Result<i64, AppError> {
    Ok(conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
}

/// Réglages de connexion communs.
fn configure(conn: &Connection) -> Result<(), AppError> {
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.pragma_update(None, "busy_timeout", 5000)?;
    Ok(())
}

/// Applique les migrations manquantes, chacune dans sa propre transaction.
/// Refuse d'ouvrir une base créée par une version plus récente de l'application,
/// pour ne pas l'abîmer.
pub fn migrate(conn: &mut Connection) -> Result<(), AppError> {
    let current = current_version(conn)?;
    let latest = latest_version();
    if current > latest {
        return Err(AppError::DatabaseTooNew { found: current, supported: latest });
    }
    for (index, sql) in MIGRATIONS.iter().enumerate().skip(current as usize) {
        let version = index as i64 + 1;
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
        log::info!("Base de données : migration {version} appliquée");
    }
    Ok(())
}

// ---------- Sauvegardes, export, import ----------

const KEEP_BACKUPS: usize = 7;
const IMPORT_FILE: &str = "library.import.sqlite";

/// Date du jour (AAAA-MM-JJ, temps universel) sans dépendance supplémentaire.
pub fn today() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() / 86_400)
        .unwrap_or(0) as i64;
    // Algorithme de conversion jours → date civile (H. Hinnant).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

/// Sauvegarde quotidienne de la base (7 dernières copies conservées).
pub fn daily_backup(conn: &Connection, data_dir: &Path) -> Result<Option<PathBuf>, AppError> {
    let dir = data_dir.join("backups");
    std::fs::create_dir_all(&dir)?;
    let target = dir.join(format!("library-{}.sqlite", today()));
    if target.exists() {
        return Ok(None);
    }
    conn.execute("VACUUM INTO ?1", [target.to_string_lossy().as_ref()])?;
    let mut copies: Vec<PathBuf> = std::fs::read_dir(&dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with("library-2") && n.ends_with(".sqlite")).unwrap_or(false))
        .collect();
    copies.sort();
    while copies.len() > KEEP_BACKUPS {
        let old = copies.remove(0);
        let _ = std::fs::remove_file(old);
    }
    log::info!("Sauvegarde de la base : {}", target.display());
    Ok(Some(target))
}

/// Exporte la base dans un fichier choisi par l'utilisateur.
pub fn export(conn: &Connection, dest: &Path) -> Result<(), AppError> {
    if dest.exists() {
        // L'utilisateur a confirmé le remplacement dans la fenêtre d'enregistrement.
        std::fs::remove_file(dest)?;
    }
    conn.execute("VACUUM INTO ?1", [dest.to_string_lossy().as_ref()])?;
    Ok(())
}

/// Prépare l'import d'une base : vérifiée maintenant, mise en place au prochain démarrage.
pub fn stage_import(data_dir: &Path, src: &Path) -> Result<(), AppError> {
    let conn = Connection::open_with_flags(src, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let v = current_version(&conn)?;
    if v > latest_version() {
        return Err(AppError::DatabaseTooNew { found: v, supported: latest_version() });
    }
    let ok: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name IN ('settings', 'tracks')",
        [],
        |r| r.get(0),
    )?;
    if v < 1 || ok < 1 {
        return Err(AppError::InvalidSetting("ce fichier n'est pas une base de l'application".into()));
    }
    drop(conn);
    std::fs::copy(src, data_dir.join(IMPORT_FILE))?;
    Ok(())
}

/// Au démarrage : une base importée remplace l'actuelle, qui est d'abord sauvegardée.
fn apply_pending_import(data_dir: &Path, path: &Path) -> Result<(), AppError> {
    let pending = data_dir.join(IMPORT_FILE);
    if !pending.exists() {
        return Ok(());
    }
    if path.exists() {
        let dir = data_dir.join("backups");
        std::fs::create_dir_all(&dir)?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let conn = Connection::open(path)?;
        conn.execute("VACUUM INTO ?1", [dir.join(format!("avant-import-{stamp}.sqlite")).to_string_lossy().as_ref()])?;
        drop(conn);
        for suffix in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(PathBuf::from(format!("{}{suffix}", path.display())));
        }
    }
    std::fs::rename(&pending, path)?;
    log::info!("Base importée mise en place");
    Ok(())
}

/// Ouvre (ou crée) la base dans le dossier de données de l'application.
/// Avant de migrer une base existante, une copie de sécurité est faite à côté.
pub fn open(data_dir: &Path) -> Result<(Connection, PathBuf), AppError> {
    std::fs::create_dir_all(data_dir)?;
    let path = data_dir.join("library.sqlite");
    apply_pending_import(data_dir, &path)?;
    let mut conn = Connection::open(&path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    configure(&conn)?;

    let current = current_version(&conn)?;
    if current > 0 && current < latest_version() {
        let backup = data_dir.join(format!("library.before-v{}.sqlite", latest_version()));
        if !backup.exists() {
            conn.execute("VACUUM INTO ?1", [backup.to_string_lossy().as_ref()])?;
            log::info!("Copie de sécurité avant migration : {}", backup.display());
        }
    }
    migrate(&mut conn)?;
    Ok((conn, path))
}

/// Base en mémoire, pour les tests.
#[cfg(test)]
pub fn open_in_memory() -> Result<Connection, AppError> {
    let mut conn = Connection::open_in_memory()?;
    configure(&conn)?;
    migrate(&mut conn)?;
    Ok(conn)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nouvelle_base_est_a_la_derniere_version() {
        let conn = open_in_memory().unwrap();
        assert_eq!(current_version(&conn).unwrap(), latest_version());
    }

    #[test]
    fn migrer_deux_fois_ne_change_rien() {
        let mut conn = open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        assert_eq!(current_version(&conn).unwrap(), latest_version());
    }

    #[test]
    fn base_plus_recente_refusee() {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "user_version", latest_version() + 1).unwrap();
        assert!(matches!(migrate(&mut conn), Err(AppError::DatabaseTooNew { .. })));
    }

    #[test]
    fn date_du_jour_valide() {
        let d = today();
        assert_eq!(d.len(), 10);
        assert!(d.starts_with("20"));
    }

    #[test]
    fn sauvegardes_export_import() {
        let dir = tempfile::tempdir().unwrap();
        let (conn, path) = open(dir.path()).unwrap();
        conn.execute("INSERT INTO settings (key, value) VALUES ('theme', 'dark')", []).unwrap();
        assert!(daily_backup(&conn, dir.path()).unwrap().is_some());
        assert!(daily_backup(&conn, dir.path()).unwrap().is_none(), "une seule sauvegarde par jour");
        // Garder 7 copies au plus
        for i in 0..10 {
            std::fs::write(dir.path().join("backups").join(format!("library-2000-01-{i:02}.sqlite")), b"x").unwrap();
        }
        std::fs::remove_file(dir.path().join("backups").join(format!("library-{}.sqlite", today()))).unwrap();
        daily_backup(&conn, dir.path()).unwrap();
        let n = std::fs::read_dir(dir.path().join("backups")).unwrap().count();
        assert_eq!(n, 7);

        let exported = dir.path().join("export.sqlite");
        export(&conn, &exported).unwrap();
        conn.execute("UPDATE settings SET value = 'light' WHERE key = 'theme'", []).unwrap();
        drop(conn);
        stage_import(dir.path(), &exported).unwrap();
        assert!(stage_import(dir.path(), &dir.path().join("backups").join("library-2000-01-09.sqlite")).is_err(), "faux fichier accepté");
        let (conn, _) = open(dir.path()).unwrap();
        let v: String = conn.query_row("SELECT value FROM settings WHERE key = 'theme'", [], |r| r.get(0)).unwrap();
        assert_eq!(v, "dark", "la base importée n'a pas été mise en place");
        assert!(std::fs::read_dir(dir.path().join("backups")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("avant-import")));
        let _ = path;
    }

    #[test]
    fn base_sur_disque_rouverte_sans_perte() {
        let dir = tempfile::tempdir().unwrap();
        {
            let (conn, _) = open(dir.path()).unwrap();
            conn.execute("INSERT INTO settings (key, value) VALUES ('theme', 'dark')", [])
                .unwrap();
        }
        let (conn, path) = open(dir.path()).unwrap();
        assert!(path.exists());
        let value: String = conn
            .query_row("SELECT value FROM settings WHERE key = 'theme'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(value, "dark");
    }
}
