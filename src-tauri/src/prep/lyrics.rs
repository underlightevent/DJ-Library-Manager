//! Paroles d'un morceau, recherchées sur internet dans la base libre LRCLIB (lrclib.net :
//! gratuite, sans clé ; seuls l'artiste et le titre sont envoyés). La langue est déduite du
//! texte trouvé (mots les plus courants de chaque langue). Les paroles sont gardées en base et
//! ajoutées au commentaire du fichier (annulable). Aucun calcul sur le son : rapide.

use serde::Serialize;

use crate::online::http::{Http, NetError};

const API: &str = "https://lrclib.net/api/search";

/// Paroles trouvées pour un morceau.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub text: String,
    /// Le morceau est connu comme instrumental (pas de paroles).
    pub instrumental: bool,
}

/// Paroles enregistrées d'un morceau (détail).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    pub found: bool,
    pub instrumental: bool,
    /// Code de la langue (« fr », « en »…), si elle a pu être reconnue.
    pub language: Option<String>,
    pub text: String,
    /// Date de la recherche (secondes depuis 1970).
    pub searched_at: i64,
}

/// Mots d'un texte, en minuscules, sans accents ni ponctuation.
fn words(s: &str) -> Vec<String> {
    let folded = crate::tags::text::comparable(s);
    folded.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// Titre comparable : sans parenthèses ni crochets (versions, « feat. »…).
fn base_title(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0i32;
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if depth <= 0 => out.push(c),
            _ => {}
        }
    }
    let low = out.to_lowercase();
    let cut = [" feat. ", " feat ", " ft. ", " featuring "].iter().filter_map(|k| low.find(k)).min();
    words(&cut.map(|i| out[..i].to_string()).unwrap_or(out)).join(" ")
}

/// Le résultat correspond-il au morceau (même titre, artiste présent) ?
fn matches(want_artist: &str, want_title: &str, artist: &str, title: &str) -> bool {
    let (wt, t) = (base_title(want_title), base_title(title));
    if wt.is_empty() || wt != t {
        return false;
    }
    let (wa, a) = (words(want_artist).join(" "), words(artist).join(" "));
    !wa.is_empty() && (a.contains(&wa) || wa.contains(&a))
}

/// Cherche les paroles de `artist` – `title`. `Ok(None)` : rien de sûr trouvé.
pub fn search(http: &Http, artist: &str, title: &str) -> Result<Option<Found>, NetError> {
    let t = base_title(title);
    if t.is_empty() || artist.trim().is_empty() {
        return Ok(None);
    }
    let enc = crate::online::http::encode;
    let url = format!("{API}?track_name={}&artist_name={}", enc(title.trim()), enc(artist.trim()));
    let v = match http.get_json("lrclib", &url, &[], true) {
        Ok(v) => v,
        Err(NetError::NotFound) => return Ok(None),
        Err(e) => return Err(e),
    };
    Ok(pick(&v, artist, title))
}

/// Meilleur résultat : paroles du même titre et du même artiste ; sinon « instrumental ».
fn pick(v: &serde_json::Value, artist: &str, title: &str) -> Option<Found> {
    let list = v.as_array()?;
    let ok: Vec<&serde_json::Value> = list
        .iter()
        .filter(|r| matches(artist, title, r["artistName"].as_str().unwrap_or(""), r["trackName"].as_str().unwrap_or("")))
        .collect();
    if let Some(r) = ok.iter().find(|r| r["plainLyrics"].as_str().map(|s| !s.trim().is_empty()).unwrap_or(false)) {
        return Some(Found { text: r["plainLyrics"].as_str().unwrap_or("").trim().to_string(), instrumental: false });
    }
    ok.iter().any(|r| r["instrumental"].as_bool() == Some(true)).then(|| Found { text: String::new(), instrumental: true })
}

/// Mots très courants de chaque langue (reconnaissance de la langue des paroles).
const STOPWORDS: [(&str, &str); 7] = [
    ("fr", "je tu il elle nous vous ils le les des une est pas que qui dans pour sur avec mon ma mes ton ta tes ce cette on ne plus tout moi toi suis sont"),
    ("en", "the and you i to of it is my me that your on for be we all love dont know just like when what can this baby oh with"),
    ("es", "el los las que y en una por con no mi tu te es lo me para como pero yo amor quiero todo mas cuando"),
    ("de", "der die das und ich du nicht ist ein eine mit mich dich mein sie es zu auf wir ihr dann wenn noch nur"),
    ("it", "il di che non un una per mi ti sono con come io tu ma questo della nel gli le amore piu"),
    ("pt", "o os que e nao um uma eu voce meu minha com para por se mais quando tudo amor esta"),
    ("nl", "het een en ik je niet is van dat met op mijn jij we zijn maar wat als nog"),
];

/// Langue du texte (`None` si trop court ou ambigu).
pub fn detect_language(text: &str) -> Option<&'static str> {
    let w = words(text);
    if w.len() < 20 {
        return None;
    }
    let mut scores: Vec<(&str, usize)> = STOPWORDS
        .iter()
        .map(|(code, list)| {
            let set: std::collections::HashSet<&str> = list.split(' ').collect();
            (*code, w.iter().filter(|x| set.contains(x.as_str())).count())
        })
        .collect();
    scores.sort_by(|a, b| b.1.cmp(&a.1));
    let (best, second) = (scores[0], scores[1]);
    (best.1 >= 5 && best.1 as f64 >= second.1 as f64 * 1.3).then_some(best.0)
}

/// Longueur maximale des paroles dans le commentaire (caractères).
const MAX_COMMENT: usize = 1500;

fn shorten(t: &str, max: usize) -> String {
    if t.chars().count() <= max {
        return t.to_string();
    }
    let cut: String = t.chars().take(max).collect();
    let cut = cut.rfind(' ').map(|i| &cut[..i]).unwrap_or(&cut);
    format!("{cut}…")
}

/// Paroles sur une ligne (« / » entre les lignes), pour le commentaire.
pub fn one_line(text: &str) -> String {
    text.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" / ")
}

/// Texte du commentaire : l'ancien commentaire est gardé devant (rien n'est perdu) ; des
/// paroles déjà ajoutées par l'application sont remplacées.
pub fn comment_with(old: Option<&str>, word: &str, lang_label: &str, text: &str) -> String {
    let keep = old
        .map(|o| match o.find(&format!("{word} (")).or_else(|| o.find(&format!("{word} :"))) {
            Some(i) => o[..i].trim_end_matches([' ', '|', '\n']).to_string(),
            None => o.trim().to_string(),
        })
        .filter(|o| !o.is_empty() && !o.chars().all(|c| c.is_ascii_hexdigit() || c.is_whitespace()));
    let head = if lang_label.is_empty() { format!("{word} :") } else { format!("{word} ({lang_label}) :") };
    let lyrics = format!("{head} {}", shorten(text, MAX_COMMENT));
    match keep {
        Some(k) => format!("{k} | {lyrics}"),
        None => lyrics,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titres_et_artistes_compares() {
        assert!(matches("Adele", "Someone Like You", "Adele, Adele", "Someone Like You"));
        assert!(matches("Adele", "Someone Like You", "Adele", "Someone Like You [Someone Like You, 2011]"));
        assert!(matches("Alain Souchon", "On avance", "Alain Souchon", "On Avance"));
        assert!(matches("Beyoncé", "Halo (feat. X)", "Beyonce", "Halo"));
        assert!(!matches("Adele", "Hello", "Adele", "Someone Like You"));
        assert!(!matches("Adele", "Hello", "Lionel Richie", "Hello"));
    }

    #[test]
    fn meilleur_resultat() {
        let v = serde_json::json!([
            { "artistName": "Autre", "trackName": "Hello", "plainLyrics": "faux", "instrumental": false },
            { "artistName": "Adele", "trackName": "Hello", "plainLyrics": "", "instrumental": false },
            { "artistName": "Adele", "trackName": "Hello (Live)", "plainLyrics": "Hello, it's me\nI was wondering", "instrumental": false },
        ]);
        assert_eq!(pick(&v, "Adele", "Hello").unwrap().text, "Hello, it's me\nI was wondering");
        let inst = serde_json::json!([{ "artistName": "Daft Punk", "trackName": "Aerodynamic", "plainLyrics": null, "instrumental": true }]);
        assert!(pick(&inst, "Daft Punk", "Aerodynamic").unwrap().instrumental);
        assert_eq!(pick(&serde_json::json!([]), "A", "B"), None);
    }

    #[test]
    fn langue_reconnue() {
        let fr = "On avance, on avance, on avance, c'est une évidence, on n'a pas assez d'essence pour faire la route dans l'autre sens, il faut qu'on avance, tu vois pas tout ce qu'on dépense, je suis là avec toi et moi";
        assert_eq!(detect_language(fr), Some("fr"));
        let en = "I heard that you settled down, that you found a girl and you're married now, I heard that your dreams came true, guess she gave you things I didn't give to you, never mind I'll find someone like you";
        assert_eq!(detect_language(en), Some("en"));
        let es = "Quiero que sepas que todo lo que tengo es para ti, mi amor, no me dejes, yo te quiero como nadie, cuando me miras todo es mas bonito para mi";
        assert_eq!(detect_language(es), Some("es"));
        assert_eq!(detect_language("la la la"), None);
    }

    #[test]
    fn commentaire_compose() {
        assert_eq!(comment_with(None, "Paroles", "français", "la la"), "Paroles (français) : la la");
        assert_eq!(comment_with(Some("Super titre"), "Paroles", "français", "la la"), "Super titre | Paroles (français) : la la");
        let once = comment_with(Some("Super titre"), "Paroles", "français", "la la");
        assert_eq!(comment_with(Some(&once), "Paroles", "", "yeah"), "Super titre | Paroles : yeah");
        assert_eq!(comment_with(Some(" 0000021A 00000226 "), "Lyrics", "English", "yeah"), "Lyrics (English) : yeah");
        let long = "mot ".repeat(1000);
        let c = comment_with(None, "Paroles", "français", &long);
        assert!(c.chars().count() < 1600 && c.ends_with("mot…"));
        assert_eq!(one_line("a\n\n b \nc"), "a / b / c");
    }
}

#[cfg(test)]
mod reseau {
    /// Essai réel (internet) : un titre connu, puis un titre inventé.
    #[test]
    #[ignore]
    fn recherche_reelle() {
        let dir = tempfile::tempdir().unwrap();
        let http = crate::online::http::Http::new(dir.path().join("absente.db"));
        let f = super::search(&http, "Alain Souchon", "On avance").unwrap().expect("paroles trouvées");
        eprintln!("{} … ({:?})", &f.text.chars().take(80).collect::<String>(), super::detect_language(&f.text));
        assert_eq!(super::detect_language(&f.text), Some("fr"));
        assert_eq!(super::search(&http, "Personne Inconnue", "Titre qui n'existe pas 12345").unwrap(), None);
    }
}
