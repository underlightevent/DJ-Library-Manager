//! Recherche tolérante (lot A2) : normalisation commune du texte, index des mots de la
//! bibliothèque, correspondance exacte, en début de mot ou approchée (fautes de frappe,
//! confusions de sons), classement, « Vouliez-vous dire… », et noms latins (translittération).
//!
//! La même normalisation sert partout (recherche, palette, et plus tard appariement et filtres).

use std::collections::{HashMap, HashSet};

// =====================================================================
// Normalisation
// =====================================================================

/// Forme de recherche d'un texte : minuscules, sans accents, ligatures développées, ponctuation
/// unifiée ; « & / and / et » → « and », « feat. / ft. / featuring » → « feat ». Mots séparés
/// par une espace.
pub fn norm(s: &str) -> String {
    words(s).join(" ")
}

/// Mots normalisés d'un texte.
pub fn words(s: &str) -> Vec<String> {
    use unicode_normalization::UnicodeNormalization;
    let mut flat = String::with_capacity(s.len());
    for c in s.nfkd() {
        if unicode_normalization::char::is_combining_mark(c) {
            continue;
        }
        match c {
            'œ' | 'Œ' => flat.push_str("oe"),
            'æ' | 'Æ' => flat.push_str("ae"),
            'ß' => flat.push_str("ss"),
            'ø' | 'Ø' => flat.push('o'),
            'đ' | 'Đ' | 'ð' => flat.push('d'),
            'ł' | 'Ł' => flat.push('l'),
            'þ' => flat.push_str("th"),
            'ı' => flat.push('i'),
            '&' | '+' => flat.push_str(" & "),
            // Apostrophes et points collent les lettres (« O'Neil » → oneil, « D.J. » → dj).
            '\'' | '’' | '`' | '´' | '.' => {}
            c if c.is_alphanumeric() => flat.extend(c.to_lowercase()),
            _ => flat.push(' '),
        }
    }
    flat.split_whitespace()
        .map(|w| match w {
            "&" | "and" | "et" | "und" | "y" => "and".to_string(),
            "ft" | "feat" | "featuring" => "feat".to_string(),
            w => w.to_string(),
        })
        .collect()
}

/// Forme « sonore » d'un mot : c / s / k / q, ph / f, y / i rapprochés, lettres doublées réduites.
pub fn phonetic(w: &str) -> String {
    let w = w.replace("ph", "f").replace("ck", "k").replace("qu", "k");
    let mut out = String::with_capacity(w.len());
    let mut last = '\0';
    for c in w.chars() {
        let c = match c {
            'c' | 's' | 'q' | 'z' => 'k',
            'y' => 'i',
            'w' => 'v',
            c => c,
        };
        if c != last {
            out.push(c);
        }
        last = c;
    }
    out
}

/// Distance de Damerau-Levenshtein (transpositions comprises), arrêtée au-delà de `max`.
pub fn distance(a: &str, b: &str, max: usize) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > max {
        return max + 1;
    }
    let (n, m) = (a.len(), b.len());
    let mut d = vec![vec![0usize; m + 1]; n + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=n {
        let mut best = usize::MAX;
        for j in 1..=m {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = v;
            best = best.min(v);
        }
        if best > max {
            return max + 1;
        }
    }
    d[n][m]
}

/// Fautes tolérées selon la longueur du mot : 0 jusqu'à 3 lettres, 1 de 4 à 7, 2 au-delà.
pub fn tolerance(len: usize) -> usize {
    match len {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    }
}

// =====================================================================
// Noms latins
// =====================================================================

/// Le texte contient-il une écriture non latine (cyrillique, grec, arabe, hébreu, coréen,
/// japonais, chinois…) ?
pub fn non_latin(s: &str) -> bool {
    s.chars().any(|c| c.is_alphabetic() && !c.is_ascii() && !matches!(c as u32, 0x00C0..=0x024F | 0x1E00..=0x1EFF))
}

/// Translittération locale d'un texte (approximative pour les idéogrammes).
pub fn transliterate(s: &str) -> String {
    let raw = any_ascii::any_ascii(s);
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Nom latin calculé d'un morceau : « artistes – titre – album », translittérés, seulement si
/// l'un d'eux est écrit dans une autre écriture.
pub fn auto_latin(artists: Option<&str>, title: Option<&str>, album: Option<&str>) -> Option<String> {
    let parts = [artists, title, album];
    if !parts.iter().flatten().any(|p| non_latin(p)) {
        return None;
    }
    let out: Vec<String> = parts.iter().flatten().filter(|p| !p.trim().is_empty()).map(|p| transliterate(p)).collect();
    Some(out.join(" – ")).filter(|s| !s.is_empty())
}

// =====================================================================
// Index
// =====================================================================

/// Champs d'un morceau et leur poids dans le classement.
pub const FIELDS: [(&str, u32); 7] = [("title", 3), ("artists", 3), ("latin", 3), ("version", 2), ("album", 1), ("genre", 1), ("file", 1)];

/// Morceau à indexer : identifiant et texte de chaque champ (dans l'ordre de `FIELDS`).
pub struct Doc {
    pub id: i64,
    pub fields: [Option<String>; 7],
}

pub struct Index {
    ids: Vec<i64>,
    /// Vocabulaire trié (pour les débuts de mot) et nombre d'apparitions.
    vocab: Vec<String>,
    freq: Vec<u32>,
    by_word: HashMap<String, u32>,
    /// Pour chaque mot : (morceau, poids du champ).
    post: Vec<Vec<(u32, u8)>>,
    trigrams: HashMap<[char; 3], Vec<u32>>,
    by_sound: HashMap<String, Vec<u32>>,
}

fn trigrams(w: &str) -> Vec<[char; 3]> {
    let c: Vec<char> = std::iter::once('^').chain(w.chars()).chain(std::iter::once('$')).collect();
    c.windows(3).map(|x| [x[0], x[1], x[2]]).collect()
}

impl Index {
    pub fn build(docs: Vec<Doc>) -> Index {
        let mut tmp: HashMap<String, Vec<(u32, u8)>> = HashMap::new();
        let mut ids = Vec::with_capacity(docs.len());
        for (i, d) in docs.into_iter().enumerate() {
            ids.push(d.id);
            let mut seen: HashMap<String, u8> = HashMap::new();
            for (f, text) in d.fields.iter().enumerate() {
                let Some(text) = text else { continue };
                let ws = words(text);
                let w8 = FIELDS[f].1 as u8;
                let mut add = |w: String| {
                    let e = seen.entry(w).or_insert(0);
                    *e = (*e).max(w8);
                };
                for (k, w) in ws.iter().enumerate() {
                    add(w.clone());
                    // Mots collés : « jay z » se retrouve aussi en « jayz ».
                    if let Some(next) = ws.get(k + 1) {
                        add(format!("{w}{next}"));
                    }
                }
            }
            for (w, wt) in seen {
                tmp.entry(w).or_default().push((i as u32, wt));
            }
        }
        let mut vocab: Vec<String> = tmp.keys().cloned().collect();
        vocab.sort();
        let mut by_word = HashMap::with_capacity(vocab.len());
        let mut post = Vec::with_capacity(vocab.len());
        let mut freq = Vec::with_capacity(vocab.len());
        let mut trig: HashMap<[char; 3], Vec<u32>> = HashMap::new();
        let mut by_sound: HashMap<String, Vec<u32>> = HashMap::new();
        for (k, w) in vocab.iter().enumerate() {
            let p = tmp.remove(w).unwrap_or_default();
            freq.push(p.len() as u32);
            post.push(p);
            by_word.insert(w.clone(), k as u32);
            if w.chars().count() >= 4 {
                for t in trigrams(w) {
                    trig.entry(t).or_default().push(k as u32);
                }
            }
            by_sound.entry(phonetic(w)).or_default().push(k as u32);
        }
        Index { ids, vocab, freq, by_word, post, trigrams: trig, by_sound }
    }

    /// Mots du vocabulaire qui répondent à un mot cherché, avec leur qualité :
    /// 3 exact, 2 début de mot, 1 approché.
    fn candidates(&self, q: &str) -> Vec<(u32, u8)> {
        let mut out: HashMap<u32, u8> = HashMap::new();
        if let Some(&k) = self.by_word.get(q) {
            out.insert(k, 3);
        }
        // Début de mot (vocabulaire trié).
        let start = self.vocab.partition_point(|w| w.as_str() < q);
        for k in start..self.vocab.len() {
            if !self.vocab[k].starts_with(q) {
                break;
            }
            out.entry(k as u32).or_insert(2);
        }
        let n = q.chars().count();
        let tol = tolerance(n);
        if tol > 0 {
            // Approché : mots qui partagent des trigrammes, puis distance d'édition.
            let mut shared: HashMap<u32, u32> = HashMap::new();
            for t in trigrams(q) {
                if let Some(list) = self.trigrams.get(&t) {
                    for &k in list {
                        *shared.entry(k).or_insert(0) += 1;
                    }
                }
            }
            let need = (n as u32 + 2).saturating_sub(3 * tol as u32).max(1);
            for (k, c) in shared {
                if c < need || out.contains_key(&k) {
                    continue;
                }
                let w = &self.vocab[k as usize];
                if distance(q, w, tol) <= tol {
                    out.insert(k, 1);
                }
            }
        }
        if n >= 3 {
            if let Some(list) = self.by_sound.get(&phonetic(q)) {
                for &k in list {
                    out.entry(k).or_insert(1);
                }
            }
        }
        out.into_iter().collect()
    }

    /// Recherche : morceaux qui répondent à tous les mots, du plus pertinent au moins
    /// pertinent (exact, puis début de mot, puis approché ; titre et artiste avant album et
    /// genre), et correction proposée quand rien ne répond exactement.
    #[cfg(test)]
    pub fn search(&self, text: &str) -> SearchResult {
        let q = words(text);
        if q.is_empty() {
            return SearchResult::default();
        }
        combine(&q, vec![self.raw(&q, None)])
    }

    /// Résultat d'un index seul ; `skip` : morceaux à ignorer (modifiés depuis sa construction).
    fn raw(&self, q: &[String], skip: Option<&HashSet<i64>>) -> Raw {
        let n = self.ids.len();
        let mut total = vec![0u32; n];
        let mut hits = vec![0u16; n];
        let mut exact_hits = vec![0u16; n];
        let mut fixes: Vec<Fix> = Vec::with_capacity(q.len());
        for (qi, w) in q.iter().enumerate() {
            let cands = self.candidates(w);
            let mut best = vec![0u32; n];
            let mut exact = vec![false; n];
            for &(k, quality) in &cands {
                let mult = [0, 30, 60, 100][quality as usize];
                for &(t, wt) in &self.post[k as usize] {
                    let s = mult * wt as u32;
                    if s > best[t as usize] {
                        best[t as usize] = s;
                    }
                    if quality >= 2 {
                        exact[t as usize] = true;
                    }
                }
            }
            for t in 0..n {
                if best[t] > 0 && hits[t] as usize == qi {
                    hits[t] += 1;
                    total[t] += best[t];
                    if exact[t] {
                        exact_hits[t] += 1;
                    }
                }
            }
            // Correction de ce mot : le mot approché le plus fréquent.
            fixes.push(if cands.iter().any(|c| c.1 >= 2) {
                Fix::Exact
            } else {
                cands
                    .iter()
                    .filter(|c| c.1 == 1)
                    .max_by_key(|c| self.freq[c.0 as usize])
                    .map(|c| Fix::Word(self.vocab[c.0 as usize].clone(), self.freq[c.0 as usize]))
                    .unwrap_or(Fix::None)
            });
        }
        let all = q.len() as u16;
        let keep = |t: usize| skip.map(|s| !s.contains(&self.ids[t])).unwrap_or(true);
        let found: Vec<(i64, u32)> = (0..n).filter(|&t| hits[t] == all && keep(t)).map(|t| (self.ids[t], total[t])).collect();
        let any_exact = (0..n).any(|t| exact_hits[t] == all && keep(t));
        Raw { found, any_exact, fixes }
    }
}

impl Index {
    /// Morceaux trouvés, du plus pertinent au moins pertinent (petits index d'appoint).
    pub fn search_ids(&self, text: &str) -> Vec<i64> {
        let q = words(text);
        if q.is_empty() {
            return vec![];
        }
        combine(&q, vec![self.raw(&q, None)]).ids
    }
}

/// Correction d'un mot cherché dans un index.
#[derive(Clone)]
enum Fix {
    /// Le mot existe tel quel (ou en début de mot) : rien à corriger.
    Exact,
    /// Mot approché le plus fréquent, et sa fréquence.
    Word(String, u32),
    None,
}

struct Raw {
    found: Vec<(i64, u32)>,
    any_exact: bool,
    fixes: Vec<Fix>,
}

/// Fusionne les résultats de plusieurs index (base + morceaux modifiés depuis).
fn combine(q: &[String], raws: Vec<Raw>) -> SearchResult {
    let any_exact = raws.iter().any(|r| r.any_exact);
    let mut fixes: Vec<Fix> = vec![Fix::None; q.len()];
    for r in &raws {
        for (i, f) in r.fixes.iter().enumerate() {
            fixes[i] = match (&fixes[i], f) {
                (Fix::Exact, _) | (_, Fix::Exact) => Fix::Exact,
                (Fix::Word(_, a), Fix::Word(_, b)) if a >= b => fixes[i].clone(),
                (_, Fix::Word(..)) => f.clone(),
                _ => fixes[i].clone(),
            };
        }
    }
    let mut found: Vec<(i64, u32)> = raws.into_iter().flat_map(|r| r.found).collect();
    found.sort_by_key(|x| std::cmp::Reverse(x.1));
    let suggestion = if any_exact || !fixes.iter().any(|f| matches!(f, Fix::Word(..))) {
        None
    } else {
        Some(
            q.iter()
                .zip(&fixes)
                .map(|(w, f)| match f {
                    Fix::Word(x, _) => x.clone(),
                    _ => w.clone(),
                })
                .collect::<Vec<_>>()
                .join(" "),
        )
    };
    SearchResult { ids: found.into_iter().map(|x| x.0).collect(), suggestion }
}

/// Index de la bibliothèque prêt à chercher : index de base, plus un petit index des morceaux
/// modifiés depuis (pour ne pas tout reconstruire à chaque modification).
pub struct Live {
    base: Arc<Index>,
    delta: Option<Index>,
    changed: HashSet<i64>,
}

impl Live {
    pub fn search(&self, text: &str) -> SearchResult {
        let q = words(text);
        if q.is_empty() {
            return SearchResult::default();
        }
        let mut raws = vec![self.base.raw(&q, if self.changed.is_empty() { None } else { Some(&self.changed) })];
        if let Some(d) = &self.delta {
            raws.push(d.raw(&q, None));
        }
        combine(&q, raws)
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct SearchResult {
    /// Morceaux trouvés, du plus pertinent au moins pertinent.
    pub ids: Vec<i64>,
    /// « Vouliez-vous dire… » (rien ne répond exactement).
    pub suggestion: Option<String>,
}

const DOC_SQL: &str = "SELECT id, title, artists, latin, version, album, genre, file_name FROM tracks";

/// Index de morceaux lus dans la base (tous les morceaux, ou ceux d'une condition ; les
/// filtres d'état restent ceux de la requête).
fn build_from_db(conn: &rusqlite::Connection, cond: &str, args: &[i64]) -> Result<Index, crate::error::AppError> {
    let mut st = conn.prepare(&format!("{DOC_SQL} {cond}"))?;
    let docs = st
        .query_map(rusqlite::params_from_iter(args.iter()), |r| {
            Ok(Doc {
                id: r.get(0)?,
                fields: [r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?],
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Index::build(docs))
}

// =====================================================================
// Base de données : index gardé en mémoire, noms latins
// =====================================================================

use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection, OptionalExtension};

use crate::error::AppError;

/// Morceau à traiter pour le nom latin : (id, artiste principal ou artistes, artistes, titre, album).
pub type LatinRow = (i64, Option<String>, Option<String>, Option<String>, Option<String>);
struct Cached {
    /// Identifiant de la base (plusieurs bases dans les essais automatiques).
    token: String,
    /// Dernière modification comprise dans l'index de base.
    base_seq: i64,
    base: Arc<Index>,
    /// Dernière modification comprise dans `live`.
    live_seq: i64,
    live: Arc<Live>,
}

static CACHE: Mutex<Option<Cached>> = Mutex::new(None);

/// Au-delà, l'index de base est reconstruit (une modification touche alors beaucoup de morceaux).
const MAX_CHANGED: usize = 3000;

/// Identifiant de la base et numéro de la dernière modification cherchable (journal rempli par
/// les déclencheurs de la migration 18).
fn stamp(conn: &Connection) -> Result<(String, i64), AppError> {
    Ok(conn.query_row("SELECT token, (SELECT COALESCE(max(seq), 0) FROM search_log) FROM search_token WHERE id = 1", [], |r| {
        Ok((r.get(0)?, r.get(1)?))
    })?)
}

/// Index à jour de la bibliothèque. Construit une fois (au démarrage, en tâche de fond), puis
/// seuls les morceaux modifiés depuis sont relus ; reconstruit quand ils sont trop nombreux.
pub fn index(conn: &Connection) -> Result<Arc<Live>, AppError> {
    refresh_latin(conn)?;
    let (token, seq) = stamp(conn)?;
    let reuse = CACHE.lock().ok().and_then(|g| g.as_ref().filter(|c| c.token == token).map(|c| (c.base_seq, c.base.clone(), c.live_seq, c.live.clone())));
    if let Some((base_seq, base, live_seq, live)) = reuse {
        if live_seq == seq {
            return Ok(live);
        }
        let changed: HashSet<i64> = {
            let mut st = conn.prepare("SELECT DISTINCT track_id FROM search_log WHERE seq > ?1 LIMIT ?2")?;
            let r = st.query_map(params![base_seq, MAX_CHANGED as i64 + 1], |r| r.get(0))?.collect::<Result<_, _>>()?;
            r
        };
        if changed.len() <= MAX_CHANGED {
            let ids: Vec<i64> = changed.iter().copied().collect();
            let marks = vec!["?"; ids.len()].join(",");
            let delta = if ids.is_empty() { None } else { Some(build_from_db(conn, &format!("WHERE id IN ({marks})"), &ids)?) };
            let live = Arc::new(Live { base: base.clone(), delta, changed });
            if let Ok(mut g) = CACHE.lock() {
                *g = Some(Cached { token, base_seq, base, live_seq: seq, live: live.clone() });
            }
            return Ok(live);
        }
    }
    // Construction complète : la liste des morceaux et le numéro de modification sont lus
    // ensemble (même instantané de la base).
    let tx = conn.unchecked_transaction()?;
    let (_, base_seq) = stamp(&tx)?;
    let base = Arc::new(build_from_db(&tx, "", &[])?);
    tx.commit()?;
    // Le journal déjà compris dans l'index ne sert plus.
    conn.execute("DELETE FROM search_log WHERE seq <= ?1", [base_seq])?;
    let live = Arc::new(Live { base: base.clone(), delta: None, changed: HashSet::new() });
    let (token, seq) = stamp(conn)?;
    if let Ok(mut g) = CACHE.lock() {
        *g = Some(Cached { token, base_seq, base, live_seq: if seq == base_seq { seq } else { -1 }, live: live.clone() });
    }
    // Modifié pendant la construction : les morceaux concernés seront relus à la recherche suivante.
    Ok(live)
}

/// Recalcule les noms latins automatiques des morceaux dont le titre, l'artiste ou l'album a
/// changé. Un nom latin saisi à la main n'est jamais remplacé.
pub fn refresh_latin(conn: &Connection) -> Result<usize, AppError> {
    let rows: Vec<LatinRow> = {
        let mut st = conn.prepare("SELECT id, artists, title, album, latin_source FROM tracks WHERE latin_dirty = 1")?;
        let r = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<Result<Vec<_>, _>>()?;
        r
    };
    if rows.is_empty() {
        return Ok(0);
    }
    let tx = conn.unchecked_transaction()?;
    for (id, artists, title, album, source) in &rows {
        if source.as_deref() == Some("manual") {
            tx.execute("UPDATE tracks SET latin_dirty = 0 WHERE id = ?1", [id])?;
            continue;
        }
        let latin = auto_latin(artists.as_deref(), title.as_deref(), album.as_deref());
        let src = latin.as_ref().map(|_| "auto");
        tx.execute("UPDATE tracks SET latin = ?2, latin_source = ?3, latin_dirty = 0 WHERE id = ?1", params![id, latin, src])?;
    }
    tx.commit()?;
    Ok(rows.len())
}

/// Nom latin saisi à la main (verrouillé), ou retour au calcul automatique (`None` ou vide).
pub fn set_latin(conn: &Connection, id: i64, value: Option<&str>) -> Result<(), AppError> {
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => conn.execute(
            "UPDATE tracks SET latin = ?2, latin_source = 'manual', latin_at = unixepoch(), latin_dirty = 0 WHERE id = ?1",
            params![id, v],
        )?,
        None => conn.execute("UPDATE tracks SET latin_source = NULL, latin_at = unixepoch(), latin_dirty = 1 WHERE id = ?1", [id])?,
    };
    refresh_latin(conn)?;
    Ok(())
}

/// Nom latin trouvé sur MusicBrainz (alias ou nom de tri d'un artiste), sauf nom manuel.
pub fn set_latin_musicbrainz(conn: &Connection, id: i64, value: &str) -> Result<bool, AppError> {
    let n = conn.execute(
        "UPDATE tracks SET latin = ?2, latin_source = 'musicbrainz', latin_at = unixepoch(), latin_dirty = 0
         WHERE id = ?1 AND COALESCE(latin_source, '') != 'manual'",
        params![id, value],
    )?;
    Ok(n > 0)
}

/// Nom latin d'un artiste d'après MusicBrainz : alias principal en écriture latine, sinon nom
/// de tri (« Utada, Hikaru » → « Hikaru Utada »). Seulement si le nom correspond bien.
pub fn musicbrainz_artist_latin(v: &serde_json::Value, artist: &str) -> Option<String> {
    let want = norm(artist);
    let list = v.get("artists")?.as_array()?;
    for a in list.iter().take(5) {
        let score = a.get("score").and_then(|x| x.as_i64()).unwrap_or(100);
        let name = a.get("name").and_then(|x| x.as_str()).unwrap_or("");
        if score < 90 || norm(name) != want {
            continue;
        }
        let latin = |s: &str| !s.trim().is_empty() && !non_latin(s);
        let aliases = a.get("aliases").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let alias = aliases
            .iter()
            .filter(|al| al.get("type").and_then(|t| t.as_str()) != Some("Search hint"))
            .filter_map(|al| al.get("name").and_then(|n| n.as_str()).map(|n| (n, al.get("primary").and_then(|p| p.as_bool()).unwrap_or(false))))
            .filter(|(n, _)| latin(n))
            .max_by_key(|(_, p)| *p)
            .map(|(n, _)| n.to_string());
        if alias.is_some() {
            return alias;
        }
        if let Some(sort) = a.get("sort-name").and_then(|x| x.as_str()).filter(|s| latin(s)) {
            return Some(match sort.split_once(", ") {
                Some((last, first)) => format!("{first} {last}"),
                None => sort.to_string(),
            });
        }
    }
    None
}

/// Nom latin d'un morceau dont l'artiste a été trouvé sur MusicBrainz : artiste MusicBrainz,
/// titre et album translittérés.
pub fn latin_with_artist(artist: &str, title: Option<&str>, album: Option<&str>) -> String {
    std::iter::once(artist.to_string())
        .chain([title, album].into_iter().flatten().filter(|p| !p.trim().is_empty()).map(transliterate))
        .collect::<Vec<_>>()
        .join(" – ")
}

/// Morceaux à traiter par « Générer les noms latins » : (id, artiste principal, artistes,
/// titre, album) des morceaux choisis écrits dans une autre écriture, hors noms manuels.
pub fn latin_todo(conn: &Connection, ids: &[i64]) -> Result<Vec<LatinRow>, AppError> {
    let mut out = Vec::new();
    let mut st = conn.prepare("SELECT main_artist, artists, title, album, latin_source FROM tracks WHERE id = ?1")?;
    for &id in ids {
        type Row = (Option<String>, Option<String>, Option<String>, Option<String>, Option<String>);
        let r: Option<Row> =
            st.query_row([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))).optional()?;
        let Some((main, artists, title, album, src)) = r else { continue };
        if src.as_deref() == Some("manual") {
            continue;
        }
        if [&artists, &title, &album].iter().any(|x| x.as_deref().map(non_latin).unwrap_or(false)) {
            out.push((id, main, artists, title, album));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(id: i64, artists: &str, title: &str) -> Doc {
        Doc { id, fields: [Some(title.into()), Some(artists.into()), auto_latin(Some(artists), Some(title), None), None, None, None, None] }
    }

    fn lib() -> Index {
        Index::build(vec![
            doc(1, "Beyoncé", "Halo"),
            doc(2, "Kölsch", "Grey"),
            doc(3, "JAY-Z", "Empire State of Mind"),
            doc(4, "Sébastien Tellier", "La Ritournelle"),
            doc(5, "RÜFÜS DU SOL", "Innerbloom"),
            doc(6, "Daft Punk", "One More Time"),
            doc(7, "Daft Punk", "Around the World"),
            doc(8, "Kygo", "Firestone"),
            doc(9, "Кино", "Группа крови"),
            doc(10, "Ελένη Βιτάλη", "Ποτέ"),
            doc(11, "Simon & Garfunkel", "The Boxer"),
            doc(12, "Calvin Harris ft. Rihanna", "This Is What You Came For"),
        ])
    }

    fn first(i: &Index, q: &str) -> Option<i64> {
        i.search(q).ids.first().copied()
    }

    #[test]
    fn normalisation() {
        assert_eq!(norm("Jay-Z"), "jay z");
        assert_eq!(norm("Œuvre & Straße"), "oeuvre and strasse");
        assert_eq!(norm("Daft Punk feat. Pharrell"), norm("daft punk ft pharrell"));
        assert_eq!(norm("Simon et Garfunkel"), norm("Simon & Garfunkel"));
        assert_eq!(norm("D.J. O'Neil"), "dj oneil");
        assert_eq!(phonetic("beyonse"), phonetic("beyonce"));
    }

    #[test]
    fn criteres_du_lot() {
        let i = lib();
        assert_eq!(first(&i, "beyonse"), Some(1));
        assert_eq!(first(&i, "kolsch"), Some(2));
        assert_eq!(first(&i, "jay z"), Some(3));
        assert_eq!(first(&i, "jayz"), Some(3));
        assert_eq!(first(&i, "sebastien tellier"), Some(4));
        assert_eq!(first(&i, "rufus du sol"), Some(5));
        assert_eq!(first(&i, "daft punk one more time"), Some(6));
        assert_eq!(first(&i, "kino"), Some(9));
        assert_eq!(first(&i, "eleni"), Some(10));
        assert_eq!(first(&i, "simon and garfunkel"), Some(11));
        assert_eq!(first(&i, "calvin harris featuring rihanna"), Some(12));
    }

    #[test]
    fn classement_et_suggestion() {
        let i = lib();
        // « daft » : les deux morceaux de Daft Punk, rien d'autre.
        let r = i.search("daft");
        assert_eq!(r.ids.len(), 2);
        assert_eq!(r.suggestion, None);
        // Faute : trouvé quand même, avec la correction proposée.
        let r = i.search("firestome");
        assert_eq!(r.ids, vec![8]);
        assert_eq!(r.suggestion.as_deref(), Some("firestone"));
        // Mots courts : pas de tolérance (« ka » ne trouve pas « kygo »).
        assert!(i.search("kx").ids.is_empty());
    }

    #[test]
    fn base_et_nom_manuel() {
        let conn = crate::db::open_in_memory().unwrap();
        conn.execute("INSERT INTO volumes (id, uid, label) VALUES (1, 'v', 'v')", []).unwrap();
        conn.execute(
            "INSERT INTO tracks (volume_id, rel_path, file_name, title, artists, main_artist, format) VALUES (1, 'a.mp3', 'a.mp3', 'Группа крови', 'Кино', 'Кино', 'mp3')",
            [],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        let i = index(&conn).unwrap();
        assert_eq!(i.search("kino").ids, vec![id]);
        // Un nouveau morceau et un titre modifié : trouvés sans reconstruire tout l'index.
        conn.execute(
            "INSERT INTO tracks (volume_id, rel_path, file_name, title, artists, main_artist, format) VALUES (1, 'b.mp3', 'b.mp3', 'Halo', 'Beyoncé', 'Beyoncé', 'mp3')",
            [],
        )
        .unwrap();
        let b = conn.last_insert_rowid();
        let live = index(&conn).unwrap();
        assert!(live.delta.is_some());
        assert_eq!(live.search("beyonse").ids, vec![b]);
        assert_eq!(live.search("beyonse").suggestion.as_deref(), Some("beyonce"));
        conn.execute("UPDATE tracks SET title = 'Crazy in Love' WHERE id = ?1", [b]).unwrap();
        let live = index(&conn).unwrap();
        assert!(live.search("halo").ids.is_empty());
        assert_eq!(live.search("crazy love").ids, vec![b]);
        conn.execute("DELETE FROM tracks WHERE id = ?1", [b]).unwrap();
        assert!(index(&conn).unwrap().search("crazy").ids.is_empty());
        let latin: (Option<String>, Option<String>) = conn.query_row("SELECT latin, latin_source FROM tracks WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(latin, (Some("Kino – Gruppa krovi".into()), Some("auto".into())));
        // Nom manuel : gardé même quand les tags changent, et retrouvé par la recherche.
        set_latin(&conn, id, Some("Kino (Cinema)")).unwrap();
        conn.execute("UPDATE tracks SET title = 'Кукушка' WHERE id = ?1", [id]).unwrap();
        assert_eq!(index(&conn).unwrap().search("cinema").ids, vec![id]);
        assert!(!set_latin_musicbrainz(&conn, id, "Autre").unwrap());
        let l: String = conn.query_row("SELECT latin FROM tracks WHERE id = ?1", [id], |r| r.get(0)).unwrap();
        assert_eq!(l, "Kino (Cinema)");
        // Retour au calcul automatique.
        set_latin(&conn, id, None).unwrap();
        let l: String = conn.query_row("SELECT latin FROM tracks WHERE id = ?1", [id], |r| r.get(0)).unwrap();
        assert_eq!(l, "Kino – Kukushka");
    }

    #[test]
    fn alias_musicbrainz() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"artists":[{"score":100,"name":"宇多田ヒカル","sort-name":"Utada, Hikaru","aliases":[{"name":"うただひかる","type":"Search hint"},{"name":"Hikaru Utada","primary":true}]},
                           {"score":100,"name":"Кино","sort-name":"Kino"}]}"#,
        )
        .unwrap();
        assert_eq!(musicbrainz_artist_latin(&v, "宇多田ヒカル").as_deref(), Some("Hikaru Utada"));
        assert_eq!(musicbrainz_artist_latin(&v, "Кино").as_deref(), Some("Kino"));
        assert_eq!(musicbrainz_artist_latin(&v, "Autre"), None);
    }

    #[test]
    fn noms_latins() {
        assert_eq!(auto_latin(Some("Кино"), Some("Группа крови"), None).as_deref(), Some("Kino – Gruppa krovi"));
        assert_eq!(auto_latin(Some("Daft Punk"), Some("Été"), None), None);
        assert!(non_latin("東京") && non_latin("방탄소년단") && !non_latin("Kölsch"));
        assert_eq!(distance("beyonse", "beyonce", 1), 1);
        assert_eq!(distance("ab", "ba", 1), 1);
    }

    /// 100 000 morceaux : moins de 150 ms par recherche (vérifié en version optimisée).
    #[test]
    fn rapide_sur_100_000_morceaux() {
        let syll = ["ka", "lo", "mi", "ra", "ten", "do", "sun", "vel", "pa", "ri", "zor", "an", "bel", "cho", "dex"];
        let mut seed = 7u64;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let word = |rnd: &mut dyn FnMut() -> u64| (0..2 + rnd() % 3).map(|_| syll[(rnd() % syll.len() as u64) as usize]).collect::<String>();
        let docs: Vec<Doc> = (0..100_000)
            .map(|id| {
                let a = format!("{} {}", word(&mut rnd), word(&mut rnd));
                let t = format!("{} {} {}", word(&mut rnd), word(&mut rnd), word(&mut rnd));
                Doc { id, fields: [Some(t), Some(a), None, Some("Extended Mix".into()), Some(word(&mut rnd)), Some("House".into()), None] }
            })
            .collect();
        let t0 = std::time::Instant::now();
        let i = Index::build(docs);
        let built = t0.elapsed();
        let mut worst = std::time::Duration::ZERO;
        for q in ["kalomi", "kalomo", "tendo sun", "ra", "velpari zordex", "chodex belan"] {
            let t = std::time::Instant::now();
            let _ = i.search(q);
            worst = worst.max(t.elapsed());
        }
        eprintln!("index de 100 000 morceaux : {built:?} ; recherche la plus lente : {worst:?}");
        if !cfg!(debug_assertions) {
            assert!(worst.as_millis() < 150, "{worst:?}");
        }
    }
}
