//! Archives ZIP (albums Bandcamp et autres boutiques) arrivées dans un dossier d'arrivée (Inbox).
//!
//! L'archive est ouverte dans un dossier à son nom, à côté d'elle : seuls les fichiers audio et
//! les images (pochette) en sont tirés, chacun vérifié par son code de contrôle (CRC-32) avant
//! d'être gardé. Ensuite l'archive est rangée dans « Archives ouvertes » (jamais effacée) pour
//! ne pas être ouverte deux fois. Une archive incomplète (téléchargement en cours) ou abîmée
//! n'est pas touchée : elle sera réessayée au prochain changement.
//!
//! Lecteur ZIP minimal (méthodes « stocké » et « deflate », sans chiffrement ni ZIP64), fondé
//! sur flate2 déjà utilisé par l'application : pas de dépendance en plus.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use flate2::read::DeflateDecoder;

use crate::tags::is_audio_path;

/// Dossier (dans le dossier d'arrivée) où les archives déjà ouvertes sont rangées.
pub const OPENED_DIR: &str = "Archives ouvertes";
const IMAGE_EXT: [&str; 4] = ["jpg", "jpeg", "png", "webp"];

#[derive(Debug, Clone)]
struct Entry {
    name: String,
    method: u16,
    flags: u16,
    crc: u32,
    comp_size: u64,
    size: u64,
    local_offset: u64,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Lit la table des fichiers (répertoire central) de l'archive.
fn entries(f: &mut std::fs::File) -> Result<Vec<Entry>, String> {
    let len = f.metadata().map_err(|e| e.to_string())?.len();
    if len < 22 {
        return Err("archive trop courte".into());
    }
    // Fin du répertoire central : dans les derniers 64 Kio + 22 octets.
    let tail_len = len.min(65_557);
    f.seek(SeekFrom::Start(len - tail_len)).map_err(|e| e.to_string())?;
    let mut tail = vec![0u8; tail_len as usize];
    f.read_exact(&mut tail).map_err(|e| e.to_string())?;
    let eocd = (0..=tail.len() - 22).rev().find(|&i| u32_at(&tail, i) == 0x0605_4b50).ok_or("archive incomplète ou abîmée")?;
    let count = u16_at(&tail, eocd + 10) as usize;
    let cd_size = u32_at(&tail, eocd + 12) as u64;
    let cd_offset = u32_at(&tail, eocd + 16) as u64;
    if count == 0xFFFF || cd_offset == 0xFFFF_FFFF {
        return Err("archive ZIP64 (très grande) non prise en charge".into());
    }
    if cd_offset + cd_size > len {
        return Err("archive incomplète ou abîmée".into());
    }
    f.seek(SeekFrom::Start(cd_offset)).map_err(|e| e.to_string())?;
    let mut cd = vec![0u8; cd_size as usize];
    f.read_exact(&mut cd).map_err(|e| e.to_string())?;
    let mut out = Vec::with_capacity(count);
    let mut i = 0usize;
    for _ in 0..count {
        if i + 46 > cd.len() || u32_at(&cd, i) != 0x0201_4b50 {
            return Err("table des fichiers abîmée".into());
        }
        let flags = u16_at(&cd, i + 8);
        let method = u16_at(&cd, i + 10);
        let crc = u32_at(&cd, i + 16);
        let comp_size = u32_at(&cd, i + 20) as u64;
        let size = u32_at(&cd, i + 24) as u64;
        let name_len = u16_at(&cd, i + 28) as usize;
        let extra_len = u16_at(&cd, i + 30) as usize;
        let comment_len = u16_at(&cd, i + 32) as usize;
        let local_offset = u32_at(&cd, i + 42) as u64;
        let raw = cd.get(i + 46..i + 46 + name_len).ok_or("table des fichiers abîmée")?;
        // Bit 11 : nom en UTF-8 ; sinon, ancien codage (CP437) lu au mieux.
        let name = if flags & 0x0800 != 0 { String::from_utf8_lossy(raw).into_owned() } else { raw.iter().map(|&c| if c < 0x80 { c as char } else { cp437(c) }).collect() };
        out.push(Entry { name, method, flags, crc, comp_size, size, local_offset });
        i += 46 + name_len + extra_len + comment_len;
    }
    Ok(out)
}

/// Caractères accentués courants de l'ancien codage des archives (CP437).
fn cp437(c: u8) -> char {
    const HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";
    HIGH.chars().nth((c - 0x80) as usize).unwrap_or('_')
}

/// Nom de fichier sûr (sans dossier ni caractère interdit) tiré d'un chemin de l'archive.
fn safe_name(name: &str) -> Option<String> {
    let last = name.rsplit(['/', '\\']).next()?.trim();
    if last.is_empty() || last == "." || last == ".." || last.starts_with('.') {
        return None;
    }
    let clean: String = last.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    Some(clean.trim_end_matches(['.', ' ']).to_string()).filter(|s| !s.is_empty())
}

fn wanted(name: &str) -> bool {
    let p = Path::new(name);
    let ext = p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).unwrap_or_default();
    is_audio_path(p) || IMAGE_EXT.contains(&ext.as_str())
}

/// Chemin libre : `dir/name`, ou `dir/stem (2).ext`…
fn free_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (2..10_000).map(|n| dir.join(format!("{stem} ({n}){ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// Extrait une entrée vers `dst` en vérifiant son CRC-32. Rien n'est laissé en cas d'échec.
fn extract(f: &mut std::fs::File, e: &Entry, dst: &Path) -> Result<(), String> {
    if e.flags & 0x0001 != 0 {
        return Err(format!("« {} » est protégé par un mot de passe", e.name));
    }
    f.seek(SeekFrom::Start(e.local_offset)).map_err(|x| x.to_string())?;
    let mut head = [0u8; 30];
    f.read_exact(&mut head).map_err(|x| x.to_string())?;
    if u32_at(&head, 0) != 0x0403_4b50 {
        return Err("en-tête de fichier abîmé".into());
    }
    let skip = u16_at(&head, 26) as i64 + u16_at(&head, 28) as i64;
    f.seek(SeekFrom::Current(skip)).map_err(|x| x.to_string())?;
    let limited = (&mut *f).take(e.comp_size);
    let mut reader: Box<dyn Read> = match e.method {
        0 => Box::new(limited),
        8 => Box::new(DeflateDecoder::new(limited)),
        m => return Err(format!("méthode de compression {m} non prise en charge")),
    };
    let part = dst.with_file_name(format!(".{}.part", dst.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()));
    let res = (|| -> Result<(), String> {
        let mut out = std::io::BufWriter::new(std::fs::File::create(&part).map_err(|x| x.to_string())?);
        let mut crc = flate2::Crc::new();
        let mut buf = vec![0u8; 1 << 16];
        let mut total = 0u64;
        loop {
            let n = reader.read(&mut buf).map_err(|x| x.to_string())?;
            if n == 0 {
                break;
            }
            crc.update(&buf[..n]);
            total += n as u64;
            std::io::Write::write_all(&mut out, &buf[..n]).map_err(|x| x.to_string())?;
        }
        let file = out.into_inner().map_err(|x| x.to_string())?;
        file.sync_all().map_err(|x| x.to_string())?;
        if total != e.size || crc.sum() != e.crc {
            return Err(format!("« {} » ne correspond pas à son code de contrôle", e.name));
        }
        std::fs::rename(&part, dst).map_err(|x| x.to_string())
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    res
}

/// Ce qu'a donné l'ouverture d'une archive.
#[derive(Debug, Clone, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    pub folder: PathBuf,
    pub audio: usize,
    pub images: usize,
}

/// Ouvre l'archive `zip` dans un dossier à son nom, puis la range dans `opened_dir`.
/// Une archive sans fichier audio n'est pas touchée.
pub fn open_zip(zip: &Path, opened_dir: &Path) -> Result<Opened, String> {
    let mut f = std::fs::File::open(zip).map_err(|e| e.to_string())?;
    let list: Vec<Entry> = entries(&mut f)?.into_iter().filter(|e| !e.name.ends_with('/') && wanted(&e.name)).collect();
    let audio_count = list.iter().filter(|e| is_audio_path(Path::new(&e.name))).count();
    if audio_count == 0 {
        return Err("aucun fichier audio dans l'archive".into());
    }
    let parent = zip.parent().ok_or("dossier introuvable")?;
    let stem = zip.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Archive".into());
    let folder = free_path(parent, &safe_name(&stem).unwrap_or_else(|| "Archive".into()));
    // Dossier provisoire (caché, ignoré par la surveillance) renommé une fois tout vérifié.
    let tmp = parent.join(format!(".djlm-zip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let mut done = Opened { folder: folder.clone(), ..Default::default() };
    let res = (|| -> Result<(), String> {
        for e in &list {
            let Some(name) = safe_name(&e.name) else { continue };
            let dst = free_path(&tmp, &name);
            extract(&mut f, e, &dst)?;
            if is_audio_path(&dst) {
                done.audio += 1;
            } else {
                done.images += 1;
            }
        }
        std::fs::rename(&tmp, &folder).map_err(|e| e.to_string())
    })();
    if let Err(e) = res {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    drop(f);
    // L'archive est gardée, rangée à part (jamais effacée).
    if let Err(e) = std::fs::create_dir_all(opened_dir).and_then(|_| {
        let name = zip.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        std::fs::rename(zip, free_path(opened_dir, &name))
    }) {
        log::warn!("Archive ouverte mais laissée en place ({}) : {e}", zip.display());
    }
    log::info!("Archive ouverte : {} → {} ({} audio, {} image(s))", zip.display(), folder.display(), done.audio, done.images);
    Ok(done)
}

/// Archives d'un dossier d'arrivée pas encore ouvertes (hors « Archives ouvertes » et quarantaine).
pub fn pending_zips(root_dir: &Path) -> Vec<PathBuf> {
    walkdir::WalkDir::new(root_dir)
        .into_iter()
        .filter_entry(|e| {
            let n = e.file_name().to_string_lossy();
            !(e.file_type().is_dir() && (n == OPENED_DIR || n == super::index::QUARANTINE_DIR || (n.starts_with('.') && e.depth() > 0)))
        })
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file() && is_zip(e.path()))
        .map(|e| e.into_path())
        .collect()
}

pub fn is_zip(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Petite archive ZIP écrite à la main (méthodes « stocké » et « deflate »).
    pub fn make_zip(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        use std::io::Write;
        let mut out = Vec::new();
        let mut cd = Vec::new();
        for (name, data, deflate) in files {
            let mut crc = flate2::Crc::new();
            crc.update(data);
            let body = if *deflate {
                let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                enc.write_all(data).unwrap();
                enc.finish().unwrap()
            } else {
                data.to_vec()
            };
            let offset = out.len() as u32;
            let method: u16 = if *deflate { 8 } else { 0 };
            out.extend(0x0403_4b50u32.to_le_bytes());
            out.extend(20u16.to_le_bytes());
            out.extend(0x0800u16.to_le_bytes());
            out.extend(method.to_le_bytes());
            out.extend([0u8; 4]);
            out.extend(crc.sum().to_le_bytes());
            out.extend((body.len() as u32).to_le_bytes());
            out.extend((data.len() as u32).to_le_bytes());
            out.extend((name.len() as u16).to_le_bytes());
            out.extend(0u16.to_le_bytes());
            out.extend(name.as_bytes());
            out.extend(&body);
            cd.extend(0x0201_4b50u32.to_le_bytes());
            cd.extend(20u16.to_le_bytes());
            cd.extend(20u16.to_le_bytes());
            cd.extend(0x0800u16.to_le_bytes());
            cd.extend(method.to_le_bytes());
            cd.extend([0u8; 4]);
            cd.extend(crc.sum().to_le_bytes());
            cd.extend((body.len() as u32).to_le_bytes());
            cd.extend((data.len() as u32).to_le_bytes());
            cd.extend((name.len() as u16).to_le_bytes());
            cd.extend([0u8; 12]);
            cd.extend(offset.to_le_bytes());
            cd.extend(name.as_bytes());
        }
        let cd_offset = out.len() as u32;
        out.extend(&cd);
        out.extend(0x0605_4b50u32.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((cd.len() as u32).to_le_bytes());
        out.extend(cd_offset.to_le_bytes());
        out.extend(0u16.to_le_bytes());
        out
    }

    #[test]
    fn archive_bandcamp_ouverte_et_rangee() {
        let dir = tempfile::tempdir().unwrap();
        let wav = crate::testdata::wav_from_samples(&crate::testdata::samples(4410, 1));
        let zip = dir.path().join("Artiste - Album.zip");
        std::fs::write(
            &zip,
            make_zip(&[
                ("Artiste - Album - 01 Titre.wav", &wav, true),
                ("cover.jpg", b"\xFF\xD8\xFF image", false),
                ("../../evasion.wav", &wav, false),
                ("notes.txt", b"ignore", true),
            ]),
        )
        .unwrap();
        let opened = dir.path().join(OPENED_DIR);
        assert_eq!(pending_zips(dir.path()), vec![zip.clone()]);
        let r = open_zip(&zip, &opened).unwrap();
        assert_eq!((r.audio, r.images), (2, 1));
        let folder = dir.path().join("Artiste - Album");
        assert_eq!(std::fs::read(folder.join("Artiste - Album - 01 Titre.wav")).unwrap(), wav, "contenu identique");
        assert!(folder.join("evasion.wav").exists(), "jamais en dehors du dossier de l'archive");
        assert!(!folder.join("notes.txt").exists());
        assert!(!zip.exists() && opened.join("Artiste - Album.zip").exists(), "archive gardée, rangée à part");
        assert!(pending_zips(dir.path()).is_empty(), "jamais ouverte deux fois");
    }

    #[test]
    fn archive_incomplete_pas_touchee() {
        let dir = tempfile::tempdir().unwrap();
        let wav = crate::testdata::wav_from_samples(&crate::testdata::samples(4410, 2));
        let full = make_zip(&[("a.wav", &wav, true)]);
        let zip = dir.path().join("x.zip");
        std::fs::write(&zip, &full[..full.len() / 2]).unwrap();
        assert!(open_zip(&zip, &dir.path().join(OPENED_DIR)).is_err());
        assert!(zip.exists());
        assert!(!dir.path().join("x").exists());
        // CRC faux : refusé, rien n'est gardé.
        let mut bad = full.clone();
        let pos = 30 + "a.wav".len() + 5;
        bad[pos] ^= 0xFF;
        std::fs::write(&zip, &bad).unwrap();
        assert!(open_zip(&zip, &dir.path().join(OPENED_DIR)).is_err());
        assert!(!dir.path().join("x").exists());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "aucun fichier provisoire laissé");
    }
}
