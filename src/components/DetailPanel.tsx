import { useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { ClipboardPaste, Disc3, Globe, ImagePlus, Info, Lock, LockOpen, Scissors, Sparkles, Star, Trash2, Users, X } from "lucide-react";
import { LYRICS_LANGS, langName, lyricsGet, lyricsSearch, structureGet, structureRun, type Lyrics, type Structure } from "../core/prep";
import { SectionsBar } from "./PrepDialogs";
import { LanguagesLine } from "./LanguagesEdit";
import { HelpTip } from "./HelpUi";
import { studioTransitions, type TransitionInfo } from "../core/studio";
import { onEvent, trackSetLatin, type TrackRow } from "../core/library";
import type { Changes, EditableField } from "../core/edit";
import { trackCover } from "../core/edit";
import { formatBpm, formatDuration, formatKey, formatQuality, formatSize } from "../core/format";
import { startDrag, useDropTarget } from "../core/dnd";
import { TagChips } from "./table/columns";
import { qualityAnalyze, qualityInfo, qualitySpectrogram, qualityText, type QualityInfo } from "../core/quality";
import { Modal } from "./Modal";

/** Contrôle qualité d'un morceau : verdict, explication, spectrogramme à la demande. */
function QualityLine({ row, revision }: { row: TrackRow; revision: number }) {
  const { t } = useTranslation();
  const [q, setQ] = useState<QualityInfo | null | undefined>(undefined);
  const [image, setImage] = useState<string | null | "loading">(null);
  const [analyzing, setAnalyzing] = useState(false);
  // Relu quand la bibliothèque change (fin de l'analyse lancée ici ou ailleurs), sans clignoter.
  const [tick, setTick] = useState(0);
  useEffect(() => onEvent("library:changed", () => setTick((n) => n + 1)), []);
  useEffect(() => {
    setQ(undefined);
    setAnalyzing(false);
  }, [row.id]);
  useEffect(() => {
    let alive = true;
    void qualityInfo(row.id)
      .then((r) => {
        if (!alive) return;
        setQ(r);
        if (r) setAnalyzing(false);
      })
      .catch(() => alive && setQ(null));
    return () => {
      alive = false;
    };
  }, [row.id, revision, tick]);
  const analyze = async () => {
    setAnalyzing(true);
    try {
      await qualityAnalyze([row.id]);
      // Filet de sécurité : si l'analyse échoue, le bouton redevient utilisable.
      window.setTimeout(() => setAnalyzing(false), 60_000);
    } catch {
      setAnalyzing(false);
    }
  };
  const open = async () => {
    setImage("loading");
    try {
      setImage((await qualitySpectrogram(row.id)) ?? null);
    } catch {
      setImage(null);
    }
  };
  if (q === undefined) return null;
  return (
    <div className="quality-line">
      {q ? (
        <span className={q.verdict === "ok" ? "" : q.verdict === "suspect" ? "text-warning" : "text-error"}>
          {t(`quality.verdict.${q.verdict}`)} — {qualityText(q, t)}
        </span>
      ) : (
        <span className="muted">{analyzing ? t("quality.analyzingOne") : t("quality.notAnalyzed")}</span>
      )}
      <span className="quality-actions">
        {!q && row.online && (
          <button className="btn btn-small" disabled={analyzing} onClick={() => void analyze()}>{t("quality.analyzeOne")}</button>
        )}
        {row.online && (
          <button className="btn btn-small" onClick={() => void open()}>{t("quality.spectrogram")}</button>
        )}
      </span>
      {image && (
        <Modal title={t("quality.spectrogramTitle", { name: row.fileName })} onClose={() => setImage(null)} wide>
          {image === "loading" ? (
            <p className="muted">{t("quality.computing")}</p>
          ) : (
            <>
              <div className="spectrogram">
                <img src={image} alt={t("quality.spectrogram")} />
                <div className="spectrogram-axis" aria-hidden>
                  <span>{((row.sampleRate ?? 44100) / 2000).toFixed(0)} kHz</span>
                  <span>{((row.sampleRate ?? 44100) / 4000).toFixed(0)} kHz</span>
                  <span>0</span>
                </div>
              </div>
              <p className="hint small">{t("quality.spectrogramHint")}</p>
              {q && q.cutoffHz != null && <p>{t("quality.cutoff", { khz: (q.cutoffHz / 1000).toFixed(1) })}</p>}
            </>
          )}
        </Modal>
      )}
    </div>
  );
}

interface Props {
  selected: TrackRow[];
  selectionSize: number;
  keyNotation: "camelot" | "musical";
  genres: string[];
  onEdit: (changes: Changes) => void;
  onLock: (field: EditableField, locked: boolean) => void;
  onPickCover: () => void;
  onPasteCover: () => void;
  /** Change à chaque modification du morceau : relance le chargement de la pochette. */
  revision: number;
  /** Nom de fichier que donnerait le modèle de renommage. */
  futureName: string | null;
  /** Recherche manuelle en ligne pour le morceau sélectionné. */
  onManualSearch: () => void;
  /** Outils de préparation (phase 8) pour le morceau sélectionné. */
  onPrepTool: (kind: "similar" | "djedit" | "stems") => void;
  /** Conversion du WAV sélectionné en AIFF (pochette lisible par Rekordbox). */
  onConvert: () => void;
}

/** Structure du morceau (phase 8) : tempo, netteté de la grille, sections, silences. */
function StructureLine({ row }: { row: TrackRow }) {
  const { t, i18n } = useTranslation();
  const [st, setSt] = useState<Structure | null | undefined>(undefined);
  const [tick, setTick] = useState(0);
  const [busy, setBusy] = useState(false);
  useEffect(() => onEvent("library:changed", () => setTick((n) => n + 1)), []);
  useEffect(() => {
    setSt(undefined);
    setBusy(false);
  }, [row.id]);
  useEffect(() => {
    let alive = true;
    void structureGet(row.id)
      .then((s) => {
        if (!alive) return;
        setSt(s);
        if (s) setBusy(false);
      })
      .catch(() => alive && setSt(null));
    return () => {
      alive = false;
    };
  }, [row.id, tick]);
  if (st === undefined) return null;
  const sec = (ms: number) => (ms / 1000).toLocaleString(i18n.language, { maximumFractionDigits: 1 });
  if (!st)
    return (
      <span className="quality-line">
        <span className="muted">{busy ? t("prep.analyzing") : t("prep.notAnalyzed")}</span>
        {row.online && (
          <button className="btn btn-small" disabled={busy} onClick={() => { setBusy(true); void structureRun([row.id]); }}>
            {t("prep.analyze")}
          </button>
        )}
      </span>
    );
  return (
    <div className="structure-line">
      <span className="small">
        {st.bpm.toLocaleString(i18n.language, { maximumFractionDigits: 2 })} BPM · {st.confidence < 0.15 ? <span className="text-warning">{t("prep.gridUncertainShort")}</span> : t("prep.gridOk")}
        {" · "}
        {t("prep.silences", { lead: sec(st.leadSilenceMs), tail: sec(st.tailSilenceMs) })}
      </span>
      <SectionsBar st={st} />
    </div>
  );
}

/** Paroles du morceau (recherche en ligne) : langue, texte à déplier, ou bouton pour chercher. */
function LyricsInfo({ row, label }: { row: TrackRow; label: string }) {
  const { t, i18n } = useTranslation();
  const [l, setL] = useState<Lyrics | null | undefined>(undefined);
  const [tick, setTick] = useState(0);
  const [busy, setBusy] = useState(false);
  useEffect(() => onEvent("library:changed", () => setTick((n) => n + 1)), []);
  useEffect(() => onEvent("lyrics:report", () => setBusy(false)), []);
  useEffect(() => {
    let alive = true;
    void lyricsGet(row.id)
      .then((v) => alive && setL(v))
      .catch(() => alive && setL(null));
    return () => {
      alive = false;
    };
  }, [row.id, tick]);
  if (l === undefined) return null;
  const search = () => {
    setBusy(true);
    void lyricsSearch([row.id], { word: t("prep.lyricsWord"), names: Object.fromEntries(LYRICS_LANGS.map((c) => [c, langName(c, i18n.language)])) });
  };
  const again = (
    <button className="btn btn-small" disabled={busy || !row.online} onClick={search}>
      {busy ? t("prep.working") : l ? t("prep.lyricsAgain") : t("prep.lyricsSearch")}
    </button>
  );
  return (
    <div>
      <dt>{label}</dt>
      <dd>
        {l?.found ? (
          <details className="lyrics-line">
            <summary>
              {l.language ? langName(l.language, i18n.language) : t("prep.lyricsLangUnknown")} <span className="muted small">· {t("prep.lyricsShow")}</span>
            </summary>
            <p className="small">{l.text}</p>
            <p className="hint small">{t("prep.lyricsInComment")}</p>
            {again}
          </details>
        ) : (
          <span className="quality-line">
            <span className="muted small">{!l ? t("prep.lyricsNever") : l.instrumental ? t("prep.lyricsIsInstrumental") : t("prep.lyricsNone")}</span>
            {again}
          </span>
        )}
      </dd>
    </div>
  );
}

/** Nom latin (lot A2) : en gris sous les noms d'origine, avec son origine ; modifiable
 * (une saisie à la main n'est plus jamais remplacée). Jamais écrit dans les tags. */
function LatinLine({ row }: { row: TrackRow }) {
  const { t } = useTranslation();
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState("");
  const nonLatin = /[^\u0000-\u024F\u1E00-\u1EFF\s\p{P}\p{S}\p{N}]/u.test(`${row.title ?? ""}${row.artists.join("")}${row.album ?? ""}`);
  if (!row.latin && !nonLatin && !editing) return null;
  const save = (v: string | null) => {
    setEditing(false);
    void trackSetLatin(row.id, v);
  };
  if (editing) {
    return (
      <div className="latin-line">
        <input
          className="input"
          autoFocus
          value={draft}
          aria-label={t("latin.label")}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") save(draft);
            if (e.key === "Escape") setEditing(false);
          }}
        />
        <button className="btn btn-small" onClick={() => save(draft)}>{t("common.ok")}</button>
        {row.latinSource === "manual" && <button className="btn btn-small" onClick={() => save(null)}>{t("latin.backToAuto")}</button>}
      </div>
    );
  }
  return (
    <div className="latin-line" title={t("latin.hint")}>
      <span className="muted small">{t("latin.label")} : {row.latin ?? "—"}</span>
      <HelpTip id="latin" />
      {row.latinSource && <span className="badge-soft small">{t(`latin.source.${row.latinSource}`)}</span>}
      <button
        className="icon-btn"
        aria-label={t("latin.edit")}
        title={t("latin.edit")}
        onClick={() => {
          setDraft(row.latin ?? "");
          setEditing(true);
        }}
      >
        ✎
      </button>
    </div>
  );
}

/** Transitions du Studio enregistrées avec ce morceau (lot E). */
function TransitionsLine({ row }: { row: TrackRow }) {
  const { t } = useTranslation();
  const [list, setList] = useState<TransitionInfo[]>([]);
  useEffect(() => {
    let alive = true;
    void studioTransitions(row.id).then((l) => alive && setList(l)).catch(() => {});
    return () => {
      alive = false;
    };
  }, [row.id]);
  if (!list.length) return null;
  return (
    <div>
      <dt>{t("studio.savedList")}</dt>
      <dd>
        {list.map((x) => (
          <div key={x.id} className="small">
            <button className="link-btn" onClick={() => window.dispatchEvent(new CustomEvent("studio:open", { detail: x.id }))}>
              {x.aTitle} → {x.bTitle}
            </button>{" "}
            <span className="muted">{"★".repeat(x.rating)}</span>
          </div>
        ))}
      </dd>
    </div>
  );
}

/** Valeur commune à toute la sélection, ou MIXED si elles diffèrent. */
const MIXED = Symbol("mixed");
type Common<T> = T | typeof MIXED;

function common<T>(rows: TrackRow[], get: (r: TrackRow) => T): Common<T> {
  if (rows.length === 0) return MIXED;
  const first = JSON.stringify(get(rows[0]));
  return rows.every((r) => JSON.stringify(get(r)) === first) ? get(rows[0]) : MIXED;
}

function LockButton({ field, rows, onLock }: { field: EditableField; rows: TrackRow[]; onLock: Props["onLock"] }) {
  const { t } = useTranslation();
  const locked = rows.some((r) => r.locked.includes(field));
  const label = locked ? t("detail.unlock") : t("detail.lock");
  return (
    <button className={`lock-btn ${locked ? "on" : ""}`} onClick={() => onLock(field, !locked)} title={label} aria-label={`${label} : ${t(`fields.${field}`)}`} aria-pressed={locked}>
      {locked ? <Lock size={14} aria-hidden /> : <LockOpen size={14} aria-hidden />}
    </button>
  );
}

/** Champ texte : valide à Entrée ou en quittant le champ, Échap annule. */
function TextField(props: {
  field: EditableField;
  value: Common<string | null>;
  rows: TrackRow[];
  onCommit: (v: string | null) => void;
  onLock: Props["onLock"];
  type?: "text" | "number";
  list?: string;
  display?: (v: string) => string;
  inputMode?: "numeric" | "decimal" | "text";
}) {
  const { t } = useTranslation();
  const initial = props.value === MIXED ? "" : props.display ? props.display(props.value ?? "") : (props.value ?? "");
  const [text, setText] = useState(initial);
  const [dirty, setDirty] = useState(false);
  useEffect(() => {
    setText(initial);
    setDirty(false);
  }, [initial]);
  const commit = () => {
    if (!dirty) return;
    setDirty(false);
    if (text.trim() === initial.trim()) return;
    props.onCommit(text.trim() === "" ? null : text.trim());
  };
  const onKey = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      commit();
      (e.target as HTMLInputElement).blur();
    } else if (e.key === "Escape") {
      setText(initial);
      setDirty(false);
      (e.target as HTMLInputElement).blur();
    }
  };
  const id = `f-${props.field}`;
  return (
    <div className="edit-field">
      <label htmlFor={id}>{t(`fields.${props.field}`)}</label>
      <input
        id={id}
        value={text}
        list={props.list}
        inputMode={props.inputMode}
        placeholder={props.value === MIXED ? t("detail.mixed") : ""}
        onChange={(e) => {
          setText(e.target.value);
          setDirty(true);
        }}
        onBlur={commit}
        onKeyDown={onKey}
        spellCheck={false}
      />
      <LockButton field={props.field} rows={props.rows} onLock={props.onLock} />
    </div>
  );
}

/**
 * Genre : choisi dans la liste des Réglages › Genres (pas de saisie libre). Un genre déjà
 * présent dans le fichier mais absent de la liste reste affiché, marqué « hors liste ».
 */
function GenreField(props: { rows: TrackRow[]; value: Common<string | null>; genres: string[]; onCommit: (v: string | null) => void; onLock: Props["onLock"] }) {
  const { t } = useTranslation();
  const current = props.value === MIXED ? MIXED : (props.value ?? "");
  const outside = current !== MIXED && current !== "" && !props.genres.includes(current);
  return (
    <div className="edit-field">
      <label htmlFor="f-genre">{t("fields.genre")}</label>
      <select
        id="f-genre"
        className="genre-select"
        value={current === MIXED ? "\u0000mixed" : current}
        onChange={(e) => {
          const v = e.target.value;
          if (v === "\u0000mixed" || v === current) return;
          props.onCommit(v === "" ? null : v);
        }}
        title={t("genres.pickHint")}
      >
        {current === MIXED && <option value={"\u0000mixed"} disabled>{t("detail.mixed")}</option>}
        <option value="">{t("genres.none")}</option>
        {outside && <option value={current} disabled>{t("genres.outside", { name: current })}</option>}
        {props.genres.map((g) => (
          <option key={g} value={g}>{g}</option>
        ))}
      </select>
      <LockButton field="genre" rows={props.rows} onLock={props.onLock} />
    </div>
  );
}

/** Étiquette d'artiste : glisser pour réordonner, étoile pour en faire l'artiste principal. */
function ArtistTag(p: { name: string; index: number; onMove: (from: number, to: number) => void; onRemove: () => void }) {
  const { t } = useTranslation();
  const ref = useDropTarget<HTMLSpanElement>("artist", (payload) => {
    if (payload.kind === "artist") p.onMove(payload.index, p.index);
  });
  const main = p.index === 0;
  return (
    <span
      ref={ref}
      className={`artist-tag ${main ? "main" : ""}`}
      onMouseDown={(e) => {
        if ((e.target as HTMLElement).closest("button")) return;
        startDrag(e, () => ({ kind: "artist", index: p.index }), () => p.name);
      }}
      title={t("detail.artistDragHint")}
    >
      <button
        className="tag-btn"
        onClick={() => p.onMove(p.index, 0)}
        aria-label={main ? t("detail.mainArtist") : t("detail.makeMain", { name: p.name })}
        title={main ? t("detail.mainArtist") : t("detail.makeMain", { name: p.name })}
      >
        <Star size={11} className={main ? "star on" : "star"} aria-hidden />
      </button>
      {p.name}
      <button className="tag-btn" onClick={p.onRemove} aria-label={t("detail.removeArtist", { name: p.name })}>
        <X size={11} aria-hidden />
      </button>
    </span>
  );
}

function ArtistsField({ rows, onCommit, onLock }: { rows: TrackRow[]; onCommit: (a: string[]) => void; onLock: Props["onLock"] }) {
  const { t } = useTranslation();
  const value = common(rows, (r) => r.artists);
  const artists = value === MIXED ? null : value;
  const [adding, setAdding] = useState("");
  const commit = (next: string[]) => onCommit(next);
  const move = (from: number, to: number) => {
    if (!artists || from === to) return;
    const next = [...artists];
    const [x] = next.splice(from, 1);
    next.splice(to, 0, x);
    commit(next);
  };
  return (
    <div className="edit-field artists-field">
      <label>{t("fields.artists")}</label>
      <div className="artist-tags">
        {artists === null && <span className="muted">{t("detail.mixed")}</span>}
        {artists?.map((a, i) => (
          <ArtistTag key={a + i} name={a} index={i} onMove={move} onRemove={() => commit(artists.filter((_, j) => j !== i))} />
        ))}
        <input
          className="artist-add"
          value={adding}
          placeholder={t("detail.addArtist")}
          onChange={(e) => setAdding(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && adding.trim()) {
              e.preventDefault();
              commit([...(artists ?? []), adding.trim()]);
              setAdding("");
            }
          }}
        />
      </div>
      <LockButton field="artists" rows={rows} onLock={onLock} />
    </div>
  );
}

function RatingField({ rows, onCommit, onLock }: { rows: TrackRow[]; onCommit: (n: number) => void; onLock: Props["onLock"] }) {
  const { t } = useTranslation();
  const value = common(rows, (r) => r.rating);
  const [hover, setHover] = useState<number | null>(null);
  const shown = hover ?? (value === MIXED ? 0 : value);
  return (
    <div className="edit-field">
      <label>{t("fields.rating")}</label>
      <div className="rating-input" role="radiogroup" aria-label={t("fields.rating")} onMouseLeave={() => setHover(null)}>
        {[1, 2, 3, 4, 5].map((n) => (
          <button
            key={n}
            role="radio"
            aria-checked={value === n}
            aria-label={t("detail.stars", { count: n })}
            onMouseEnter={() => setHover(n)}
            onClick={() => onCommit(value === n ? 0 : n)}
          >
            <Star size={16} className={n <= shown ? "star on" : "star"} aria-hidden />
          </button>
        ))}
        {value === MIXED && <span className="muted small">{t("detail.mixed")}</span>}
      </div>
      <LockButton field="rating" rows={rows} onLock={onLock} />
    </div>
  );
}

function CoverBox(props: { rows: TrackRow[]; revision: number; onPick: () => void; onPaste: () => void; onRemove: () => void }) {
  const { t } = useTranslation();
  const [src, setSrc] = useState<string | null>(null);
  const single = props.rows.length === 1 ? props.rows[0] : null;
  useEffect(() => {
    setSrc(null);
    if (!single || single.coverCount === 0 || !single.online) return;
    let stale = false;
    void trackCover(single.id).then((s) => {
      if (!stale) setSrc(s);
    });
    return () => {
      stale = true;
    };
  }, [single?.id, single?.coverCount, single?.online, props.revision]);
  const anyCover = props.rows.some((r) => r.coverCount > 0);
  return (
    <div className="cover-box" data-cover-drop>
      {src ? <img src={src} alt={t("fields.cover")} /> : (
        <div className="cover-placeholder" aria-hidden>
          <Disc3 size={48} strokeWidth={1.25} />
        </div>
      )}
      <div className="cover-actions">
        <button className="icon-btn" onClick={props.onPick} title={t("detail.coverPick")} aria-label={t("detail.coverPick")}>
          <ImagePlus size={18} aria-hidden />
        </button>
        <button className="icon-btn" onClick={props.onPaste} title={t("detail.coverPaste")} aria-label={t("detail.coverPaste")}>
          <ClipboardPaste size={18} aria-hidden />
        </button>
        {anyCover && (
          <button className="icon-btn" onClick={props.onRemove} title={t("detail.coverRemove")} aria-label={t("detail.coverRemove")}>
            <Trash2 size={18} aria-hidden />
          </button>
        )}
      </div>
      <div className="cover-hint">{t("detail.coverDropHint")}</div>
    </div>
  );
}

export function DetailPanel(p: Props) {
  const [wavOpen, setWavOpen] = useState(false);
  const { t, i18n } = useTranslation();
  const locale = i18n.language;
  const rows = p.selected;
  const scrollRef = useRef<HTMLElement>(null);

  if (p.selectionSize === 0) {
    return (
      <aside className="detail" aria-label={t("detail.title")}>
        <h2 className="detail-title">{t("detail.title")}</h2>
        <div className="cover-placeholder" aria-hidden>
          <Disc3 size={48} strokeWidth={1.25} />
        </div>
        <p>{t("detail.empty")}</p>
        <p className="muted">{t("detail.hint")}</p>
      </aside>
    );
  }
  if (rows.length === 0) return <aside className="detail" aria-label={t("detail.title")} aria-busy />;

  const offline = rows.some((r) => !r.online);
  const single = rows.length === 1 ? rows[0] : null;
  const edit = (c: Changes) => p.onEdit(c);
  const parseNum = (v: string | null, int: boolean) => {
    if (v == null) return null;
    const n = Number(v.replace(",", "."));
    return Number.isFinite(n) ? (int ? Math.round(n) : n) : undefined;
  };
  const info = (label: string, value: ReactNode) =>
    value === "" || value == null ? null : (
      <div className="field">
        <dt>{label}</dt>
        <dd>{value}</dd>
      </div>
    );

  return (
    <aside className="detail" aria-label={t("detail.title")} ref={scrollRef}>
      <CoverBox rows={rows} revision={p.revision} onPick={p.onPickCover} onPaste={p.onPasteCover} onRemove={() => edit({ cover: null })} />
      {rows.length > 1 && <p className="detail-count">{t("detail.multiple", { count: p.selectionSize })}</p>}
      {offline && <p className="note-info"><Info size={14} aria-hidden /> {t("detail.offlineReadOnly")}</p>}
      {single?.format === "wav" && (
        <div className="note-wav">
          <button className="icon-btn" aria-expanded={wavOpen} onClick={() => setWavOpen((o) => !o)} title={t("detail.wavShort")} aria-label={t("detail.wavShort")}>
            <Info size={14} aria-hidden />
          </button>
          <span className="small muted">{t("detail.wavShort")}</span>
          {wavOpen && (
            <p className="note-info small">
              {t("badges.wav")} {t("detail.wavWhy")}{" "}
              <button className="btn btn-small" onClick={p.onConvert}>{t("detail.wavConvert")}</button>
            </p>
          )}
        </div>
      )}
      {single?.status === "cloud" && <p className="note-info small">{t("badges.cloud")}</p>}
      {single?.status === "unreadable" && <p className="note-info text-error">{single.error ?? t("badges.unreadable")}</p>}

      <fieldset className="edit-form" disabled={offline}>
        <TextField field="title" rows={rows} value={common(rows, (r) => r.title)} onCommit={(v) => edit({ title: v })} onLock={p.onLock} />
        <TextField field="version" rows={rows} value={common(rows, (r) => r.version)} onCommit={(v) => edit({ version: v })} onLock={p.onLock} />
        <ArtistsField rows={rows} onCommit={(a) => edit({ artists: a })} onLock={p.onLock} />
        {single && <LatinLine row={single} />}
        {single && <LanguagesLine row={single} />}
        <TextField field="album" rows={rows} value={common(rows, (r) => r.album)} onCommit={(v) => edit({ album: v })} onLock={p.onLock} />
        <div className="edit-row">
          <TextField field="year" rows={rows} inputMode="numeric" value={common(rows, (r) => (r.year == null ? null : String(r.year)))} onCommit={(v) => { const n = parseNum(v, true); if (n !== undefined) edit({ year: n }); }} onLock={p.onLock} />
          <TextField field="bpm" rows={rows} inputMode="decimal" value={common(rows, (r) => (r.bpm == null ? null : formatBpm(r.bpm, locale)))} onCommit={(v) => { const n = parseNum(v, false); if (n !== undefined) edit({ bpm: n }); }} onLock={p.onLock} />
        </div>
        <div className="edit-row">
          <GenreField rows={rows} genres={p.genres} value={common(rows, (r) => r.genre)} onCommit={(v) => edit({ genre: v })} onLock={p.onLock} />
          <TextField field="key" rows={rows} value={common(rows, (r) => (r.key ? formatKey(r.key, p.keyNotation) : null))} onCommit={(v) => edit({ key: v })} onLock={p.onLock} />
        </div>
        {p.genres.length === 0 && <p className="hint small">{t("genres.emptyCatalog")}</p>}
        <RatingField rows={rows} onCommit={(n) => edit({ rating: n })} onLock={p.onLock} />
      </fieldset>

      {single && single.online && (
        <button className="btn detail-search" onClick={p.onManualSearch}>
          <Globe size={16} aria-hidden /> {t("detail.manualSearch")}
        </button>
      )}
      {single && single.online && (
        <div className="detail-tools">
          <button className="btn btn-small" onClick={() => p.onPrepTool("similar")}>
            <Users size={14} aria-hidden /> {t("prep.similarShort")}
          </button>
          <button className="btn btn-small" onClick={() => p.onPrepTool("djedit")}>
            <Scissors size={14} aria-hidden /> {t("prep.djeditShort")}
          </button>
          <button className="btn btn-small" onClick={() => p.onPrepTool("stems")}>
            <Sparkles size={14} aria-hidden /> {t("prep.stemsShort")}
          </button>
        </div>
      )}

      {single && (
        <>
          <h3 className="detail-section">{t("detail.technical")}</h3>
          <dl className="fields tabular">
            {info(t("detail.quality"), formatQuality(single, locale))}
            {single.status === "ok" && info(t("quality.title"), <QualityLine row={single} revision={p.revision} />)}
            {single.status === "ok" && info(t("prep.structure"), <StructureLine row={single} />)}
            {single.status === "ok" && <LyricsInfo row={single} label={t("prep.lyricsLabel")} />}
            <TransitionsLine row={single} />
            {info(t("detail.duration"), formatDuration(single.durationMs))}
            {single.userTags.length > 0 && info(t("columns.userTags"), <TagChips tags={single.userTags} />)}
            {single.lufs != null && info(t("columns.lufs"), `${single.lufs.toLocaleString(locale, { maximumFractionDigits: 1 })} LUFS`)}
            {single.energy != null && info(t("columns.energy"), `${single.energy} / 10`)}
            {single.playCount > 0 && info(t("columns.plays"), `${single.playCount}${single.lastPlayed ? ` · ${new Date(single.lastPlayed).toLocaleDateString(locale)}` : ""}`)}
            {info(t("detail.size"), formatSize(single.size, locale))}
            {info(t("detail.channels"), single.channels)}
            {info(t("detail.cover"), single.coverCount > 0 ? `${single.coverWidth ?? "?"} px${single.coverCount > 1 ? ` · ${t("detail.coverCount", { count: single.coverCount })}` : ""}` : t("badges.noCover"))}
            {info(t("detail.file"), <span className="path">{single.path ?? `${single.volumeLabel}/${single.relPath}`}</span>)}
            {p.futureName && p.futureName !== single.fileName && info(t("detail.futureName"), <span className="path">{p.futureName}</span>)}
          </dl>
        </>
      )}
    </aside>
  );
}
