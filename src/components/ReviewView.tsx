import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useAction } from "../core/keys";
import { useTranslation } from "react-i18next";
import { Check, CheckCheck, Globe, ImagePlus, ImageOff, PenLine, Pause, Play, RotateCcw, Search, X } from "lucide-react";
import { watchPreview } from "../core/watch";
import { EMPTY_QUEUE, mergeQueue, type Queue } from "../core/reviewQueue";
import { genreNearest, genresList } from "../core/genres";
import {
  ONLINE_FIELDS,
  onlineAccept,
  onlineCoverFetch,
  onlineCoverPreviews,
  onlineManualSearch,
  sortCovers,
  withoutRepeatedCovers,
  onlineReject,
  onlineUnreject,
  onlineAcceptMany,
  onlineResults,
  onEventOnline,
  type Candidate,
  type CoverPreview,
  type ResultRow,
} from "../core/online";
import type { CoverData, EditReport } from "../core/edit";
import { coverPrepare, imageData, pickImage } from "../core/edit";
import type { TagValues } from "../core/rename";
import { splitArtists } from "../core/artists";
import { CropEditor } from "./CropEditor";
import { Modal } from "./Modal";

type Current = TagValues & { rating?: number };

function show(v: unknown): string {
  if (Array.isArray(v)) return v.join(", ");
  return v == null ? "" : String(v);
}

function value(c: Candidate | Current, f: string): unknown {
  return (c as unknown as Record<string, unknown>)[f];
}

/** Champs cochés par défaut : ceux que le candidat change. */
export function defaultFields(current: Current, c: Candidate): string[] {
  return ONLINE_FIELDS.filter((f) => {
    const n = show(value(c, f));
    return n !== "" && n !== show(value(current, f));
  });
}

/** « Saisie manuelle » : proposition qui part des informations actuelles du fichier, toujours
 * offerte en dernier (et seule quand la recherche n'a rien trouvé). Tout se tape à la main. */
export function manualCandidate(cur: Current): Candidate {
  return {
    source: "manual", id: "manual", title: cur.title, version: cur.version, artists: [...cur.artists], album: cur.album,
    year: cur.year, genre: cur.genre, bpm: cur.bpm, key: cur.key, label: null, isrc: null, durationMs: null, releaseId: null,
    covers: [], fingerprintScore: null, confirmedBy: [], score: 0, scoreDetail: [],
  };
}

/** Image choisie sur l'ordinateur, présentée comme une pochette proposée (source « local »). */
async function pickLocalCover(title: string): Promise<CoverPreview | null> {
  const path = await pickImage(title);
  if (!path) return null;
  const preview = await imageData(path);
  const size = await new Promise<{ w: number; h: number }>((resolve) => {
    const img = new Image();
    img.onload = () => resolve({ w: img.naturalWidth, h: img.naturalHeight });
    img.onerror = () => resolve({ w: 0, h: 0 });
    img.src = preview;
  });
  return { url: path, source: "local", width: size.w, height: size.h, preview };
}

/** Valeur proposée affichée / modifiable d'un champ (texte). */
function proposedText(c: Candidate, f: string, edits: Record<string, string>): string {
  return f in edits ? edits[f] : show(value(c, f));
}

/** Candidat avec les corrections faites à la main (ce qui sera écrit). */
export function editedCandidate(c: Candidate, edits: Record<string, string>): Candidate {
  const out: Candidate = { ...c };
  const rec = out as unknown as Record<string, unknown>;
  for (const [f, raw] of Object.entries(edits)) {
    const v = raw.trim();
    if (f === "artists") rec[f] = splitArtists(v);
    else if (f === "year") rec[f] = /^\d{4}$/.test(v) ? Number(v) : null;
    else if (f === "bpm") rec[f] = Number.isFinite(Number(v.replace(",", "."))) && v ? Number(v.replace(",", ".")) : null;
    else rec[f] = v || null;
  }
  return out;
}

/** Liste des genres (Réglages › Genres), rechargée quand elle change. */
function useGenreCatalog(): string[] {
  const [list, setList] = useState<string[]>([]);
  useEffect(() => {
    const load = () => void genresList().then((g) => setList(g.map((x) => x.name))).catch(() => {});
    load();
    window.addEventListener("genres:changed", load);
    return () => window.removeEventListener("genres:changed", load);
  }, []);
  return list;
}

/** Comparaison champ par champ, choix du candidat et de la pochette. */
export function CandidateCompare(p: {
  edits: Record<string, string>;
  onEdit: (f: string, v: string) => void;
  current: Current;
  candidates: Candidate[];
  chosen: number;
  onChoose: (i: number) => void;
  fields: string[];
  onFields: (f: string[]) => void;
  hasCover: boolean;
  cover: CoverPreview | "none" | null;
  onCover: (c: CoverPreview | "none") => void;
  previews: CoverPreview[];
  loadingCovers: boolean;
}) {
  const { t } = useTranslation();
  const c = p.candidates[p.chosen];
  const catalog = useGenreCatalog();
  return (
    <div className="compare">
      <div className="candidates" role="listbox" aria-label={t("review.candidates")}>
        {p.candidates.map((cand, i) => cand.source === "manual" ? (
          <button key="manual" role="option" aria-selected={i === p.chosen} className={`candidate candidate-manual ${i === p.chosen ? "on" : ""}`} onClick={() => p.onChoose(i)}>
            <span className="cand-num tabular">{i + 1}</span>
            <span className="cand-main">
              <strong><PenLine size={14} aria-hidden /> {t("review.manualEntry")}</strong>
              <span className="cand-sub muted small">{t("review.manualEntryHint")}</span>
            </span>
          </button>
        ) : (
          <button key={`${cand.source}-${cand.id}-${i}`} role="option" aria-selected={i === p.chosen} className={`candidate ${i === p.chosen ? "on" : ""}`} onClick={() => p.onChoose(i)}>
            <span className="cand-num tabular">{i + 1}</span>
            <span className="cand-main">
              <strong>{cand.artists[0] ?? "?"} – {cand.title ?? "?"}</strong>
              {cand.version && <span className="muted"> ({cand.version})</span>}
              <span className="cand-sub muted small">
                {[cand.album, cand.year, t(`sources.${cand.source}`)].filter(Boolean).join(" · ")}
              </span>
              <span className="cand-sub muted small">{cand.scoreDetail.join(" · ")}</span>
            </span>
            <span className={`score-badge ${cand.score >= 90 ? "high" : cand.score >= 60 ? "mid" : "low"}`}>{cand.score}</span>
          </button>
        ))}
      </div>
      {c && (
        <table className="field-compare">
          <thead>
            <tr>
              <th />
              <th>{t("review.field")}</th>
              <th>{t("review.current")}</th>
              <th>{t("review.proposed")}</th>
            </tr>
          </thead>
          <tbody>
            {ONLINE_FIELDS.map((f) => {
              const cur = show(value(p.current, f));
              const prop = proposedText(c, f, p.edits);
              const original = show(value(c, f));
              const differs = prop !== "" && prop !== cur;
              const checked = p.fields.includes(f);
              return (
                <tr key={f} className={differs ? "differs" : ""}>
                  <td>
                    <input
                      type="checkbox"
                      checked={checked}
                      disabled={prop.trim() === ""}
                      aria-label={t(`fields.${f}`)}
                      onChange={(e) => p.onFields(e.target.checked ? [...p.fields, f] : p.fields.filter((x) => x !== f))}
                    />
                  </td>
                  <td className="muted">{t(`fields.${f}`)}</td>
                  <td className={checked && differs ? "struck" : ""}>{cur || "—"}</td>
                  <td className={differs ? "proposed" : "muted"}>
                    {f === "genre" ? (
                      <select
                        className="review-edit"
                        aria-label={t("review.editField", { field: t(`fields.${f}`) })}
                        value={catalog.includes(prop) ? prop : ""}
                        onChange={(e) => p.onEdit(f, e.target.value)}
                      >
                        <option value="">{catalog.length ? t("genres.none") : t("genres.emptyCatalogShort")}</option>
                        {catalog.map((g) => (
                          <option key={g} value={g}>{g}</option>
                        ))}
                      </select>
                    ) : (
                      <input
                        className="review-edit"
                        aria-label={t("review.editField", { field: t(`fields.${f}`) })}
                        value={prop}
                        inputMode={f === "year" || f === "bpm" ? "decimal" : undefined}
                        placeholder={f === "key" ? t("review.keyPlaceholder") : f === "artists" ? t("review.artistsPlaceholder") : "—"}
                        onChange={(e) => p.onEdit(f, e.target.value)}
                      />
                    )}
                    {f === "genre" && original && original !== prop && (
                      <span className="muted small review-orig">{t("review.genreFrom", { genre: original })}</span>
                    )}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
      <div className="cover-grid-title small muted">
        {t("review.covers")}
        {p.loadingCovers && ` · ${t("review.loadingCovers")}`}
      </div>
      <div className="cover-grid">
        <button className={`cover-choice ${p.cover === "none" ? "on" : ""}`} onClick={() => p.onCover("none")}>
          <span className="cover-none"><ImageOff size={24} aria-hidden /></span>
          <span className="small">{p.hasCover ? t("review.keepCover") : t("review.noCover")}</span>
        </button>
        {p.cover && p.cover !== "none" && p.cover.source === "local" && (
          <button className="cover-choice on" onClick={() => {}}>
            <img src={p.cover.preview} alt="" />
            <span className="small tabular">{p.cover.width} × {p.cover.height}</span>
            <span className="small muted">{t("review.localCover")}</span>
          </button>
        )}
        <button
          className="cover-choice cover-pick"
          onClick={() => void pickLocalCover(t("review.pickCover")).then((c) => c && p.onCover(c)).catch(() => {})}
          title={t("review.pickCoverHint")}
        >
          <span className="cover-none"><ImagePlus size={24} aria-hidden /></span>
          <span className="small">{t("review.pickCover")}</span>
        </button>
        {p.previews.map((pv) => (
          <button key={pv.url} className={`cover-choice ${p.cover !== "none" && p.cover?.url === pv.url ? "on" : ""}`} onClick={() => p.onCover(pv)}>
            <img src={pv.preview} alt="" />
            <span className="small tabular">
              {pv.width} × {pv.height}
              {pv.width < 500 ? ` · ${t("review.small")}` : ""}
            </span>
            <span className="small muted">{t(`sources.${pv.source}`)}</span>
          </button>
        ))}
      </div>
    </div>
  );
}

/** État partagé d'une comparaison : candidat, champs cochés, pochettes, recadrage. */
function useCompareState(current: Current | null, list: Candidate[], hasCover: boolean, key: string) {
  // Même liste tant que son contenu ne change pas : un rafraîchissement de l'écran n'efface plus
  // les corrections tapées à la main et ne relance rien (0.9.43).
  const listRef = useRef(list);
  if (listRef.current !== list && JSON.stringify(listRef.current) !== JSON.stringify(list)) listRef.current = list;
  const candidates = listRef.current;
  const [chosen, setChosen] = useState(0);
  const [fields, setFields] = useState<string[]>([]);
  const [previews, setPreviews] = useState<CoverPreview[]>([]);
  const [loadingCovers, setLoadingCovers] = useState(false);
  const [cover, setCover] = useState<CoverPreview | "none" | null>(null);
  const [edits, setEdits] = useState<Record<string, string>>({});

  useEffect(() => {
    setChosen(0);
    setPreviews([]);
    setCover(null);
  }, [key]);

  // Corrections à la main : propres au résultat choisi. Le genre proposé est ramené au plus
  // proche de la liste des genres (Réglages › Genres) ; aucun proche : vide.
  useEffect(() => {
    setEdits({});
    const g = candidates[chosen]?.genre;
    if (!g) return;
    let stale = false;
    void genreNearest(g).then((n) => !stale && setEdits((e) => ("genre" in e ? e : { ...e, genre: n ?? "" }))).catch(() => {});
    return () => {
      stale = true;
    };
  }, [key, candidates, chosen]);
  const edit = (f: string, v: string) => {
    setEdits((e) => ({ ...e, [f]: v }));
    // Une correction coche le champ ; un champ vidé est décoché.
    setFields((fs) => (v.trim() ? (fs.includes(f) ? fs : [...fs, f]) : fs.filter((x) => x !== f)));
  };

  // Champs cochés par défaut : recalculés au changement de proposition seulement (pas à chaque
  // rafraîchissement de l'écran, qui effaçait les choix de l'utilisateur).
  const currentRef = useRef(current);
  currentRef.current = current;
  useEffect(() => {
    const c = candidates[chosen];
    const cur = currentRef.current;
    if (cur && c) setFields(defaultFields(cur, c).filter((f) => f !== "genre"));
  }, [key, candidates, chosen]);
  // Genre coché seulement s'il a un équivalent dans la liste et qu'il change quelque chose.
  useEffect(() => {
    const cur = currentRef.current;
    if (!("genre" in edits) || !cur) return;
    const g = edits.genre.trim();
    setFields((fs) => (g && g !== show(cur.genre) ? (fs.includes("genre") ? fs : [...fs, "genre"]) : fs.filter((x) => x !== "genre")));
  }, [edits]);

  // Pochettes proposées (0.9.43) : redemandées seulement si leurs adresses changent vraiment (un
  // simple rafraîchissement de l'écran relançait tout, et les demandes s'empilaient pendant des
  // minutes). Un résultat à la fois : dès que l'on change de morceau ou que l'on ferme, on s'arrête.
  const candidatesRef = useRef(candidates);
  candidatesRef.current = candidates;
  const coversKey = `${key}|${candidates.slice(0, 5).flatMap((c) => c.covers.map((v) => v.url)).join("|")}`;
  useEffect(() => {
    const list = withoutRepeatedCovers(candidatesRef.current.slice(0, 5));
    if (candidatesRef.current.length === 0) return;
    let stale = false;
    setLoadingCovers(true);
    void (async () => {
      let found: CoverPreview[] = [];
      for (const c of list) {
        const p = await onlineCoverPreviews([c]).catch(() => [] as CoverPreview[]);
        if (stale) return;
        if (p.length) {
          found = sortCovers([...found, ...p]);
          setPreviews(found);
        }
      }
      // Présélection : sans pochette actuelle, la plus grande et la plus carrée.
      setCover((cur) => cur ?? (hasCover || found.length === 0 ? "none" : found[0]));
      setLoadingCovers(false);
    })();
    return () => {
      stale = true;
    };
  }, [coversKey, hasCover]);

  return { chosen, setChosen, fields, setFields, previews, loadingCovers, cover, setCover, edits, edit };
}

/** Pochette choisie : téléchargée et préparée ici, avant l'application (directement si elle est
 * (presque) carrée, sinon passage par l'éditeur). Elle peut venir d'un autre résultat que celui
 * choisi pour les textes : elle est donc toujours transmise prête à écrire, jamais par son adresse
 * seule (le moteur ne la retrouvait pas et l'ignorait sans prévenir). Échec : erreur explicite. */
async function resolveCover(cover: CoverPreview | "none" | null, openCrop: (src: string) => Promise<CoverData | null>): Promise<{ url: string | null; data: CoverData | null } | null> {
  if (!cover || cover === "none") return { url: null, data: null };
  let src: string;
  try {
    src = cover.source === "local" ? cover.preview : await onlineCoverFetch(cover.url, cover.source);
  } catch (e) {
    throw new CoverError(String(e));
  }
  const ratio = Math.min(cover.width, cover.height) / Math.max(cover.width, cover.height, 1);
  if (ratio >= 0.9) {
    try {
      const p = await coverPrepare({ data: src.split(",")[1] });
      return { url: null, data: p.cover };
    } catch (e) {
      throw new CoverError(String(e));
    }
  }
  const data = await openCrop(src);
  return data ? { url: null, data } : null;
}

/** Pochette impossible à télécharger ou à lire : rien n'est appliqué, le message est affiché. */
class CoverError extends Error {}

export function ReviewView({ onDone, onToast, playingId, playing, onPlay, onToggle }: { onDone: (r: EditReport) => void; onToast: (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void; playingId: number | null; playing: boolean; onPlay: (id: number) => void; onToggle: () => void }) {
  const { t, i18n } = useTranslation();
  const [tab, setTab] = useState<"review" | "unidentified" | "auto" | "rejected">("review");
  const [queue, setQueue] = useState<Queue>(EMPTY_QUEUE);
  const rows = queue.rows;
  const [all, setAll] = useState<ResultRow[]>([]);
  const [busy, setBusy] = useState(false);
  const [coverError, setCoverError] = useState<string | null>(null);
  const [manual, setManual] = useState<{ artist: string; title: string } | null>(null);
  const [extra, setExtra] = useState<Record<number, Candidate[]>>({});
  const [crop, setCrop] = useState<{ src: string; resolve: (c: CoverData | null) => void } | null>(null);
  const nf = new Intl.NumberFormat(i18n.language);

  // Le morceau affiché reste à l'écran tant qu'il n'est pas traité, même si d'autres arrivent
  // (0.9.44). Une réponse plus ancienne que la dernière affichée est ignorée.
  const seq = useRef({ asked: 0, shown: 0, tab: "" });
  const load = useCallback(async () => {
    const n = ++seq.current.asked;
    const [list, everything] = await Promise.all([onlineResults(tab), onlineResults("all")]);
    const s = seq.current;
    if (n < s.shown || tab !== tabRef.current) return;
    const sameTab = s.tab === tab;
    s.shown = n;
    s.tab = tab;
    setQueue((q) => mergeQueue(sameTab ? q : EMPTY_QUEUE, list, everything));
    setAll(everything);
  }, [tab]);
  const tabRef = useRef(tab);
  tabRef.current = tab;

  useEffect(() => {
    void load();
    return onEventOnline("online:update", () => void load());
  }, [load]);

  const index = rows.findIndex((r) => r.trackId === queue.selected);
  const row = rows[index] ?? null;
  const select = (i: number) => {
    const target = rows[Math.max(0, Math.min(rows.length - 1, i))];
    if (!target || target.trackId === queue.selected) return;
    setQueue((q) => ({ ...q, selected: target.trackId }));
    // Le morceau quitté avait changé entre-temps : sa version à jour est relue.
    if (queue.held) void load();
  };
  const candidates = useMemo(() => (row ? [...(extra[row.trackId] ?? []), ...row.candidates, manualCandidate(row.current)] : []), [row, extra]);
  const st = useCompareState(row?.current ?? null, candidates, (row?.coverCount ?? 0) > 0, `${row?.trackId}-${candidates.length}`);

  // Extrait de 30 s du résultat choisi (Deezer ou Apple, selon Réglages › Veille), à comparer au fichier.
  const [onlineMsg, setOnlineMsg] = useState<string | null>(null);
  const [onlineBusy, setOnlineBusy] = useState(false);
  useEffect(() => setOnlineMsg(null), [row?.trackId, st.chosen]);
  const listenOnline = async () => {
    const c = candidates[st.chosen];
    if (!row || !c?.title || onlineBusy) return;
    setOnlineBusy(true);
    setOnlineMsg(null);
    try {
      const r = await watchPreview(
        {
          rank: 0, title: c.title, artists: c.artists, version: c.version, label: c.label, releaseDate: null, isrc: c.isrc,
          coverUrl: c.covers[0]?.url ?? null, source: c.source, sourceUrl: null, kind: "track", inLibrary: true, inWishlist: false,
        },
        `review:${row.trackId}:${st.chosen}`,
      );
      setOnlineMsg(r ? t("review.onlinePlaying", { service: r.service === "apple" ? "Apple Music" : "Deezer" }) : t("review.noOnlinePreview"));
    } catch {
      setOnlineMsg(t("review.onlinePreviewOff"));
    } finally {
      setOnlineBusy(false);
    }
  };

  const openCrop = (src: string) => new Promise<CoverData | null>((resolve) => setCrop({ src, resolve }));

  const accept = useCallback(async () => {
    if (!row || busy) return;
    const c = candidates[st.chosen];
    if (!c) return;
    setBusy(true);
    setCoverError(null);
    try {
      const cv = await resolveCover(st.cover, openCrop);
      if (!cv) return;
      onDone(await onlineAccept(row.trackId, editedCandidate(c, st.edits), st.fields, cv.url, cv.data));
      await load();
    } catch (e) {
      setCoverError(e instanceof CoverError ? t("review.coverFailed", { detail: e.message }) : String(e));
    } finally {
      setBusy(false);
    }
  }, [row, busy, candidates, st.chosen, st.cover, st.fields, st.edits, onDone, load]);

  const reject = useCallback(async () => {
    if (!row || busy || row.status === "rejected") return;
    const id = row.trackId;
    const name = row.current.title || row.fileName;
    try {
      await onlineReject(id);
      await load();
      onToast(t("review.rejected", { name }), { label: t("common.undo"), run: () => void onlineUnreject(id).then(load) });
    } catch (e) {
      setCoverError(String(e));
    }
  }, [row, busy, load, onToast, t]);

  /** Onglet « Rejetés » : le morceau revient dans « À valider ». */
  const unreject = async () => {
    if (!row) return;
    const id = row.trackId;
    await onlineUnreject(id);
    setQueue((q) => {
      const i = q.rows.findIndex((r) => r.trackId === id);
      const left = q.rows.filter((r) => r.trackId !== id);
      return { rows: left, selected: left[Math.min(i, left.length - 1)]?.trackId ?? null, held: false };
    });
    await load();
    onToast(t("review.unrejected"));
  };

  // Morceaux de la même sortie (même artiste et même album) : acceptation groupée.
  const sameRelease = row?.releaseGroup ? rows.filter((r) => r.releaseGroup === row.releaseGroup) : [];
  const acceptRelease = async () => {
    setBusy(true);
    setCoverError(null);
    try {
      const items = sameRelease.flatMap((r) => {
        const c = r.candidates[0];
        if (!c) return [];
        const cover = r.coverCount === 0 ? c.covers.find((x) => x.source === "coverartarchive")?.url ?? null : null;
        return [{ trackId: r.trackId, candidate: c, fields: defaultFields(r.current, c), coverUrl: cover }];
      });
      const names = new Map(sameRelease.map((r) => [r.trackId, r.fileName]));
      const res = await onlineAcceptMany(items);
      onDone({ ...res, failures: res.failures.map((f) => ({ ...f, fileName: f.fileName || names.get(f.trackId) || "" })) });
      await load();
    } catch (e) {
      setCoverError(String(e));
    } finally {
      setBusy(false);
    }
  };

  // Raccourcis : Entrée accepte, Échap rejette, flèches changent de morceau, 1 à 9 choisissent un candidat.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      if (crop || manual || (el && (el.tagName === "INPUT" || el.tagName === "TEXTAREA" || el.tagName === "SELECT"))) return;
      // Entrée, Échap et flèches : registre d'actions (ci-dessous). 1 à 9 : choix d'un candidat.
      if (/^[1-9]$/.test(e.key) && !e.ctrlKey && !e.metaKey) {
        const n = Number(e.key) - 1;
        if (n < candidates.length) {
          e.preventDefault();
          e.stopPropagation();
          st.setChosen(n);
        }
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [candidates.length, crop, manual, st]);
  const reviewKeys = !crop && !manual;
  useAction("review.accept", () => void accept(), reviewKeys);
  useAction("review.reject", () => void reject(), reviewKeys);
  useAction("review.next", () => select(index + 1), reviewKeys);
  useAction("review.prev", () => select(index - 1), reviewKeys);

  // Statistiques : taux d'identification sur tout ce qui a été recherché.
  const stats = useMemo(() => {
    const c = { auto: 0, review: 0, unidentified: 0, accepted: 0, total: 0 };
    for (const r of all) {
      if (r.status === "pending") continue;
      c.total++;
      if (r.status === "auto") c.auto++;
      else if (r.status === "review") c.review++;
      else if (r.status === "unidentified" || r.status === "error") c.unidentified++;
      else if (r.status === "accepted") c.accepted++;
    }
    return c;
  }, [all]);

  return (
    <div className="review">
      <div className="review-head">
        <div className="segmented" role="tablist">
          {(["review", "unidentified", "auto", "rejected"] as const).map((k) => (
            <button key={k} role="tab" aria-pressed={tab === k} onClick={() => setTab(k)}>
              {t(`review.tab.${k}`)}
            </button>
          ))}
        </div>
        {stats.total > 0 && (
          <span className="muted small tabular">
            {t("review.stats", {
              total: nf.format(stats.total),
              auto: nf.format(stats.auto),
              review: nf.format(stats.review),
              accepted: nf.format(stats.accepted),
              unidentified: nf.format(stats.unidentified),
              rate: Math.round(((stats.auto + stats.accepted) / stats.total) * 100),
            })}
          </span>
        )}
      </div>
      <details className="review-rule small">
        <summary>{t("review.autoRuleTitle")}</summary>
        <p className="muted">{t("review.autoRule")}</p>
      </details>

      {rows.length === 0 ? (
        <div className="empty">
          <CheckCheck size={40} strokeWidth={1.5} className="empty-icon" aria-hidden />
          <h1>{t(`review.empty.${tab}`)}</h1>
          <p>{t("review.emptyHint")}</p>
        </div>
      ) : (
        <div className="review-body">
          <ul className="review-list" role="listbox" aria-label={t("nav.review")}>
            {rows.map((r, i) => (
              <li key={r.trackId}>
                <button className={`review-item ${i === index ? "on" : ""}`} role="option" aria-selected={i === index} onClick={() => select(i)}>
                  <span className="review-file">{r.current.title ? `${r.current.artists[0] ?? ""} – ${r.current.title}` : r.fileName}</span>
                  <span className={`score-badge ${r.score >= 90 ? "high" : r.score >= 60 ? "mid" : "low"}`}>{r.score}</span>
                </button>
              </li>
            ))}
          </ul>
          {row && (
            <div className="review-detail">
              <div className="review-title">
                <button
                  className="btn btn-small review-play"
                  onClick={() => (playingId === row.trackId ? onToggle() : onPlay(row.trackId))}
                  aria-label={playingId === row.trackId && playing ? t("review.pause") : t("review.listen")}
                  title={playingId === row.trackId && playing ? t("review.pause") : t("review.listen")}
                >
                  {playingId === row.trackId && playing ? <Pause size={14} aria-hidden /> : <Play size={14} aria-hidden />}
                  {playingId === row.trackId && playing ? t("review.pause") : t("review.listen")}
                </button>
                {candidates[st.chosen]?.title && candidates[st.chosen]?.source !== "manual" && (
                  <button className="btn btn-small" onClick={() => void listenOnline()} disabled={onlineBusy} title={t("review.listenOnlineHint")}>
                    <Globe size={14} aria-hidden />
                    {onlineBusy ? t("review.onlineSearching") : t("review.listenOnline")}
                  </button>
                )}
                <strong>{row.fileName}</strong>
                {row.applied.length > 0 && <span className="muted small"> · {t("review.applied", { fields: row.applied.map((f) => t(`fields.${f}`)).join(", ") })}</span>}
              </div>
              {onlineMsg && <p className="muted small" role="status">{onlineMsg}</p>}
              {row.status === "error" && row.detail && (
                <p className="text-error small">{t("review.errorDetail", { detail: row.detail })}</p>
              )}
              {candidates.length === 1 && <p className="muted">{t("review.noCandidate")}</p>}
              {candidates.length > 0 && (
                <CandidateCompare edits={st.edits} onEdit={st.edit} current={row.current} candidates={candidates} chosen={st.chosen} onChoose={st.setChosen} fields={st.fields} onFields={st.setFields} hasCover={row.coverCount > 0} cover={st.cover} onCover={st.setCover} previews={st.previews} loadingCovers={st.loadingCovers} />
              )}
              {coverError && <p className="text-error small" role="alert">{coverError}</p>}
              <div className="review-actions">
                <button className="btn" onClick={() => setManual({ artist: row.current.artists[0] ?? "", title: row.current.title ?? "" })}>
                  <Search size={16} aria-hidden /> {t("review.manual")}
                </button>
                <span style={{ flex: 1 }} />
                {sameRelease.length > 1 && (
                  <button className="btn" disabled={busy} onClick={() => void acceptRelease()}>
                    <CheckCheck size={16} aria-hidden /> {t("review.acceptRelease", { count: sameRelease.length })}
                  </button>
                )}
                {row.status === "rejected" ? (
                  <button className="btn" disabled={busy} onClick={() => void unreject()}>
                    <RotateCcw size={16} aria-hidden /> {t("review.unreject")}
                  </button>
                ) : (
                  <button className="btn" disabled={busy} onClick={() => void reject()} title={t("review.rejectHint")}>
                    <X size={16} aria-hidden /> {t("review.reject")}
                  </button>
                )}
                <button className="btn btn-primary" disabled={busy || candidates.length === 0 || st.fields.length === 0 && st.cover === "none"} onClick={() => void accept()} title={t("review.acceptHint")}>
                  <Check size={16} aria-hidden /> {t("review.accept")}
                </button>
              </div>
            </div>
          )}
        </div>
      )}

      {manual && row && (
        <ManualSearchDialog
          trackId={row.trackId}
          initial={manual}
          onClose={() => setManual(null)}
          onResults={(c) => {
            setExtra((x) => ({ ...x, [row.trackId]: c }));
            setManual(null);
          }}
        />
      )}
      {crop && (
        <CropEditor
          src={crop.src}
          onCancel={() => {
            crop.resolve(null);
            setCrop(null);
          }}
          onConfirm={async (edit) => {
            const data = crop.src.split(",")[1];
            try {
              const p = await coverPrepare({ data }, edit);
              crop.resolve(p.cover);
            } catch {
              crop.resolve(null);
            }
            setCrop(null);
          }}
        />
      )}
    </div>
  );
}

/** Recherche libre (artiste, titre) dans toutes les sources activées. */
export function ManualSearchDialog({ trackId, initial, onClose, onResults }: { trackId: number; initial: { artist: string; title: string }; onClose: () => void; onResults: (c: Candidate[]) => void }) {
  const { t } = useTranslation();
  const [artist, setArtist] = useState(initial.artist);
  const [title, setTitle] = useState(initial.title);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const run = async () => {
    setBusy(true);
    setError(null);
    try {
      const r = await onlineManualSearch(trackId, artist, title);
      if (r.length === 0) setError(t("review.nothingFound"));
      else onResults(r);
    } catch (e) {
      const code = (e as { code?: string })?.code;
      setError(code === "offline" ? t("review.offline") : t("review.searchFailed"));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal
      title={t("review.manual")}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>{t("common.cancel")}</button>
          <button className="btn btn-primary" disabled={busy || (!artist.trim() && !title.trim())} onClick={() => void run()}>
            <Search size={16} aria-hidden /> {t("review.searchButton")}
          </button>
        </>
      }
    >
      <label className="form-label" htmlFor="ms-artist">{t("fields.artists")}</label>
      <input id="ms-artist" className="text-input" style={{ width: "100%" }} value={artist} onChange={(e) => setArtist(e.target.value)} onKeyDown={(e) => e.key === "Enter" && void run()} />
      <label className="form-label" htmlFor="ms-title">{t("fields.title")}</label>
      <input id="ms-title" className="text-input" style={{ width: "100%" }} value={title} onChange={(e) => setTitle(e.target.value)} onKeyDown={(e) => e.key === "Enter" && void run()} />
      {error && <p className="text-error small">{error}</p>}
    </Modal>
  );
}

/** Recherche manuelle depuis le panneau de détail : résultats comparés et appliqués d'un clic. */
export function ManualSearchPanel({ trackId, current, hasCover, onClose, onDone }: { trackId: number; current: Current; hasCover: boolean; onClose: () => void; onDone: (r: EditReport) => void }) {
  const { t } = useTranslation();
  const [candidates, setCandidates] = useState<Candidate[] | null>(null);
  const [crop, setCrop] = useState<{ src: string; resolve: (c: CoverData | null) => void } | null>(null);
  const withManual = useMemo(() => (candidates ? [...candidates, manualCandidate(current)] : []), [candidates, current]);
  const st = useCompareState(current, withManual, hasCover, `${trackId}-${candidates?.length ?? 0}`);
  const [busy, setBusy] = useState(false);
  const [coverError, setCoverError] = useState<string | null>(null);
  if (!candidates) {
    return <ManualSearchDialog trackId={trackId} initial={{ artist: current.artists[0] ?? "", title: current.title ?? "" }} onClose={onClose} onResults={setCandidates} />;
  }
  return (
    <>
      <Modal
        title={t("review.manualResults")}
        onClose={onClose}
        wide
        footer={
          <>
            <button className="btn" onClick={() => setCandidates(null)}>{t("review.searchAgain")}</button>
            <span style={{ flex: 1 }} />
            <button className="btn" onClick={onClose}>{t("common.cancel")}</button>
            <button
              className="btn btn-primary"
              disabled={busy}
              onClick={async () => {
                setBusy(true);
                setCoverError(null);
                try {
                  const cv = await resolveCover(st.cover, (src) => new Promise((resolve) => setCrop({ src, resolve })));
                  if (!cv) return;
                  onDone(await onlineAccept(trackId, editedCandidate(withManual[st.chosen], st.edits), st.fields, cv.url, cv.data));
                  onClose();
                } catch (e) {
                  setCoverError(e instanceof CoverError ? t("review.coverFailed", { detail: e.message }) : String(e));
                } finally {
                  setBusy(false);
                }
              }}
            >
              <Check size={16} aria-hidden /> {t("review.apply")}
            </button>
          </>
        }
      >
        {candidates.length === 0 && <p className="muted">{t("review.noCandidate")}</p>}
        <CandidateCompare edits={st.edits} onEdit={st.edit} current={current} candidates={withManual} chosen={st.chosen} onChoose={st.setChosen} fields={st.fields} onFields={st.setFields} hasCover={hasCover} cover={st.cover} onCover={st.setCover} previews={st.previews} loadingCovers={st.loadingCovers} />
        {coverError && <p className="text-error small" role="alert">{coverError}</p>}
      </Modal>
      {crop && (
        <CropEditor
          src={crop.src}
          onCancel={() => {
            crop.resolve(null);
            setCrop(null);
          }}
          onConfirm={async (edit) => {
            try {
              const p = await coverPrepare({ data: crop.src.split(",")[1] }, edit);
              crop.resolve(p.cover);
            } catch {
              crop.resolve(null);
            }
            setCrop(null);
          }}
        />
      )}
    </>
  );
}
