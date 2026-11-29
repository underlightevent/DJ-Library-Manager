//! Exports vers les logiciels DJ (en plus de Rekordbox, voir `rekordbox.rs`) :
//! - **Serato** : une « crate » (fichier `.crate`) par disque, dans le dossier `_Serato_` que
//!   Serato a créé sur ce disque (ou dans Musique pour le disque système) ;
//! - **Traktor** : une playlist NML (Traktor › Playlists › Importer une playlist) ;
//! - **VirtualDJ** : une playlist M3U dans son dossier « Playlists » ;
//! - **Engine DJ** : une playlist M3U8 (glisser dans Engine DJ).
//! Rien n'est modifié dans les bases de ces logiciels ; aucun fichier audio n'est touché. Un
//! fichier d'export existant n'est remplacé que s'il a été écrit par l'application et n'a pas
//! changé depuis (sinon un nouveau nom est choisi).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};

use crate::error::AppError;
use crate::rekordbox::ExportRow;

fn sha(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

/// Écrit `bytes` dans `path` sans jamais écraser un fichier qui ne vient pas de nous : s'il
/// existe et n'est pas notre dernier export intact, un autre nom est pris (« nom (2) »).
pub fn safe_write(conn: &Connection, path: &Path, bytes: &[u8]) -> Result<PathBuf, AppError> {
    let mut target = path.to_path_buf();
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = path.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_default();
    for n in 2..100 {
        if !target.exists() {
            break;
        }
        let known: Option<String> = conn.query_row("SELECT sha FROM export_files WHERE path = ?1", [target.to_string_lossy()], |r| r.get(0)).optional()?;
        let now = std::fs::read(&target).map(|b| sha(&b)).ok();
        if known.is_some() && known == now {
            break; // notre export précédent, intact : remplacé
        }
        target = path.with_file_name(format!("{stem} ({n}).{ext}"));
    }
    if let Some(d) = target.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = target.with_extension("djlm-tmp");
    std::fs::write(&tmp, bytes)?;
    if let Err(e) = std::fs::rename(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.into());
    }
    conn.execute(
        "INSERT INTO export_files (path, sha) VALUES (?1, ?2) ON CONFLICT(path) DO UPDATE SET sha = excluded.sha",
        params![target.to_string_lossy(), sha(bytes)],
    )?;
    log::info!("Export écrit : {}", target.display());
    Ok(target)
}

/// Nom de fichier sans caractères interdits.
pub fn file_name(name: &str) -> String {
    let n: String = name.chars().map(|c| if "<>:\"/\\|?*".contains(c) || (c as u32) < 32 { '_' } else { c }).collect();
    let n = n.trim().trim_end_matches('.').to_string();
    if n.is_empty() {
        "DJ Library Manager".into()
    } else {
        n
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

// ---------- Serato ----------

fn utf16be(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()
}

fn tag(name: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut v = name.to_vec();
    v.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    v.extend_from_slice(payload);
    v
}

/// Contenu d'une crate Serato : version, colonnes affichées, puis un chemin par morceau
/// (relatif à la racine du disque, séparateurs « / »).
pub fn crate_bytes(paths: &[String]) -> Vec<u8> {
    let mut out = tag(b"vrsn", &utf16be("1.0/Serato ScratchLive Crate"));
    let mut sort = tag(b"tvcn", &utf16be("song"));
    sort.extend(tag(b"brev", &[0]));
    out.extend(tag(b"osrt", &sort));
    for col in ["song", "artist", "bpm", "key", "genre", "length"] {
        let mut c = tag(b"tvcn", &utf16be(col));
        c.extend(tag(b"tvcw", &utf16be("0")));
        out.extend(tag(b"ovct", &c));
    }
    for p in paths {
        out.extend(tag(b"otrk", &tag(b"ptrk", &utf16be(p))));
    }
    out
}

/// Racine du disque d'un fichier, chemin relatif à cette racine (« / ») et dossier `_Serato_`
/// qui lui correspond.
fn serato_place(p: &Path) -> Option<(PathBuf, String, PathBuf)> {
    let s = p.to_string_lossy().replace('\\', "/");
    if cfg!(windows) {
        let (drive, rest) = s.split_once(":/")?;
        let root = PathBuf::from(format!("{drive}:\\"));
        let sys = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let dir = if format!("{drive}:").eq_ignore_ascii_case(&sys) { home()?.join("Music").join("_Serato_") } else { root.join("_Serato_") };
        Some((root, rest.to_string(), dir))
    } else if let Some(rest) = s.strip_prefix("/Volumes/") {
        let (vol, inner) = rest.split_once('/')?;
        let root = PathBuf::from(format!("/Volumes/{vol}"));
        Some((root.clone(), inner.to_string(), root.join("_Serato_")))
    } else {
        Some((PathBuf::from("/"), s.trim_start_matches('/').to_string(), home()?.join("Music").join("_Serato_")))
    }
}

/// Résultat d'un export Serato : fichiers écrits, disques sans dossier Serato.
#[derive(Debug, Clone, serde::Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SeratoResult {
    pub written: Vec<String>,
    pub tracks: usize,
    /// Disques où Serato n'a pas encore de dossier `_Serato_` (morceaux non exportés).
    pub missing: Vec<String>,
}

pub fn serato(conn: &Connection, rows: &[ExportRow], name: &str) -> Result<SeratoResult, AppError> {
    let mut by_dir: HashMap<PathBuf, Vec<String>> = HashMap::new();
    let mut order: Vec<PathBuf> = Vec::new();
    let mut res = SeratoResult::default();
    for r in rows {
        let Some((root, rel, dir)) = r.path.as_deref().and_then(serato_place) else { continue };
        if !dir.is_dir() {
            let d = root.to_string_lossy().to_string();
            if !res.missing.contains(&d) {
                res.missing.push(d);
            }
            continue;
        }
        if !by_dir.contains_key(&dir) {
            order.push(dir.clone());
        }
        by_dir.entry(dir).or_default().push(rel);
    }
    for dir in order {
        let paths = &by_dir[&dir];
        let target = dir.join("Subcrates").join(format!("{}.crate", file_name(name)));
        let w = safe_write(conn, &target, &crate_bytes(paths))?;
        res.written.push(w.to_string_lossy().to_string());
        res.tracks += paths.len();
    }
    Ok(res)
}

// ---------- Traktor ----------

fn xml(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 0x20 && c != '\t' => {}
            c => o.push(c),
        }
    }
    o
}

/// Emplacement façon Traktor : volume (« C: »), dossier (« /:Users/:moi/:Musique/: »), fichier.
fn traktor_loc(p: &Path) -> (String, String, String) {
    let s = p.to_string_lossy().replace('\\', "/");
    let (vol, rest) = if cfg!(windows) {
        match s.split_once(":/") {
            Some((d, r)) => (format!("{d}:"), r.to_string()),
            None => (String::new(), s.clone()),
        }
    } else if let Some(r) = s.strip_prefix("/Volumes/") {
        let (v, inner) = r.split_once('/').unwrap_or((r, ""));
        (v.to_string(), inner.to_string())
    } else {
        ("Macintosh HD".to_string(), s.trim_start_matches('/').to_string())
    };
    let (dirs, file) = rest.rsplit_once('/').map(|(d, f)| (d.to_string(), f.to_string())).unwrap_or((String::new(), rest));
    let mut dir = String::from("/:");
    for part in dirs.split('/').filter(|x| !x.is_empty()) {
        dir.push_str(part);
        dir.push_str("/:");
    }
    (vol, dir, file)
}

/// Playlist Traktor (NML) : la collection des morceaux exportés et une playlist ordonnée.
pub fn traktor_nml(rows: &[ExportRow], name: &str) -> String {
    let rows: Vec<&ExportRow> = rows.iter().filter(|r| r.path.is_some()).collect();
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"no\" ?>\n<NML VERSION=\"19\"><HEAD COMPANY=\"www.native-instruments.com\" PROGRAM=\"Traktor\"></HEAD>\n<MUSICFOLDERS></MUSICFOLDERS>\n");
    s.push_str(&format!("<COLLECTION ENTRIES=\"{}\">\n", rows.len()));
    let mut keys = Vec::new();
    for r in &rows {
        let p = r.path.as_deref().unwrap_or(Path::new(""));
        let (vol, dir, file) = traktor_loc(p);
        let title = crate::tags::text::compose_title(r.title.as_deref().unwrap_or(""), r.version.as_deref(), true);
        s.push_str(&format!("<ENTRY TITLE=\"{}\" ARTIST=\"{}\">", xml(&title), xml(&r.artists.join(", "))));
        s.push_str(&format!("<LOCATION DIR=\"{}\" FILE=\"{}\" VOLUME=\"{}\" VOLUMEID=\"\"></LOCATION>", xml(&dir), xml(&file), xml(&vol)));
        if let Some(a) = &r.album {
            s.push_str(&format!("<ALBUM TITLE=\"{}\"></ALBUM>", xml(a)));
        }
        s.push_str(&format!(
            "<INFO GENRE=\"{}\" PLAYTIME=\"{}\" RANKING=\"{}\"></INFO>",
            xml(r.genre.as_deref().unwrap_or("")),
            r.duration_ms.map(|d| d / 1000).unwrap_or(0),
            r.rating.clamp(0, 5) * 51
        ));
        if let Some(b) = r.bpm {
            s.push_str(&format!("<TEMPO BPM=\"{b:.6}\" BPM_QUALITY=\"100.000000\"></TEMPO>"));
        }
        s.push_str("</ENTRY>\n");
        keys.push(format!("{vol}{dir}{file}"));
    }
    s.push_str("</COLLECTION>\n<SETS ENTRIES=\"0\"></SETS>\n<PLAYLISTS><NODE TYPE=\"FOLDER\" NAME=\"$ROOT\"><SUBNODES COUNT=\"1\">");
    s.push_str(&format!("<NODE TYPE=\"PLAYLIST\" NAME=\"{}\"><PLAYLIST ENTRIES=\"{}\" TYPE=\"LIST\" UUID=\"\">", xml(name), keys.len()));
    for k in keys {
        s.push_str(&format!("<ENTRY><PRIMARYKEY TYPE=\"TRACK\" KEY=\"{}\"></PRIMARYKEY></ENTRY>", xml(&k)));
    }
    s.push_str("</PLAYLIST></NODE></SUBNODES></NODE></PLAYLISTS>\n</NML>\n");
    s
}

// ---------- VirtualDJ ----------

/// Dossier « Playlists » de VirtualDJ (Documents\VirtualDJ\Playlists), s'il existe.
pub fn virtualdj_dir() -> Option<PathBuf> {
    let h = home()?;
    [h.join("Documents").join("VirtualDJ"), h.join("OneDrive").join("Documents").join("VirtualDJ"), h.join("Library").join("Application Support").join("VirtualDJ")]
        .into_iter()
        .find(|d| d.is_dir())
        .map(|d| d.join("Playlists"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_serato() {
        let b = crate_bytes(&["Musique/A.mp3".into()]);
        // Version en tête, en UTF-16 gros-boutiste, longueur sur 4 octets.
        assert_eq!(&b[..4], b"vrsn");
        assert_eq!(u32::from_be_bytes([b[4], b[5], b[6], b[7]]) as usize, "1.0/Serato ScratchLive Crate".len() * 2);
        assert_eq!(&b[8..10], &[0, b'1']);
        // Un morceau : otrk { ptrk { chemin } }.
        let i = b.windows(4).position(|w| w == b"otrk").unwrap();
        assert_eq!(&b[i + 8..i + 12], b"ptrk");
        let len = u32::from_be_bytes([b[i + 12], b[i + 13], b[i + 14], b[i + 15]]) as usize;
        let path: Vec<u16> = b[i + 16..i + 16 + len].chunks(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
        assert_eq!(String::from_utf16(&path).unwrap(), "Musique/A.mp3");
    }

    #[test]
    fn emplacement_traktor() {
        if cfg!(windows) {
            let (v, d, f) = traktor_loc(Path::new("E:\\MUSICS\\ALL\\A & B.mp3"));
            assert_eq!((v.as_str(), d.as_str(), f.as_str()), ("E:", "/:MUSICS/:ALL/:", "A & B.mp3"));
        }
    }

    #[test]
    fn jamais_d_ecrasement_d_un_fichier_etranger() {
        let dir = tempfile::tempdir().unwrap();
        let mut conn = Connection::open(dir.path().join("t.db")).unwrap();
        crate::db::migrate(&mut conn).unwrap();
        let p = dir.path().join("Set.crate");
        std::fs::write(&p, b"fichier de l'utilisateur").unwrap();
        let w = safe_write(&conn, &p, b"export 1").unwrap();
        assert_eq!(w, dir.path().join("Set (2).crate"));
        assert_eq!(std::fs::read(&p).unwrap(), b"fichier de l'utilisateur");
        // Notre propre export, intact : remplacé au même nom.
        let w2 = safe_write(&conn, &w, b"export 2").unwrap();
        assert_eq!(w2, w);
        assert_eq!(std::fs::read(&w).unwrap(), b"export 2");
        assert_eq!(file_name("A/B: c?"), "A_B_ c_");
    }
}
