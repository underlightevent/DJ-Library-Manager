import { useEffect, useState, type ReactNode } from "react";
import type { TFunction } from "i18next";
import { AlertTriangle, GlobeCheck, Lock, Unplug } from "lucide-react";
import type { TrackRow } from "../../core/library";
import { formatBpm, formatDuration, formatKey, formatQuality, isLowBitrate } from "../../core/format";
import { trackCover } from "../../core/edit";

/** Vignettes déjà chargées (mémoire de la session, pour un défilement fluide). */
const thumbs = new Map<string, string | null>();

/**
 * File d'attente des vignettes (0.9.42) : quelques-unes à la fois, les dernières demandées
 * d'abord (celles de l'écran affiché), et une ligne qui a déjà défilé hors de l'écran est
 * retirée de la file. Pendant un défilement rapide, les titres arrivent donc sans attendre
 * les pochettes.
 */
const THUMB_DELAY_MS = 120;
const THUMB_PARALLEL = 3;
const thumbQueue: { id: number; key: string; done: (c: string | null) => void }[] = [];
let thumbRunning = 0;
function pumpThumbs() {
  while (thumbRunning < THUMB_PARALLEL && thumbQueue.length) {
    const job = thumbQueue.pop()!;
    thumbRunning++;
    void trackCover(job.id, 112)
      .catch(() => null)
      .then((c) => {
        thumbs.set(job.key, c);
        job.done(c);
      })
      .finally(() => {
        thumbRunning--;
        pumpThumbs();
      });
  }
}

/** Vignette de la pochette, chargée seulement quand la ligne reste affichée un instant. */
function CoverThumb({ row }: { row: TrackRow }) {
  const key = `${row.id}-${row.size}`;
  const [src, setSrc] = useState<string | null | undefined>(thumbs.get(key));
  useEffect(() => {
    setSrc(thumbs.get(key));
    if (row.coverCount === 0 || thumbs.has(key)) return;
    let alive = true;
    const job = { id: row.id, key, done: (c: string | null) => alive && setSrc(c) };
    const timer = window.setTimeout(() => {
      thumbQueue.push(job);
      pumpThumbs();
    }, THUMB_DELAY_MS);
    return () => {
      alive = false;
      window.clearTimeout(timer);
      const i = thumbQueue.indexOf(job);
      if (i >= 0) thumbQueue.splice(i, 1);
    };
  }, [key, row.id, row.coverCount]);
  return src ? <img className="cover-thumb" src={src} alt="" /> : <span className="cover-thumb empty" />;
}

const TAG_BG: Record<string, string> = {
  gray: "#78716c", red: "#dc2626", orange: "#ea580c", yellow: "#ca8a04", green: "#16a34a", teal: "#0d9488", blue: "#2563eb", purple: "#9333ea", pink: "#db2777",
};

export function TagChips({ tags }: { tags: { id: number; name: string; color: string }[] }) {
  return (
    <span className="tag-chips">
      {tags.map((g) => (
        <span key={g.id} className="tag-chip" style={{ borderColor: TAG_BG[g.color] ?? TAG_BG.gray, color: TAG_BG[g.color] ?? TAG_BG.gray }}>
          {g.name}
        </span>
      ))}
    </span>
  );
}

export function tagColor(c: string): string {
  return TAG_BG[c] ?? TAG_BG.gray;
}

export interface ColumnDef {
  id: string;
  /** Champ de tri côté cœur (absent : colonne non triable). */
  sortField?: string;
  width: number;
  minWidth?: number;
  align?: "left" | "right" | "center";
  defaultVisible: boolean;
  render: (row: TrackRow, ctx: RenderCtx) => ReactNode;
}

export interface RenderCtx {
  t: TFunction;
  locale: string;
  keyNotation: "camelot" | "musical";
}

/** Étoiles en caractères (bien plus léger que des icônes pour des milliers de lignes). */
export function Stars({ value }: { value: number }) {
  return (
    <span className="stars-text" aria-label={`${value}/5`}>
      <span className="on">{"★".repeat(value)}</span>
      <span className="off">{"★".repeat(5 - value)}</span>
    </span>
  );
}

function Badges({ row, ctx }: { row: TrackRow; ctx: RenderCtx }) {
  const { t } = ctx;
  const out: ReactNode[] = [];
  if (!row.online) out.push(<span key="off" className="badge" title={t("badges.offline", { disk: row.volumeLabel })}><Unplug size={12} aria-hidden />{t("badges.offlineShort")}</span>);
  if (row.status === "missing") out.push(<span key="m" className="badge badge-error" title={t("badges.missing")}>{t("badges.missingShort")}</span>);
  if (row.status === "cloud") out.push(<span key="c" className="badge" title={t("badges.cloud")}>{t("badges.cloudShort")}</span>);
  if (row.status === "unreadable") out.push(<span key="u" className="badge badge-error" title={row.error ?? t("badges.unreadable")}><AlertTriangle size={12} aria-hidden />{t("badges.unreadableShort")}</span>);
  if (row.locked.length > 0) out.push(<span key="l" className="badge" title={t("badges.locked", { fields: row.locked.map((f) => t(`fields.${f}`, { defaultValue: f })).join(", ") })}><Lock size={12} aria-hidden /></span>);
  if (row.inRekordbox) out.push(<span key="rb" className="badge badge-rekordbox" title={row.reload ? t("rekordbox.badgeReload") : t("rekordbox.badge")}>RB{row.reload ? " ↻" : ""}</span>);
  if (row.format === "wav") out.push(<span key="w" className="badge badge-info" title={t("badges.wav")}>WAV</span>);
  if (row.wavDesync) out.push(<span key="d" className="badge badge-warning" title={t("badges.desync")}>{t("badges.desyncShort")}</span>);
  return <span className="badges">{out}</span>;
}

export const COLUMNS: ColumnDef[] = [
  {
    id: "cover",
    width: 48,
    minWidth: 36,
    align: "center",
    defaultVisible: true,
    // Image de la pochette (chargée quand la ligne est affichée) ; point orange si aucune.
    render: (r, { t }) =>
      r.coverCount > 0 ? <CoverThumb row={r} /> : <span className="cover-dot missing" title={t("badges.noCover")} aria-label={t("badges.noCover")} />,
  },
  {
    id: "onlineDone",
    sortField: "onlineDone",
    width: 76,
    align: "center",
    defaultVisible: true,
    // Complété par la recherche en ligne et validé ; un tiret sinon.
    render: (r, { t }) =>
      r.onlineDone ? (
        <span className="done-mark" role="img" title={t("badges.onlineDone")} aria-label={t("badges.onlineDoneShort")}><GlobeCheck size={15} aria-hidden /></span>
      ) : (
        <span className="muted" title={t("badges.onlineTodo")}>–</span>
      ),
  },
  { id: "rating", sortField: "rating", width: 84, defaultVisible: true, render: (r) => <Stars value={r.rating} /> },
  { id: "mainArtist", sortField: "mainArtist", width: 180, defaultVisible: true, render: (r) => r.mainArtist ?? "" },
  { id: "title", sortField: "title", width: 240, defaultVisible: true, render: (r) => r.title ?? r.fileName },
  { id: "version", sortField: "version", width: 140, defaultVisible: true, render: (r) => r.version ?? "" },
  { id: "artists", sortField: "artists", width: 200, defaultVisible: false, render: (r) => r.artists.join(", ") },
  { id: "latin", sortField: "latin", width: 220, defaultVisible: false, render: (r) => <span className="muted">{r.latin ?? ""}</span> },
  { id: "album", sortField: "album", width: 180, defaultVisible: true, render: (r) => r.album ?? "" },
  { id: "year", sortField: "year", width: 60, align: "right", defaultVisible: true, render: (r) => r.year ?? "" },
  { id: "genre", sortField: "genre", width: 120, defaultVisible: true, render: (r) => r.genre ?? "" },
  { id: "bpm", sortField: "bpm", width: 56, align: "right", defaultVisible: true, render: (r, c) => formatBpm(r.bpm, c.locale) },
  { id: "key", sortField: "key", width: 56, defaultVisible: true, render: (r, c) => formatKey(r.key, c.keyNotation) },
  { id: "format", sortField: "format", width: 64, defaultVisible: false, render: (r) => r.format.toUpperCase() },
  {
    id: "quality",
    sortField: "quality",
    width: 96,
    defaultVisible: true,
    render: (r, c) => (
      <span className={isLowBitrate(r) ? "text-warning" : undefined} title={isLowBitrate(r) ? c.t("badges.lowBitrate") : undefined}>
        {formatQuality(r, c.locale)}
      </span>
    ),
  },
  { id: "duration", sortField: "duration", width: 64, align: "right", defaultVisible: true, render: (r) => formatDuration(r.durationMs) },
  { id: "fileName", sortField: "fileName", width: 260, defaultVisible: false, render: (r) => r.fileName },
  { id: "userTags", width: 160, defaultVisible: false, render: (r) => <TagChips tags={r.userTags} /> },
  { id: "plays", sortField: "plays", width: 64, align: "right", defaultVisible: false, render: (r) => (r.playCount ? r.playCount : "") },
  { id: "lastPlayed", sortField: "lastPlayed", width: 96, defaultVisible: false, render: (r, c) => (r.lastPlayed ? new Date(r.lastPlayed).toLocaleDateString(c.locale) : "") },
  { id: "energy", sortField: "energy", width: 60, align: "right", defaultVisible: false, render: (r) => r.energy ?? "" },
  {
    id: "lufs",
    sortField: "lufs",
    width: 72,
    align: "right",
    defaultVisible: false,
    render: (r, c) =>
      r.lufs == null ? "" : (
        <span className={r.lufs > -5 || r.lufs < -14 ? "text-warning" : undefined} title={c.t("columns.lufsHint")}>
          {r.lufs.toLocaleString(c.locale, { maximumFractionDigits: 1 })}
        </span>
      ),
  },
  { id: "status", width: 140, defaultVisible: true, render: (r, c) => <Badges row={r} ctx={c} /> },
];

export interface ColumnState {
  id: string;
  width: number;
  visible: boolean;
}

const STORAGE_KEY = "table.columns.v1";

export function loadColumnState(key = STORAGE_KEY): ColumnState[] {
  const defaults = COLUMNS.map((c) => ({ id: c.id, width: c.width, visible: c.defaultVisible }));
  try {
    const raw = localStorage.getItem(key) ?? (key !== STORAGE_KEY ? localStorage.getItem(STORAGE_KEY) : null);
    if (!raw) return defaults;
    const saved = JSON.parse(raw) as ColumnState[];
    // La colonne « Vignette » (0.7.0) est fusionnée dans « Pochette », assez large pour l'image.
    const known = saved.filter((s) => COLUMNS.some((c) => c.id === s.id)).map((s) => (s.id === "cover" && s.width < 44 ? { ...s, width: 44 } : s));
    // Colonnes ajoutées dans une version plus récente : à leur place habituelle, après leur voisine
    // (à la fin du tableau, elles seraient souvent hors de l'écran).
    defaults.forEach((d, i) => {
      if (known.some((k) => k.id === d.id)) return;
      const before = i > 0 ? known.findIndex((k) => k.id === defaults[i - 1].id) : -1;
      known.splice(before + 1, 0, d);
    });
    return known;
  } catch {
    return defaults;
  }
}

export function saveColumnState(state: ColumnState[], key = STORAGE_KEY) {
  try {
    localStorage.setItem(key, JSON.stringify(state));
  } catch {
    /* simple confort */
  }
}
