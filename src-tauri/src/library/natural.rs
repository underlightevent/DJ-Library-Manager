//! Recherche en langage courant (lot B2), hors connexion et sans IA : « house francophone
//! 2010-2015 » devient Genre House, Langue français, Années 2010 à 2015. Les mots non reconnus
//! restent une recherche texte. Rien n'est appliqué sans que l'utilisateur le demande.

use std::collections::HashMap;
use std::path::Path;

use regex::Regex;
use rusqlite::Connection;
use serde::Serialize;

use super::query::{Query, Range};
use crate::error::AppError;

const DEFAULT_VOCAB: &str = include_str!("../../resources/nl_vocabulary.json");

/// Phrase comprise : filtres reconnus (dans le modèle de filtres commun), texte restant.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Parsed {
    /// Des filtres ont été reconnus.
    pub recognized: bool,
    /// Filtres reconnus (seuls les champs de filtre sont remplis).
    pub query: Query,
    /// Mots non compris, gardés en recherche texte.
    pub rest: String,
}

/// Sans accents, en minuscules, apostrophes et ponctuation simplifiées (tirets gardés).
fn fold(s: &str) -> String {
    use unicode_normalization::UnicodeNormalization;
    let mut out = String::with_capacity(s.len());
    for c in s.nfkd() {
        if unicode_normalization::char::is_combining_mark(c) {
            continue;
        }
        match c {
            'œ' => out.push_str("oe"),
            'æ' => out.push_str("ae"),
            '’' | '\'' | '`' => out.push(' '),
            '★' => out.push_str(" etoiles "),
            c if c.is_alphanumeric() || c == '-' || c == '&' => out.extend(c.to_lowercase()),
            _ => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

struct Vocab {
    languages: Vec<(String, String)>,
    genre_syn: Vec<(String, String)>,
    energy: Vec<(String, f64, f64)>,
    moments: Vec<(String, String, f64, f64)>,
    tempo: Vec<(String, Option<f64>, Option<f64>)>,
    favorites: Vec<String>,
    never: Vec<String>,
    exclude: Vec<String>,
    by: Vec<String>,
}

fn load_vocab(data_dir: Option<&Path>) -> Vocab {
    let text = data_dir
        .map(|d| d.join("nl_vocabulary.json"))
        .and_then(|p| {
            if !p.exists() {
                let _ = std::fs::write(&p, DEFAULT_VOCAB);
            }
            std::fs::read_to_string(p).ok()
        })
        .unwrap_or_else(|| DEFAULT_VOCAB.into());
    let v: serde_json::Value = serde_json::from_str(&text).or_else(|_| serde_json::from_str(DEFAULT_VOCAB)).unwrap_or_default();
    let strs = |x: &serde_json::Value| -> Vec<String> { x.as_array().map(|a| a.iter().filter_map(|w| w.as_str()).map(fold).collect()).unwrap_or_default() };
    let num = |x: &serde_json::Value, k: &str| x.get(k).and_then(|n| n.as_f64());
    let mut voc = Vocab { languages: vec![], genre_syn: vec![], energy: vec![], moments: vec![], tempo: vec![], favorites: strs(&v["favorites"]), never: strs(&v["never_played"]), exclude: strs(&v["exclude"]), by: strs(&v["by"]) };
    if let Some(m) = v["languages"].as_object() {
        for (code, words) in m {
            for w in strs(words) {
                voc.languages.push((w, code.clone()));
            }
        }
    }
    if let Some(m) = v["genres"].as_object() {
        for (g, words) in m {
            for w in strs(words) {
                voc.genre_syn.push((w, g.clone()));
            }
        }
    }
    if let Some(m) = v["energy"].as_object() {
        for x in m.values() {
            for w in strs(&x["words"]) {
                voc.energy.push((w, num(x, "min").unwrap_or(1.0), num(x, "max").unwrap_or(10.0)));
            }
        }
    }
    if let Some(m) = v["moments"].as_object() {
        for (name, x) in m {
            for w in strs(&x["words"]) {
                voc.moments.push((w, name.clone(), num(x, "min").unwrap_or(1.0), num(x, "max").unwrap_or(10.0)));
            }
        }
    }
    if let Some(m) = v["tempo"].as_object() {
        for x in m.values() {
            for w in strs(&x["words"]) {
                voc.tempo.push((w, num(x, "min"), num(x, "max")));
            }
        }
    }
    voc
}

fn range(min: Option<f64>, max: Option<f64>) -> Option<Range> {
    Some(Range { min, max })
}

fn push_unique(v: &mut Vec<String>, s: String) {
    if !v.iter().any(|x| x.eq_ignore_ascii_case(&s)) {
        v.push(s);
    }
}

/// Analyse une phrase. `genres` et `artists` : noms connus de la bibliothèque ;
/// `tags` : étiquettes personnelles (nom, identifiant).
pub fn parse_with(text: &str, genres: &[String], artists: &[String], tags: &[(String, i64)], tree: &std::collections::BTreeMap<String, String>, data_dir: Option<&Path>) -> Parsed {
    let voc = load_vocab(data_dir);
    let mut q = Query::default();
    let mut s = format!(" {} ", fold(text));
    let mut hit = false;
    let mut take = |re: &str, s: &mut String, f: &mut dyn FnMut(&regex::Captures)| {
        let r = Regex::new(re).expect("motif");
        let mut found = false;
        let copy = s.clone();
        for c in r.captures_iter(&copy) {
            f(&c);
            found = true;
        }
        if found {
            *s = r.replace_all(&copy, " ").to_string();
        }
        found
    };
    let n = |c: &regex::Captures, i: usize| c.get(i).and_then(|m| m.as_str().parse::<f64>().ok());
    // ---------- Motifs chiffrés ----------
    hit |= take(r" (\d{2,3}(?:[.,]\d)?) ?(?:-|a|to) ?(\d{2,3}(?:[.,]\d)?) ?bpm ", &mut s, &mut |c| q.bpm = range(n(c, 1), n(c, 2)));
    hit |= take(r" (\d{2,3}) ?bpm ", &mut s, &mut |c| q.bpm = range(n(c, 1).map(|v| v - 0.5), n(c, 1).map(|v| v + 0.5)));
    hit |= take(r" (?:entre|between|de|from) ((?:19|20)\d\d) (?:et|and|a|to) ((?:19|20)\d\d) ", &mut s, &mut |c| q.years = range(n(c, 1), n(c, 2)));
    hit |= take(r" ((?:19|20)\d\d) ?- ?((?:19|20)\d\d) ", &mut s, &mut |c| q.years = range(n(c, 1), n(c, 2)));
    hit |= take(r" (?:annees|years|the) ((?:19|20)?\d0)s? ", &mut s, &mut |c| {
        let d = n(c, 1).unwrap_or(0.0);
        let d = if d < 100.0 { if d >= 30.0 { 1900.0 + d } else { 2000.0 + d } } else { d };
        q.years = range(Some(d), Some(d + 9.0));
    });
    hit |= take(r" ((?:19|20)?\d0)s ", &mut s, &mut |c| {
        let d = n(c, 1).unwrap_or(0.0);
        let d = if d < 100.0 { if d >= 30.0 { 1900.0 + d } else { 2000.0 + d } } else { d };
        q.years = range(Some(d), Some(d + 9.0));
    });
    hit |= take(r" (?:apres|after|depuis|since) ((?:19|20)\d\d) ", &mut s, &mut |c| q.years = range(n(c, 1).map(|y| y + 1.0), None));
    hit |= take(r" (?:avant|before) ((?:19|20)\d\d) ", &mut s, &mut |c| q.years = range(None, n(c, 1).map(|y| y - 1.0)));
    hit |= take(r" ([1-5]) ?(?:etoiles?|stars?) ", &mut s, &mut |c| q.min_rating = n(c, 1).unwrap_or(0.0) as u8);
    hit |= take(r" (?:compatibles?|compatible with|compatibles? avec) (\d{1,2}[ab]) ", &mut s, &mut |c| {
        let k = c[1].to_uppercase();
        let (num, l) = k.split_at(k.len() - 1);
        let num: i32 = num.parse().unwrap_or(1);
        let wrap = |x: i32| ((x + 11) % 12) + 1;
        let other = if l == "A" { "B" } else { "A" };
        q.keys = vec![k.clone(), format!("{}{l}", wrap(num - 1)), format!("{}{l}", wrap(num + 1)), format!("{num}{other}")];
    });
    hit |= take(r" (1[0-2]|[1-9])([ab]) ", &mut s, &mut |c| push_unique(&mut q.keys, format!("{}{}", &c[1], c[2].to_uppercase())));
    hit |= take(r" (?:moins de|under|less than|shorter than) (\d+) ?(?:min|minutes?|mn) ", &mut s, &mut |c| q.duration = range(None, n(c, 1).map(|m| m * 60.0)));
    hit |= take(r" (?:plus de|over|more than|longer than) (\d+) ?(?:min|minutes?|mn) ", &mut s, &mut |c| q.duration = range(n(c, 1).map(|m| m * 60.0), None));
    hit |= take(
        r" (?:pas joues?e?s?|not played|unplayed) (?:depuis|for|in|since) (\d+) ?(jours?|days?|semaines?|weeks?|mois|months?|ans?|years?) ",
        &mut s,
        &mut |c| {
            let k = n(c, 1).unwrap_or(1.0) as i64;
            let unit = &c[2];
            let mult = if unit.starts_with('j') || unit.starts_with('d') {
                1
            } else if unit.starts_with('s') || unit.starts_with('w') {
                7
            } else if unit.starts_with('m') {
                30
            } else {
                365
            };
            q.not_played_days = Some(k * mult);
        },
    );
    hit |= take(r" (?:ajoutes?e?s?|added) (ce mois ci|ce mois-ci|ce mois|this month|cette semaine|this week|cette annee|this year|aujourd hui|today) ", &mut s, &mut |c| {
        q.added_days = Some(match &c[1] {
            x if x.contains("semaine") || x.contains("week") => 7,
            x if x.contains("annee") || x.contains("year") => 365,
            x if x.contains("aujourd") || x.contains("today") => 1,
            _ => 31,
        });
    });
    for p in voc.never.iter() {
        hit |= take(&format!(" {} ", regex::escape(p)), &mut s, &mut |_| q.played = Some("never".into()));
    }
    for p in voc.favorites.iter() {
        hit |= take(&format!(" {} ", regex::escape(p)), &mut s, &mut |_| q.min_rating = q.min_rating.max(4));
    }

    // ---------- Mots : genres, langues, artistes, énergie, exclusions ----------
    let words: Vec<String> = s.split_whitespace().map(String::from).collect();
    // Dictionnaire des groupes de mots reconnus : texte plié → (sorte, valeur).
    let mut dict: HashMap<String, (&'static str, String)> = HashMap::new();
    for g in genres {
        dict.insert(fold(g), ("genre", g.clone()));
    }
    for (w, g) in &voc.genre_syn {
        // Le synonyme ne vaut que si le genre existe dans la bibliothèque.
        if let Some(real) = genres.iter().find(|x| fold(x) == fold(g)) {
            dict.entry(w.clone()).or_insert(("genre", real.clone()));
        }
    }
    for (w, code) in &voc.languages {
        dict.entry(w.clone()).or_insert(("language", code.clone()));
    }
    for (w, min, max) in &voc.energy {
        dict.entry(w.clone()).or_insert(("energy", format!("{min}-{max}")));
    }
    for (w, name, min, max) in &voc.moments {
        let tag = tags.iter().find(|(t, _)| fold(t) == fold(name)).map(|(_, id)| id.to_string());
        match tag {
            Some(id) => dict.entry(w.clone()).or_insert(("tag", id)),
            None => dict.entry(w.clone()).or_insert(("energy", format!("{min}-{max}"))),
        };
    }
    for (w, min, max) in &voc.tempo {
        dict.entry(w.clone()).or_insert(("tempo", format!("{}-{}", min.map(|x| x.to_string()).unwrap_or_default(), max.map(|x| x.to_string()).unwrap_or_default())));
    }
    let artist_dict: HashMap<String, String> = artists.iter().map(|a| (fold(a), a.clone())).collect();

    let mut rest: Vec<String> = Vec::new();
    let mut pending_not: Vec<String> = Vec::new();
    let mut neg = false;
    let mut i = 0;
    while i < words.len() {
        // Exclusion : « sans », « pas de », « sauf »…
        if let Some(len) = (1..=2).rev().find(|l| i + l <= words.len() && voc.exclude.contains(&words[i..i + l].join(" "))) {
            neg = true;
            i += len;
            continue;
        }
        // Artiste précédé de « de » / « par » / « by ».
        if voc.by.contains(&words[i]) {
            if let Some((len, name)) = (1..=5).rev().filter(|l| i + 1 + l <= words.len()).find_map(|l| artist_dict.get(&words[i + 1..i + 1 + l].join(" ")).map(|a| (l, a.clone()))) {
                if neg {
                    push_unique(&mut q.artists_not, name);
                } else {
                    push_unique(&mut q.artists, name);
                }
                hit = true;
                neg = false;
                i += 1 + len;
                continue;
            }
        }
        // Groupe de mots le plus long reconnu.
        let found = (1..=4).rev().filter(|l| i + l <= words.len()).find_map(|l| dict.get(&words[i..i + l].join(" ")).map(|v| (l, v.clone())));
        if let Some((len, (kind, value))) = found {
            hit = true;
            match kind {
                "genre" => push_unique(if neg { &mut q.genres_not } else { &mut q.genres }, value),
                "language" => push_unique(if neg { &mut q.languages_not } else { &mut q.languages }, value),
                "tag" => q.tag = value.parse().ok(),
                "energy" => {
                    let (a, b) = value.split_once('-').unwrap_or(("1", "10"));
                    q.energy = range(a.parse().ok(), b.parse().ok());
                }
                "tempo" => {
                    let (a, b) = value.split_once('-').unwrap_or(("", ""));
                    q.bpm = range(a.parse().ok(), b.parse().ok());
                }
                _ => {}
            }
            neg = false;
            i += len;
            continue;
        }
        if neg {
            // « sans hard » : un genre qui contient ce mot (de préférence sous un genre choisi).
            pending_not.push(words[i].clone());
            neg = false;
        } else {
            rest.push(words[i].clone());
        }
        i += 1;
    }
    for w in pending_not {
        let contains = |g: &String| fold(g).split(' ').any(|x| x == w);
        let under: Vec<String> = q.genres.iter().flat_map(|g| crate::library::genres::descendants(tree, g)).filter(|d| contains(d)).collect();
        let all: Vec<String> = genres.iter().filter(|g| contains(g)).cloned().collect();
        let pick = if under.is_empty() { all } else { under };
        if pick.is_empty() {
            rest.push(w);
        } else {
            hit = true;
            for g in pick {
                push_unique(&mut q.genres_not, g);
            }
        }
    }
    Parsed { recognized: hit, query: q, rest: rest.join(" ") }
}

/// Analyse avec les genres, artistes et étiquettes de la bibliothèque.
pub fn parse(conn: &Connection, text: &str, data_dir: Option<&Path>) -> Result<Parsed, AppError> {
    let mut genres: Vec<String> = super::genres::list(conn)?.into_iter().map(|g| g.name).collect();
    {
        let mut st = conn.prepare("SELECT DISTINCT trim(genre) FROM tracks WHERE genre IS NOT NULL AND trim(genre) != ''")?;
        for g in st.query_map([], |r| r.get::<_, String>(0))? {
            let g = g?;
            if !genres.iter().any(|x| x.eq_ignore_ascii_case(&g)) {
                genres.push(g);
            }
        }
    }
    let tree = super::genres::tree(conn);
    for (c, p) in &tree {
        for g in [c, p] {
            if !genres.iter().any(|x| x.eq_ignore_ascii_case(g)) {
                genres.push(g.clone());
            }
        }
    }
    let artists: Vec<String> = conn.prepare("SELECT DISTINCT name FROM track_artists")?.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?;
    let tags: Vec<(String, i64)> = conn.prepare("SELECT name, id FROM user_tags")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(parse_with(text, &genres, &artists, &tags, &tree, data_dir))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn p(text: &str) -> Parsed {
        let genres: Vec<String> = ["House", "Deep House", "Tech House", "Techno", "Hard Techno", "Melodic Techno", "Hip-Hop", "Variété française"].iter().map(|s| s.to_string()).collect();
        let tree: BTreeMap<String, String> =
            [("Deep House", "House"), ("Tech House", "House"), ("Hard Techno", "Techno"), ("Melodic Techno", "Techno")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        parse_with(text, &genres, &["Daft Punk".into(), "Kölsch".into()], &[], &tree, None)
    }

    fn r(min: f64, max: f64) -> Option<Range> {
        Some(Range { min: Some(min), max: Some(max) })
    }

    #[test]
    fn criteres_du_lot() {
        let x = p("house francophone 2010-2015");
        assert_eq!((x.query.genres.clone(), x.query.languages.clone(), x.query.years.clone()), (vec!["House".to_string()], vec!["fr".to_string()], r(2010.0, 2015.0)));
        assert!(x.rest.is_empty());
        let x = p("techno sans hard 130-135 bpm");
        assert_eq!(x.query.genres, ["Techno"]);
        assert_eq!(x.query.genres_not, ["Hard Techno"]);
        assert_eq!(x.query.bpm, r(130.0, 135.0));
        let x = p("années 80 en français 4 étoiles");
        assert_eq!((x.query.years.clone(), x.query.languages.clone(), x.query.min_rating), (r(1980.0, 1989.0), vec!["fr".to_string()], 4));
        let x = p("deep house calme jamais joué");
        assert_eq!(x.query.genres, ["Deep House"]);
        assert_eq!(x.query.energy, r(1.0, 4.0));
        assert_eq!(x.query.played.as_deref(), Some("never"));
        // En anglais.
        let x = p("french house 2010-2015");
        assert_eq!((x.query.genres.clone(), x.query.languages.clone(), x.query.years.clone()), (vec!["House".to_string()], vec!["fr".to_string()], r(2010.0, 2015.0)));
        let x = p("techno without hard 130 to 135 bpm");
        assert_eq!((x.query.genres_not.clone(), x.query.bpm.clone()), (vec!["Hard Techno".to_string()], r(130.0, 135.0)));
        let x = p("80s in french 4 stars");
        assert_eq!((x.query.years.clone(), x.query.min_rating), (r(1980.0, 1989.0), 4));
        // Une recherche simple n'ajoute aucun filtre.
        let x = p("daft punk");
        assert!(!x.recognized);
        assert_eq!(x.rest, "daft punk");
    }

    #[test]
    fn autres_formes() {
        let x = p("entre 2000 et 2005 de Daft Punk compatible 8A");
        assert_eq!(x.query.years, r(2000.0, 2005.0));
        assert_eq!(x.query.artists, ["Daft Punk"]);
        assert_eq!(x.query.keys.len(), 4);
        let x = p("rap moins de 4 minutes pas joué depuis 6 mois");
        assert_eq!(x.query.genres, ["Hip-Hop"]);
        assert_eq!(x.query.duration, Some(Range { min: None, max: Some(240.0) }));
        assert_eq!(x.query.not_played_days, Some(180));
        let x = p("variété française après 2020 ajouté ce mois-ci");
        assert_eq!(x.query.genres, ["Variété française"]);
        assert!(x.query.languages.is_empty(), "« française » fait partie du genre");
        assert_eq!(x.query.years, Some(Range { min: Some(2021.0), max: None }));
        assert_eq!(x.query.added_days, Some(31));
        let x = p("house 124 bpm mes favoris truc");
        assert_eq!(x.query.min_rating, 4);
        assert_eq!(x.rest, "truc");
    }
}
