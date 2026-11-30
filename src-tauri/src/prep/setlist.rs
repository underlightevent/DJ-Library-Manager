//! Générateur de set list (lot D2), extension du générateur de sets de la phase 8 : une set
//! list de 15 minutes à 10 heures, construite par recherche en faisceau selon le tempo, la
//! tonalité (roue Camelot), l'énergie et une courbe de soirée ; bannissements, favoris,
//! titres obligatoires, diversité ; explications et alertes. Les poids sont réglables.

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::djtools::{bpm_diff, key_compat};
use crate::error::AppError;
use crate::library::query::{Query, Range};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Weights {
    pub harmony: f64,
    pub bpm: f64,
    pub curve: f64,
    pub rating: f64,
    pub favorite: f64,
    pub remix: f64,
    pub version: f64,
    pub genre_share: f64,
}

impl Default for Weights {
    fn default() -> Self {
        Weights { harmony: 0.25, bpm: 0.2, curve: 0.3, rating: 0.1, favorite: 0.15, remix: 0.1, version: 0.05, genre_share: 0.15 }
    }
}

/// Titre favori : « must » (doit être joué) ou « prefer » (à privilégier).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Favorite {
    pub id: i64,
    pub kind: String,
}

/// Critères du formulaire « Nouvelle set list ».
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Criteria {
    pub minutes: u32,
    pub start_time: Option<String>,
    // À inclure.
    pub genres: Vec<String>,
    /// Répartition facultative (genre, pourcentage).
    pub genre_share: Vec<(String, f64)>,
    pub years: Option<Range>,
    pub languages: Vec<String>,
    pub min_rating: u8,
    /// Playlists sources facultatives.
    pub sources: Vec<i64>,
    pub fav_artists: Vec<String>,
    pub fav_titles: Vec<Favorite>,
    // À bannir.
    pub ban_genres: Vec<String>,
    pub ban_artists: Vec<String>,
    pub ban_titles: Vec<i64>,
    pub ban_low_quality: bool,
    /// Morceaux joués ces N derniers jours (historique d'écoute).
    pub ban_recent_days: Option<i64>,
    /// Morceaux joués plus de N fois.
    pub ban_overplayed: Option<i64>,
    // Options.
    /// « progressive », « dynamic », « stable », « custom ».
    pub rhythm: String,
    /// Période des vagues (rythme dynamique), en minutes.
    pub period_min: u32,
    /// Courbe dessinée (énergie 1 à 10, points régulièrement espacés).
    pub custom_curve: Vec<f64>,
    /// « avoid », « neutral », « favor ».
    pub remixes: String,
    /// « extended », « radio », « any ».
    pub versions: String,
    pub bpm_min: Option<f64>,
    pub bpm_max: Option<f64>,
    pub max_gap_pct: f64,
    /// « strict », « soft », « ignore ».
    pub harmony: String,
    pub artist_every: usize,
    pub genre_run: usize,
    pub seed: u64,
    /// « Durée en mix » : secondes retirées par transition.
    pub mix_overlap_s: u32,
    pub weights: Weights,
    /// Morceaux verrouillés (position, identifiant) pour « Régénérer autour ».
    pub locked: Vec<(usize, i64)>,
}

impl Default for Criteria {
    fn default() -> Self {
        Criteria {
            minutes: 60,
            start_time: None,
            genres: vec![],
            genre_share: vec![],
            years: None,
            languages: vec![],
            min_rating: 0,
            sources: vec![],
            fav_artists: vec![],
            fav_titles: vec![],
            ban_genres: vec![],
            ban_artists: vec![],
            ban_titles: vec![],
            ban_low_quality: true,
            ban_recent_days: Some(14),
            ban_overplayed: Some(30),
            rhythm: "progressive".into(),
            period_min: 30,
            custom_curve: vec![],
            remixes: "neutral".into(),
            versions: "any".into(),
            bpm_min: None,
            bpm_max: None,
            max_gap_pct: 6.0,
            harmony: "strict".into(),
            artist_every: 10,
            genre_run: 4,
            seed: 1,
            mix_overlap_s: 0,
            weights: Weights::default(),
            locked: vec![],
        }
    }
}

/// Un morceau candidat.
#[derive(Debug, Clone)]
pub struct Cand {
    pub id: i64,
    pub bpm: Option<f64>,
    pub key: Option<String>,
    pub energy: Option<f64>,
    pub genre: String,
    /// Famille du genre (premier niveau de l'arbre), pour la répartition.
    pub family: String,
    pub artists: Vec<String>,
    pub duration_ms: i64,
    pub rating: u8,
    pub version: String,
    pub title: String,
}

impl Cand {
    fn is_remix(&self) -> bool {
        let v = format!("{} {}", self.version, self.title).to_lowercase();
        v.contains("remix") || v.contains("rework") || v.contains("bootleg") || v.contains(" vip")
    }
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Transition {
    /// « same », « compatible », « close » (±2), « clash », « unknown ».
    pub key: String,
    pub bpm_gap_pct: Option<f64>,
    pub weak: bool,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub id: i64,
    /// Heure de passage, depuis le début (ms).
    pub start_ms: i64,
    pub target_bpm: f64,
    pub target_energy: f64,
    pub bpm: Option<f64>,
    pub energy: Option<f64>,
    /// Enchaînement depuis le morceau précédent.
    pub transition: Option<Transition>,
    /// Pourquoi ce morceau : « favorite », « must », « curve », « genre », « rating », « locked ».
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Alert {
    /// « weak_transition », « short », « long », « must_missing », « no_bpm », « no_key », « empty ».
    pub kind: String,
    pub index: Option<usize>,
    pub id: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Generated {
    pub ids: Vec<i64>,
    pub items: Vec<Item>,
    pub alerts: Vec<Alert>,
    pub total_ms: i64,
    pub target_ms: i64,
    pub bpm_min: f64,
    pub bpm_max: f64,
    pub seed: u64,
    pub pool: usize,
}

// =====================================================================
// Réserve de candidats
// =====================================================================

/// Morceaux possibles : filtres, bannissements, fichiers lisibles et accessibles.
pub fn pool(conn: &Connection, c: &Criteria, online_volumes: &HashSet<i64>) -> Result<Vec<Cand>, AppError> {
    let q = Query {
        genres: c.genres.clone(),
        genres_not: c.ban_genres.clone(),
        years: c.years.clone(),
        languages: c.languages.clone(),
        min_rating: c.min_rating,
        artists_not: c.ban_artists.clone(),
        suspect: if c.ban_low_quality { Some(false) } else { None },
        not_played_days: c.ban_recent_days,
        status: Some("ok".into()),
        ..Default::default()
    };
    let mut ids: Vec<i64> = crate::library::query::ids(conn, &q)?;
    if !c.sources.is_empty() {
        let mut src: HashSet<i64> = HashSet::new();
        for pid in &c.sources {
            if let Ok(p) = crate::playlists::get(conn, *pid) {
                src.extend(crate::playlists::track_ids(conn, &p)?);
            }
        }
        ids.retain(|i| src.contains(i));
    }
    let ban: HashSet<i64> = c.ban_titles.iter().copied().collect();
    ids.retain(|i| !ban.contains(i));
    // Les titres obligatoires et favoris restent possibles s'ils ne sont pas bannis.
    for f in &c.fav_titles {
        if !ban.contains(&f.id) && !ids.contains(&f.id) {
            ids.push(f.id);
        }
    }
    let wanted: HashSet<i64> = ids.into_iter().collect();
    let tree = crate::library::genres::tree(conn);
    let family = |g: &str| -> String {
        let mut cur = g.to_string();
        for _ in 0..4 {
            match tree.iter().find(|(k, _)| k.eq_ignore_ascii_case(&cur)) {
                Some((_, p)) => cur = p.clone(),
                None => break,
            }
        }
        cur
    };
    let overplayed = c.ban_overplayed.unwrap_or(i64::MAX);
    let mut st = conn.prepare(
        "SELECT t.id, coalesce(nullif(t.bpm, 0), a.bpm), coalesce(nullif(t.musical_key, ''), a.musical_key), a.energy, coalesce(trim(t.genre), ''),
                coalesce(t.artists, coalesce(t.main_artist, '')), coalesce(t.duration_ms, 0), t.rating, coalesce(t.version, ''), coalesce(t.title, t.file_name),
                t.volume_id, (SELECT count(*) FROM plays p WHERE p.track_id = t.id)
         FROM tracks t LEFT JOIN analysis a ON a.track_id = t.id WHERE t.status = 'ok'",
    )?;
    let rows = st.query_map([], |r| {
        Ok((
            Cand {
                id: r.get(0)?,
                bpm: r.get::<_, Option<f64>>(1)?.filter(|b| *b > 0.0),
                key: r.get::<_, Option<String>>(2)?.filter(|k| !k.is_empty()),
                energy: r.get::<_, Option<i64>>(3)?.map(|e| e as f64),
                genre: r.get(4)?,
                family: String::new(),
                artists: r.get::<_, String>(5)?.split(", ").map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect(),
                duration_ms: r.get(6)?,
                rating: r.get::<_, i64>(7)? as u8,
                version: r.get(8)?,
                title: r.get(9)?,
            },
            r.get::<_, i64>(10)?,
            r.get::<_, i64>(11)?,
        ))
    })?;
    let mut out = Vec::new();
    let fav: HashSet<i64> = c.fav_titles.iter().map(|f| f.id).collect();
    for row in rows {
        let (mut cand, vol, plays) = row?;
        if !wanted.contains(&cand.id) || cand.duration_ms < 60_000 || !online_volumes.contains(&vol) {
            continue;
        }
        if plays > overplayed && !fav.contains(&cand.id) {
            continue;
        }
        if c.versions == "extended" && crate::library::matching::version_family(Some(&cand.version)) == "radio" {
            continue;
        }
        cand.family = family(&cand.genre);
        out.push(cand);
    }
    Ok(out)
}

// =====================================================================
// Courbe cible
// =====================================================================

/// Énergie (1 à 10) visée à l'instant `t` (0 à 1) de la set list.
pub fn target_energy(c: &Criteria, t: f64, minutes: f64) -> f64 {
    let prog = 3.0 + 6.0 * t;
    match c.rhythm.as_str() {
        "stable" => 6.0,
        "dynamic" => {
            let period = c.period_min.clamp(20, 60) as f64;
            (prog + 1.8 * (2.0 * std::f64::consts::PI * t * minutes / period).sin()).clamp(1.0, 10.0)
        }
        "custom" if c.custom_curve.len() >= 2 => {
            let n = c.custom_curve.len() - 1;
            let x = t * n as f64;
            let i = (x.floor() as usize).min(n - 1);
            let f = x - i as f64;
            (c.custom_curve[i] * (1.0 - f) + c.custom_curve[i + 1] * f).clamp(1.0, 10.0)
        }
        _ => prog,
    }
}

/// BPM visé : suit l'énergie entre le minimum et le maximum.
pub fn target_bpm(e: f64, bmin: f64, bmax: f64) -> f64 {
    bmin + (e - 1.0) / 9.0 * (bmax - bmin)
}

// =====================================================================
// Assemblage
// =====================================================================

fn key_status(a: Option<&str>, b: Option<&str>) -> &'static str {
    match (a, b) {
        (Some(a), Some(b)) => match key_compat(a, b) {
            "same" => "same",
            "relative" | "adjacent" => "compatible",
            "energy" => "close",
            "unknown" => "unknown",
            _ => "clash",
        },
        _ => "unknown",
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % 1_000_000) as f64 / 1_000_000.0
    }
}

#[derive(Clone)]
struct State {
    seq: Vec<usize>,
    score: f64,
    elapsed: i64,
    done: bool,
}

struct Ctx<'a> {
    c: &'a Criteria,
    cands: &'a [Cand],
    bmin: f64,
    bmax: f64,
    goal: i64,
    overlap: i64,
    fav_artists: HashSet<String>,
    fav: HashMap<i64, String>,
    shares: Vec<(String, f64)>,
}

impl Ctx<'_> {
    fn targets(&self, elapsed: i64) -> (f64, f64) {
        let t = (elapsed as f64 / self.goal.max(1) as f64).clamp(0.0, 1.0);
        let e = target_energy(self.c, t, self.goal as f64 / 60_000.0);
        (e, target_bpm(e, self.bmin, self.bmax))
    }

    /// Le morceau `k` peut-il suivre l'état ? (bannissements déjà appliqués à la réserve)
    fn allowed(&self, s: &State, k: usize, strict: bool) -> bool {
        if s.seq.contains(&k) {
            return false;
        }
        let x = &self.cands[k];
        // Diversité : même artiste au plus une fois tous les N morceaux ; même genre au plus N fois d'affilée.
        let n = self.c.artist_every.max(1);
        let recent = &s.seq[s.seq.len().saturating_sub(n - 1)..];
        if recent.iter().any(|&j| self.cands[j].artists.iter().any(|a| x.artists.iter().any(|b| a.eq_ignore_ascii_case(b)))) {
            return false;
        }
        let run = self.c.genre_run.max(1);
        if s.seq.len() >= run && !x.genre.is_empty() && s.seq[s.seq.len() - run..].iter().all(|&j| self.cands[j].genre.eq_ignore_ascii_case(&x.genre)) {
            return false;
        }
        if let Some(&last) = s.seq.last() {
            let l = &self.cands[last];
            if let (Some(a), Some(b)) = (l.bpm, x.bpm) {
                if bpm_diff(a, b).map(|d| d.abs() > self.c.max_gap_pct).unwrap_or(false) && strict {
                    return false;
                }
            }
            if strict && self.c.harmony == "strict" && key_status(l.key.as_deref(), x.key.as_deref()) == "clash" {
                return false;
            }
        }
        // Durée : ne pas dépasser la cible de plus de 3 minutes.
        if strict && s.elapsed + x.duration_ms - self.overlap > self.goal + 180_000 {
            return false;
        }
        true
    }

    /// Score local (0 à environ 1) d'un morceau ajouté après l'état.
    fn local(&self, s: &State, k: usize) -> f64 {
        let x = &self.cands[k];
        let w = &self.c.weights;
        let (te, tb) = self.targets(s.elapsed + (x.duration_ms - self.overlap) / 2);
        let mut sc = 0.0;
        if let Some(&last) = s.seq.last() {
            let l = &self.cands[last];
            let h = match key_status(l.key.as_deref(), x.key.as_deref()) {
                "same" => 1.0,
                "compatible" => 0.85,
                "close" => if self.c.harmony == "soft" { 0.55 } else { 0.35 },
                "unknown" => 0.4,
                _ => if self.c.harmony == "ignore" { 0.5 } else { 0.05 },
            };
            sc += w.harmony * if self.c.harmony == "ignore" { 0.5 } else { h };
            let g = match (l.bpm, x.bpm) {
                (Some(a), Some(b)) => bpm_diff(a, b).map(|d| (1.0 - d.abs() / self.c.max_gap_pct.max(0.5)).max(0.0)).unwrap_or(0.3),
                _ => 0.3,
            };
            sc += w.bpm * g;
        }
        let fe = x.energy.map(|e| 1.0 - ((e - te).abs() / 5.0).min(1.0)).unwrap_or(0.4);
        let fb = x.bpm.map(|b| 1.0 - ((b - tb).abs() / 10.0).min(1.0)).unwrap_or(0.3);
        sc += w.curve * (0.5 * fe + 0.5 * fb);
        sc += w.rating * x.rating as f64 / 5.0;
        let fav = x.artists.iter().any(|a| self.fav_artists.contains(&a.to_lowercase())) || self.fav.contains_key(&x.id);
        if fav {
            sc += w.favorite * if self.fav.get(&x.id).map(|k| k == "must").unwrap_or(false) { 1.5 } else { 1.0 };
        }
        sc += w.remix
            * match (self.c.remixes.as_str(), x.is_remix()) {
                ("favor", true) => 1.0,
                ("favor", false) => -0.3,
                ("avoid", true) => -1.0,
                _ => 0.0,
            };
        let fam = crate::library::matching::version_family(Some(&x.version));
        sc += w.version
            * match self.c.versions.as_str() {
                "extended" if fam == "extended" => 1.0,
                "radio" if fam == "radio" => 1.0,
                "radio" if fam == "extended" => -0.5,
                _ => 0.0,
            };
        if !self.shares.is_empty() {
            // Répartition des genres : favorise le genre en retard sur sa part.
            let total = s.seq.len().max(1) as f64;
            if let Some((_, want)) = self.shares.iter().find(|(g, _)| g.eq_ignore_ascii_case(&x.family) || g.eq_ignore_ascii_case(&x.genre)) {
                let have = s.seq.iter().filter(|&&j| self.cands[j].family.eq_ignore_ascii_case(&x.family) || self.cands[j].genre.eq_ignore_ascii_case(&x.genre)).count() as f64 / total;
                sc += w.genre_share * ((want - have) * 3.0).clamp(-1.0, 1.0);
            } else {
                sc -= w.genre_share * 0.5;
            }
        }
        if x.bpm.is_none() || x.key.is_none() {
            sc -= 0.1;
        }
        sc
    }
}

const BEAM: usize = 20;
const PER_STATE: usize = 12;
const SAMPLE: usize = 2500;

/// Génère une set list.
pub fn generate(cands: &[Cand], c: &Criteria) -> Generated {
    let goal = c.minutes.clamp(15, 600) as i64 * 60_000;
    let mut g = Generated { target_ms: goal, seed: c.seed, pool: cands.len(), ..Default::default() };
    if cands.is_empty() {
        g.alerts.push(Alert { kind: "empty".into(), ..Default::default() });
        return g;
    }
    // Plage de BPM : celle choisie, sinon du 10e au 90e centile de la réserve.
    let mut bpms: Vec<f64> = cands.iter().filter_map(|x| x.bpm).collect();
    bpms.sort_by(|a, b| a.total_cmp(b));
    let pct = |p: f64| bpms.get(((bpms.len() as f64 - 1.0) * p) as usize).copied().unwrap_or(124.0);
    let bmin = c.bpm_min.unwrap_or_else(|| pct(0.1));
    let bmax = c.bpm_max.unwrap_or_else(|| pct(0.9)).max(bmin);
    let ctx = Ctx {
        c,
        cands,
        bmin,
        bmax,
        goal,
        overlap: c.mix_overlap_s as i64 * 1000,
        fav_artists: c.fav_artists.iter().map(|a| a.trim().to_lowercase()).collect(),
        fav: c.fav_titles.iter().map(|f| (f.id, f.kind.clone())).collect(),
        shares: {
            let sum: f64 = c.genre_share.iter().map(|x| x.1.max(0.0)).sum();
            if sum > 0.0 { c.genre_share.iter().map(|(g, p)| (g.clone(), p.max(0.0) / sum)).collect() } else { vec![] }
        },
    };
    let index_of: HashMap<i64, usize> = cands.iter().enumerate().map(|(i, x)| (x.id, i)).collect();
    let locked: HashMap<usize, usize> = c.locked.iter().filter_map(|(pos, id)| index_of.get(id).map(|k| (*pos, *k))).collect();
    // Candidats triés par BPM : la fenêtre autour du morceau précédent se trouve vite.
    let mut by_bpm: Vec<usize> = (0..cands.len()).collect();
    by_bpm.sort_by(|&a, &b| cands[a].bpm.unwrap_or(0.0).total_cmp(&cands[b].bpm.unwrap_or(0.0)));
    let bpm_of = |k: usize| cands[k].bpm.unwrap_or(0.0);
    let no_bpm: Vec<usize> = (0..cands.len()).filter(|&k| cands[k].bpm.is_none()).collect();
    let mut rng = Rng(c.seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);

    let mut beams = vec![State { seq: vec![], score: 0.0, elapsed: 0, done: false }];
    for step in 0..2000 {
        if beams.iter().all(|s| s.done) {
            break;
        }
        let mut next: Vec<State> = Vec::new();
        for s in &beams {
            if s.done {
                next.push(s.clone());
                continue;
            }
            // Morceau verrouillé à cette position.
            if let Some(&k) = locked.get(&step) {
                let mut n = s.clone();
                if !n.seq.contains(&k) {
                    n.elapsed += cands[k].duration_ms - ctx.overlap;
                    n.seq.push(k);
                    n.score += ctx.local(s, k);
                }
                n.done = n.elapsed >= goal - 180_000;
                next.push(n);
                continue;
            }
            // Fenêtre de candidats : tempo proche du précédent (ou de la cible au départ).
            let center = s.seq.last().and_then(|&l| cands[l].bpm).unwrap_or_else(|| ctx.targets(s.elapsed).1);
            let lo = center * (1.0 - ctx.c.max_gap_pct.max(1.0) / 100.0);
            let hi = center * (1.0 + ctx.c.max_gap_pct.max(1.0) / 100.0);
            let a = by_bpm.partition_point(|&k| bpm_of(k) < lo);
            let b = by_bpm.partition_point(|&k| bpm_of(k) <= hi);
            let mut window: Vec<usize> = by_bpm[a..b].to_vec();
            window.extend(no_bpm.iter().copied());
            if window.len() > SAMPLE {
                // Échantillon tiré avec la graine : rapide sur une très grande bibliothèque.
                let step_n = window.len() as f64 / SAMPLE as f64;
                let off = rng.next() * step_n;
                window = (0..SAMPLE).filter_map(|i| window.get((off + i as f64 * step_n) as usize).copied()).collect();
            }
            let mut scored: Vec<(f64, usize)> = window.iter().copied().filter(|&k| ctx.allowed(s, k, true)).map(|k| (ctx.local(s, k) + 0.06 * rng.next(), k)).collect();
            if scored.is_empty() {
                // Rien de compatible : on relâche les contraintes (signalé par une alerte).
                scored = (0..cands.len()).filter(|&k| ctx.allowed(s, k, false)).map(|k| (ctx.local(s, k) - 0.3 + 0.06 * rng.next(), k)).collect();
            }
            scored.sort_by(|x, y| y.0.total_cmp(&x.0));
            if scored.is_empty() {
                let mut n = s.clone();
                n.done = true;
                next.push(n);
                continue;
            }
            for (sc, k) in scored.into_iter().take(PER_STATE) {
                let mut n = s.clone();
                n.seq.push(k);
                n.score += sc;
                n.elapsed += cands[k].duration_ms - ctx.overlap;
                n.done = n.elapsed >= goal - 180_000;
                next.push(n);
            }
        }
        // Garder les meilleures suites (score moyen), sans doublon de dernier morceau.
        next.sort_by(|x, y| (y.score / y.seq.len().max(1) as f64).total_cmp(&(x.score / x.seq.len().max(1) as f64)));
        let mut seen = HashSet::new();
        beams = next.into_iter().filter(|s| seen.insert((s.seq.last().copied(), s.seq.len(), s.done))).take(BEAM).collect();
    }
    let best = beams
        .into_iter()
        .min_by(|x, y| {
            let dx = (x.elapsed - goal).abs() > 180_000;
            let dy = (y.elapsed - goal).abs() > 180_000;
            dx.cmp(&dy).then((y.score / y.seq.len().max(1) as f64).total_cmp(&(x.score / x.seq.len().max(1) as f64)))
        })
        .unwrap_or(State { seq: vec![], score: 0.0, elapsed: 0, done: true });
    let mut ids: Vec<i64> = best.seq.iter().map(|&k| cands[k].id).collect();

    // Titres « doit être joué » : placés là où leur tempo et leur énergie conviennent le mieux.
    for f in c.fav_titles.iter().filter(|f| f.kind == "must") {
        if ids.contains(&f.id) {
            continue;
        }
        let Some(&k) = index_of.get(&f.id) else {
            g.alerts.push(Alert { kind: "must_missing".into(), id: Some(f.id), index: None });
            continue;
        };
        let x = &cands[k];
        let mut best_pos = ids.len();
        let mut best_cost = f64::MAX;
        let mut t = 0i64;
        for pos in 0..=ids.len() {
            let (te, tb) = ctx.targets(t);
            let cost = x.energy.map(|e| (e - te).abs()).unwrap_or(2.0) + x.bpm.map(|b| (b - tb).abs() / 2.0).unwrap_or(2.0);
            if cost < best_cost {
                best_cost = cost;
                best_pos = pos;
            }
            if let Some(&id) = ids.get(pos) {
                t += cands[index_of[&id]].duration_ms - ctx.overlap;
            }
        }
        ids.insert(best_pos, f.id);
        // Garder la durée : retirer un morceau ordinaire si on dépasse de plus de 3 minutes.
        let total: i64 = ids.iter().map(|id| cands[index_of[id]].duration_ms - ctx.overlap).sum();
        if total > goal + 180_000 {
            let protect: HashSet<i64> = c.fav_titles.iter().map(|f| f.id).chain(c.locked.iter().map(|l| l.1)).collect();
            if let Some(pos) = ids.iter().rposition(|id| !protect.contains(id)) {
                ids.remove(pos);
            }
        }
    }
    let gen = analyze(cands, c, &ids, bmin, bmax);
    g.ids = gen.ids;
    g.items = gen.items;
    g.alerts.extend(gen.alerts);
    g.total_ms = gen.total_ms;
    g.bpm_min = bmin;
    g.bpm_max = bmax;
    g
}

/// Recalcule transitions, explications et alertes pour un ordre donné (après un réglage à la main).
pub fn analyze(cands: &[Cand], c: &Criteria, ids: &[i64], bmin: f64, bmax: f64) -> Generated {
    let goal = c.minutes.clamp(15, 600) as i64 * 60_000;
    let by_id: HashMap<i64, &Cand> = cands.iter().map(|x| (x.id, x)).collect();
    let overlap = c.mix_overlap_s as i64 * 1000;
    let fav_artists: HashSet<String> = c.fav_artists.iter().map(|a| a.trim().to_lowercase()).collect();
    let fav: HashMap<i64, String> = c.fav_titles.iter().map(|f| (f.id, f.kind.clone())).collect();
    let locked: HashSet<i64> = c.locked.iter().map(|l| l.1).collect();
    let mut g = Generated { target_ms: goal, seed: c.seed, bpm_min: bmin, bpm_max: bmax, pool: cands.len(), ..Default::default() };
    let mut t = 0i64;
    let mut prev: Option<&Cand> = None;
    for (i, id) in ids.iter().enumerate() {
        let Some(x) = by_id.get(id).copied() else { continue };
        let te = target_energy(c, (t as f64 / goal as f64).clamp(0.0, 1.0), goal as f64 / 60_000.0);
        let tb = target_bpm(te, bmin, bmax);
        let transition = prev.map(|p| {
            let key = key_status(p.key.as_deref(), x.key.as_deref()).to_string();
            let gap = match (p.bpm, x.bpm) {
                (Some(a), Some(b)) => bpm_diff(a, b).map(|d| (d * 10.0).round() / 10.0),
                _ => None,
            };
            let weak = (c.harmony != "ignore" && key == "clash") || gap.map(|d| d.abs() > c.max_gap_pct).unwrap_or(false);
            Transition { key, bpm_gap_pct: gap, weak }
        });
        if transition.as_ref().map(|t| t.weak).unwrap_or(false) {
            g.alerts.push(Alert { kind: "weak_transition".into(), index: Some(i), id: Some(*id) });
        }
        if x.bpm.is_none() {
            g.alerts.push(Alert { kind: "no_bpm".into(), index: Some(i), id: Some(*id) });
        }
        if x.key.is_none() {
            g.alerts.push(Alert { kind: "no_key".into(), index: Some(i), id: Some(*id) });
        }
        let mut reasons = Vec::new();
        if locked.contains(id) {
            reasons.push("locked".into());
        }
        match fav.get(id).map(String::as_str) {
            Some("must") => reasons.push("must".into()),
            Some(_) => reasons.push("favorite".into()),
            None if x.artists.iter().any(|a| fav_artists.contains(&a.to_lowercase())) => reasons.push("favorite".into()),
            _ => {}
        }
        let fe = x.energy.map(|e| 1.0 - ((e - te).abs() / 5.0).min(1.0)).unwrap_or(0.0);
        let fb = x.bpm.map(|b| 1.0 - ((b - tb).abs() / 10.0).min(1.0)).unwrap_or(0.0);
        if 0.5 * fe + 0.5 * fb > 0.7 {
            reasons.push("curve".into());
        }
        if c.genre_share.iter().any(|(gn, _)| gn.eq_ignore_ascii_case(&x.family) || gn.eq_ignore_ascii_case(&x.genre)) {
            reasons.push("genre".into());
        }
        if x.rating >= 4 {
            reasons.push("rating".into());
        }
        g.items.push(Item { id: *id, start_ms: t, target_bpm: (tb * 10.0).round() / 10.0, target_energy: (te * 10.0).round() / 10.0, bpm: x.bpm, energy: x.energy, transition, reasons });
        g.ids.push(*id);
        t += x.duration_ms - overlap;
        prev = Some(x);
    }
    g.total_ms = t;
    if t < goal - 180_000 {
        g.alerts.push(Alert { kind: "short".into(), ..Default::default() });
    } else if t > goal + 180_000 {
        g.alerts.push(Alert { kind: "long".into(), ..Default::default() });
    }
    for f in c.fav_titles.iter().filter(|f| f.kind == "must") {
        if !ids.contains(&f.id) && !g.alerts.iter().any(|a| a.kind == "must_missing" && a.id == Some(f.id)) {
            g.alerts.push(Alert { kind: "must_missing".into(), id: Some(f.id), index: None });
        }
    }
    g
}

/// Cinq morceaux compatibles avec les voisins de la position `index`.
pub fn alternatives(cands: &[Cand], c: &Criteria, ids: &[i64], index: usize) -> Vec<i64> {
    let by_id: HashMap<i64, &Cand> = cands.iter().map(|x| (x.id, x)).collect();
    let prev = index.checked_sub(1).and_then(|i| ids.get(i)).and_then(|id| by_id.get(id)).copied();
    let next = ids.get(index + 1).and_then(|id| by_id.get(id)).copied();
    let cur = ids.get(index).and_then(|id| by_id.get(id)).copied();
    let used: HashSet<i64> = ids.iter().copied().collect();
    let fit = |x: &Cand, n: Option<&Cand>| -> f64 {
        let Some(n) = n else { return 0.5 };
        let h = match key_status(n.key.as_deref(), x.key.as_deref()) {
            "same" => 1.0,
            "compatible" => 0.85,
            "close" => 0.5,
            "unknown" => 0.4,
            _ => 0.05,
        };
        let b = match (n.bpm, x.bpm) {
            (Some(a), Some(b)) => bpm_diff(a, b).map(|d| (1.0 - d.abs() / c.max_gap_pct.max(0.5)).max(0.0)).unwrap_or(0.3),
            _ => 0.3,
        };
        h * 0.5 + b * 0.5
    };
    let mut v: Vec<(f64, i64)> = cands
        .iter()
        .filter(|x| !used.contains(&x.id))
        .map(|x| {
            let e = match (cur.and_then(|c| c.energy), x.energy) {
                (Some(a), Some(b)) => 1.0 - ((a - b).abs() / 5.0).min(1.0),
                _ => 0.5,
            };
            (fit(x, prev) + fit(x, next) + 0.5 * e, x.id)
        })
        .collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.into_iter().take(5).map(|x| x.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: [&str; 24] = ["Am", "C", "Em", "G", "Bm", "D", "F#m", "A", "C#m", "E", "G#m", "B", "D#m", "F#", "Bbm", "C#", "Fm", "Ab", "Cm", "Eb", "Gm", "Bb", "Dm", "F"];

    pub(super) fn library(n: usize, seed: u64) -> Vec<Cand> {
        let mut r = Rng(seed | 1);
        let genres = ["House", "Deep House", "Tech House", "Techno", "Hip-Hop", "Disco", "Afro House"];
        (0..n)
            .map(|i| {
                let g = genres[(r.next() * genres.len() as f64) as usize % genres.len()];
                let fam = if g.contains("House") { "House" } else { g };
                Cand {
                    id: i as i64 + 1,
                    bpm: Some(110.0 + (r.next() * 30.0).floor()),
                    key: Some(KEYS[(r.next() * 24.0) as usize % 24].to_string()),
                    energy: Some((1.0 + r.next() * 9.0).floor()),
                    genre: g.into(),
                    family: fam.into(),
                    artists: vec![format!("Artiste {}", (r.next() * (n as f64 / 8.0).max(30.0)) as usize)],
                    duration_ms: 180_000 + (r.next() * 240_000.0) as i64,
                    rating: (r.next() * 6.0) as u8,
                    version: if r.next() < 0.2 { "Remix".into() } else if r.next() < 0.3 { "Extended Mix".into() } else { String::new() },
                    title: format!("Titre {i}"),
                }
            })
            .collect()
    }

    fn crit(minutes: u32, seed: u64) -> Criteria {
        Criteria { minutes, seed, ..Default::default() }
    }

    #[test]
    fn duree_et_reproductibilite() {
        let lib = library(3000, 5);
        let g = generate(&lib, &crit(120, 7));
        assert!((g.total_ms - g.target_ms).abs() <= 180_000, "{} vs {}", g.total_ms, g.target_ms);
        assert_eq!(generate(&lib, &crit(120, 7)).ids, g.ids, "même graine : même set list");
        assert_ne!(generate(&lib, &crit(120, 8)).ids, g.ids, "autre graine : autre set list");
    }

    #[test]
    fn harmonie_stricte_respectee() {
        let lib = library(3000, 9);
        let g = generate(&lib, &crit(180, 3));
        for (i, it) in g.items.iter().enumerate() {
            if let Some(t) = &it.transition {
                if t.key == "clash" {
                    assert!(g.alerts.iter().any(|a| a.kind == "weak_transition" && a.index == Some(i)), "transition {i} non signalée");
                }
            }
        }
        let clashes = g.items.iter().filter(|i| i.transition.as_ref().map(|t| t.key == "clash").unwrap_or(false)).count();
        assert!(clashes <= g.items.len() / 20, "{clashes} transitions hors Camelot");
    }

    #[test]
    fn courbes_progressive_et_dynamique() {
        let lib = library(4000, 11);
        let g = generate(&lib, &crit(240, 2));
        let n = g.items.len();
        let avg = |s: &[Item]| s.iter().filter_map(|i| i.bpm).sum::<f64>() / s.len().max(1) as f64;
        assert!(avg(&g.items[n * 3 / 4..]) > avg(&g.items[..n / 4]) + 3.0, "Progressive : BPM globalement montant");
        let d = generate(&lib, &Criteria { rhythm: "dynamic".into(), period_min: 30, ..crit(240, 2) });
        // Vagues : la cible change de sens plusieurs fois.
        let tg: Vec<f64> = d.items.iter().map(|i| i.target_energy).collect();
        let turns = tg.windows(3).filter(|w| (w[1] - w[0]) * (w[2] - w[1]) < 0.0).count();
        assert!(turns >= 4, "{turns} changements de sens");
    }

    #[test]
    fn remixes_favorises() {
        let lib = library(3000, 13);
        let share = |c: &Criteria| {
            let g = generate(&lib, c);
            let by: HashMap<i64, &Cand> = lib.iter().map(|x| (x.id, x)).collect();
            g.ids.iter().filter(|id| by[id].is_remix()).count() as f64 / g.ids.len().max(1) as f64
        };
        let neutral = share(&crit(180, 4));
        let favor = share(&Criteria { remixes: "favor".into(), ..crit(180, 4) });
        assert!(favor > neutral + 0.15, "favoriser {favor:.2} contre neutre {neutral:.2}");
    }

    #[test]
    fn titres_obligatoires() {
        let lib = library(2000, 17);
        let must: Vec<Favorite> = [5, 50, 500].iter().map(|&id| Favorite { id, kind: "must".into() }).collect();
        let g = generate(&lib, &Criteria { fav_titles: must.clone(), ..crit(90, 1) });
        for f in &must {
            assert!(g.ids.contains(&f.id), "titre {} absent", f.id);
        }
        // Un titre introuvable donne une alerte.
        let g = generate(&lib, &Criteria { fav_titles: vec![Favorite { id: 999_999, kind: "must".into() }], ..crit(60, 1) });
        assert!(g.alerts.iter().any(|a| a.kind == "must_missing"));
    }

    #[test]
    fn verrouilles_gardes() {
        let lib = library(2000, 19);
        let g = generate(&lib, &crit(90, 1));
        let locked = vec![(0usize, g.ids[0]), (3, g.ids[3])];
        let r = generate(&lib, &Criteria { locked: locked.clone(), seed: 99, ..crit(90, 1) });
        assert_eq!(r.ids[0], g.ids[0]);
        assert_eq!(r.ids[3], g.ids[3]);
        assert_eq!(alternatives(&lib, &crit(90, 1), &g.ids, 2).len(), 5);
    }

    /// 10 heures sur 50 000 morceaux : moins de 5 secondes (vérifié en version optimisée).
    #[test]
    fn dix_heures_sur_50000_morceaux() {
        let lib = library(50_000, 23);
        let t = std::time::Instant::now();
        let g = generate(&lib, &crit(600, 1));
        let el = t.elapsed();
        eprintln!("10 h sur 50 000 morceaux : {el:?}, {} morceaux", g.ids.len());
        assert!((g.total_ms - g.target_ms).abs() <= 180_000);
        if !cfg!(debug_assertions) {
            assert!(el.as_secs_f64() < 5.0, "{el:?}");
        }
    }
}

#[cfg(test)]
mod ban_tests {
    use super::*;

    #[test]
    fn jamais_de_banni_sur_100_generations() {
        let conn = crate::db::open_in_memory().unwrap();
        conn.execute("INSERT INTO volumes (id, uid, label) VALUES (1, 'v', 'v')", []).unwrap();
        let lib = super::tests::library(800, 31);
        for x in &lib {
            conn.execute(
                "INSERT INTO tracks (id, volume_id, rel_path, file_name, format, title, artists, main_artist, genre, bpm, musical_key, duration_ms, rating, status)
                 VALUES (?1, 1, ?2, ?2, 'mp3', ?3, ?4, ?4, ?5, ?6, ?7, ?8, ?9, 'ok')",
                rusqlite::params![x.id, format!("f{}.mp3", x.id), x.title, x.artists[0], x.genre, x.bpm, x.key, x.duration_ms, x.rating],
            )
            .unwrap();
            conn.execute("INSERT INTO track_artists (track_id, position, name) VALUES (?1, 0, ?2)", rusqlite::params![x.id, x.artists[0]]).unwrap();
        }
        let online: HashSet<i64> = [1].into_iter().collect();
        let ban_artist = lib[0].artists[0].clone();
        let ban_title = lib[1].id;
        let c0 = Criteria { minutes: 60, ban_genres: vec!["Hip-Hop".into()], ban_artists: vec![ban_artist.clone()], ban_titles: vec![ban_title], ban_recent_days: None, ..Default::default() };
        let cands = pool(&conn, &c0, &online).unwrap();
        assert!(!cands.is_empty());
        for seed in 0..100 {
            let g = generate(&cands, &Criteria { seed, ..c0.clone() });
            let by: HashMap<i64, &Cand> = lib.iter().map(|x| (x.id, x)).collect();
            for id in &g.ids {
                let x = by[id];
                assert_ne!(x.genre, "Hip-Hop");
                assert!(!x.artists.contains(&ban_artist));
                assert_ne!(*id, ban_title);
            }
        }
    }
}

// =====================================================================
// Enregistrement : un set (playlist « set », partagée) et ses versions
// =====================================================================

/// Morceau d'une version, repérable sur un autre ordinateur (artiste et titre).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct VTrack {
    pub id: i64,
    pub a: String,
    pub t: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Version {
    pub label: String,
    pub at: i64,
    pub tracks: Vec<VTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Saved {
    pub criteria: Criteria,
    pub versions: Vec<Version>,
}

fn vtrack(conn: &Connection, id: i64) -> VTrack {
    let (a, t): (String, String) = conn
        .query_row("SELECT coalesce(main_artist, ''), coalesce(title, file_name) FROM tracks WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap_or_default();
    VTrack { id, a, t }
}

/// Retrouve un morceau d'une version : même identifiant ici, sinon même artiste et titre.
fn resolve(conn: &Connection, v: &VTrack) -> Option<i64> {
    let same: Option<(String, String)> = conn
        .query_row("SELECT coalesce(main_artist, ''), coalesce(title, file_name) FROM tracks WHERE id = ?1 AND status != 'quarantined'", [v.id], |r| Ok((r.get(0)?, r.get(1)?)))
        .ok();
    if same.map(|(a, t)| a == v.a && t == v.t).unwrap_or(false) {
        return Some(v.id);
    }
    conn.query_row(
        "SELECT id FROM tracks WHERE main_artist = ?1 COLLATE NOCASE AND title = ?2 COLLATE NOCASE AND status != 'quarantined' LIMIT 1",
        [&v.a, &v.t],
        |r| r.get(0),
    )
    .ok()
}

/// Enregistre (ou met à jour) la set list : un set avec ses morceaux, ses critères et une
/// nouvelle version. Renvoie l'identifiant du set.
pub fn save(conn: &Connection, id: Option<i64>, name: &str, criteria: &Criteria, ids: &[i64], label: &str) -> Result<i64, AppError> {
    let pid = match id {
        Some(p) => {
            conn.execute("UPDATE playlists SET name = ?2 WHERE id = ?1", rusqlite::params![p, name.trim()])?;
            conn.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [p])?;
            p
        }
        None => crate::playlists::create_set(conn, name)?,
    };
    crate::playlists::add_tracks(conn, pid, ids)?;
    let mut saved = load(conn, pid)?.unwrap_or_default();
    saved.criteria = criteria.clone();
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    saved.versions.push(Version { label: if label.trim().is_empty() { format!("v{}", saved.versions.len() + 1) } else { label.trim().to_string() }, at, tracks: ids.iter().map(|&i| vtrack(conn, i)).collect() });
    // Rangé dans la colonne « rules » du set (inutilisée pour un set) : partagé avec la playlist.
    conn.execute(
        "UPDATE playlists SET rules = ?2, updated_at = unixepoch() WHERE id = ?1",
        rusqlite::params![pid, serde_json::to_string(&serde_json::json!({ "setlist": saved })).unwrap_or_default()],
    )?;
    Ok(pid)
}

/// Critères et versions d'un set généré (identifiants retrouvés sur cet ordinateur).
pub fn load(conn: &Connection, id: i64) -> Result<Option<Saved>, AppError> {
    let rules: Option<String> = conn.query_row("SELECT rules FROM playlists WHERE id = ?1 AND kind = 'set'", [id], |r| r.get(0)).ok().flatten();
    let Some(v) = rules.and_then(|r| serde_json::from_str::<serde_json::Value>(&r).ok()) else { return Ok(None) };
    let Some(s) = v.get("setlist").and_then(|s| serde_json::from_value::<Saved>(s.clone()).ok()) else { return Ok(None) };
    let mut s = s;
    for ver in &mut s.versions {
        for t in &mut ver.tracks {
            if let Some(local) = resolve(conn, t) {
                t.id = local;
            } else {
                t.id = 0;
            }
        }
    }
    Ok(Some(s))
}

#[cfg(test)]
mod save_tests {
    use super::*;

    #[test]
    fn versions_gardees() {
        let conn = crate::db::open_in_memory().unwrap();
        conn.execute("INSERT INTO volumes (id, uid, label) VALUES (1, 'v', 'v')", []).unwrap();
        for i in 1..=4 {
            conn.execute("INSERT INTO tracks (id, volume_id, rel_path, file_name, format, title, main_artist) VALUES (?1, 1, ?2, ?2, 'mp3', ?3, 'A')", rusqlite::params![i, format!("f{i}"), format!("T{i}")]).unwrap();
        }
        let c = Criteria { minutes: 30, ..Default::default() };
        let id = save(&conn, None, "Soirée", &c, &[1, 2, 3], "").unwrap();
        save(&conn, Some(id), "Soirée", &c, &[3, 2, 4], "").unwrap();
        let s = load(&conn, id).unwrap().unwrap();
        assert_eq!(s.versions.len(), 2);
        assert_eq!(s.versions[0].label, "v1");
        assert_eq!(s.versions[1].tracks.iter().map(|t| t.id).collect::<Vec<_>>(), [3, 2, 4]);
        let p = crate::playlists::get(&conn, id).unwrap();
        assert_eq!(crate::playlists::track_ids(&conn, &p).unwrap(), [3, 2, 4]);
    }
}
