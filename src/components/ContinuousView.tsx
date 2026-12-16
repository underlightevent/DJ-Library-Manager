import { askConfirm } from "../core/dialogs";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowDown, ArrowUp, Lock, LockOpen, Maximize2, Minimize2, Plus, Search, SkipForward, Square, X } from "lucide-react";
import { continuousAdd, continuousFade, continuousMove, continuousOptions, continuousRemove, continuousSkip, continuousStop, useContinuous } from "../core/continuous";
import { libraryRows, emptyQuery, type SortKey, type TrackRow } from "../core/library";
import { useLibrary } from "../core/useLibrary";
import { similarTracks, type Similar } from "../core/prep";
import { TrackTable } from "./table/TrackTable";
import { memo } from "react";
import { formatDuration } from "../core/format";
import { useAction } from "../core/keys";
import { HelpTip } from "./HelpUi";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

interface Props {
  /** Morceaux sélectionnés dans la bibliothèque (pour « Ajouter la sélection »). */
  selection: number[];
  /** Commandes verrouillées (réglage, activé par défaut) : tout arrêt demande une confirmation. */
  locked: boolean;
  onLockedChange: (v: boolean) => void;
  onStart: () => void;
  onToast: Toast;
  /** Réglages (type de transition, calage des tempos), gardés et partagés. */
  values: Record<string, string>;
  onSettingChange: (k: string, v: string) => void;
  keyNotation: "camelot" | "musical";
}

/** Toute la bibliothèque, pour ajouter un morceau à la file sans se tromper : la ligne survolée
 * est surlignée ; « Lire ensuite », « Ajouter à la fin », ou double-clic (à la fin). */
const ContLibrary = memo(function ContLibrary({ keyNotation, onAdd }: { keyNotation: "camelot" | "musical"; onAdd: (ids: number[], at: number | null) => void }) {
  const { t } = useTranslation();
  const [search, setSearch] = useState("");
  const [sort, setSort] = useState<SortKey[]>([]);
  const [sel, setSel] = useState<Set<number>>(new Set());
  const lib = useLibrary({ ...emptyQuery, search, sort });
  const ids = lib.ids.filter((id) => sel.has(id));
  return (
    <section className="cont-library" aria-label={t("continuous.library")}>
      <div className="sx-lib-bar">
        <strong>{t("continuous.library")}</strong>
        <label className="search sx-lib-search">
          <Search size={14} aria-hidden />
          <input value={search} placeholder={t("continuous.searchAdd")} aria-label={t("continuous.searchAdd")} onChange={(e) => setSearch(e.target.value)} />
        </label>
        <span className="muted small">{t("continuous.libHint")}</span>
        <span className="sx-spacer" />
        <button className="btn btn-small" disabled={!ids.length} onClick={() => onAdd(ids, 0)}>{t("continuous.playNext")}{ids.length > 1 ? ` (${ids.length})` : ""}</button>
        <button className="btn btn-small btn-primary" disabled={!ids.length} onClick={() => onAdd(ids, null)}>{t("continuous.addEnd")}{ids.length > 1 ? ` (${ids.length})` : ""}</button>
      </div>
      <div className="sx-lib-table">
        <TrackTable
          ids={lib.ids}
          rows={lib.rows}
          staleRows={lib.staleRows}
          rowsVersion={lib.rowsVersion}
          onNeedRows={lib.needRows}
          sort={sort}
          onSortChange={setSort}
          selection={sel}
          onSelectionChange={(x) => setSel(x)}
          onActivate={(id) => onAdd([id], null)}
          density="comfortable"
          keyNotation={keyNotation}
          columnsKey="table.columns.continuous"
          dragFrom="continuous"
        />
      </div>
    </section>
  );
});

/** Écran Lecture continue (lot C2) : morceau en cours en grand, suivant, file, heure de fin. */
export function ContinuousView(p: Props) {
  const { t, i18n } = useTranslation();
  const s = useContinuous();
  const [rows, setRows] = useState<Map<number, TrackRow>>(new Map());
  const [full, setFull] = useState(false);
  const [sugg, setSugg] = useState<Similar[]>([]);
  const [fade, setFade] = useState(s.fadeMs / 1000);
  useEffect(() => setFade(s.fadeMs / 1000), [s.fadeMs]);

  const ids = useMemo(() => [s.current, ...s.queue].filter((x): x is number => x != null), [s.current, s.queue]);
  const key = ids.join(",");
  useEffect(() => {
    const missing = ids.filter((id) => !rows.has(id));
    if (!missing.length) return;
    void libraryRows(missing.slice(0, 500)).then((r) => setRows((m) => new Map([...m, ...r.map((x) => [x.id, x] as const)])));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  // Suggestions pour la suite du dernier morceau de la file.
  const lastId = s.queue.length ? s.queue[s.queue.length - 1] : s.current;
  useEffect(() => {
    if (lastId == null) return setSugg([]);
    let alive = true;
    void similarTracks(lastId, 12)
      .then((l) => alive && setSugg(l.filter((x) => x.id !== s.current && !s.queue.includes(x.id)).slice(0, 6)))
      .catch(() => {});
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lastId]);
  useEffect(() => {
    const missing = sugg.map((x) => x.id).filter((id) => !rows.has(id));
    if (missing.length) void libraryRows(missing).then((r) => setRows((m) => new Map([...m, ...r.map((x) => [x.id, x] as const)])));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sugg]);
  const kind = p.values.continuous_transition ?? s.kind ?? "fade";
  const matchBpm = (p.values.continuous_match_bpm ?? (s.matchBpm ? "true" : "false")) !== "false";
  const setOptions = (k: string, m: boolean) => {
    p.onSettingChange("continuous_transition", k);
    p.onSettingChange("continuous_match_bpm", m ? "true" : "false");
    void continuousOptions(k, m);
  };
  const add = (ids: number[], at: number | null) =>
    void continuousAdd(ids, at).then(() => p.onToast(at === 0 ? t("continuous.addedNext") : t("continuous.addedEnd")));


  const cur = s.current != null ? rows.get(s.current) : undefined;
  const next = s.queue[0] != null ? rows.get(s.queue[0]) : undefined;
  const remainingCur = Math.max(0, s.durationMs - s.positionMs);
  const totalLeft = remainingCur + s.queue.reduce((sum, id) => sum + Math.max(0, (rows.get(id)?.durationMs ?? 0) - s.fadeMs), 0);
  const endAt = new Date(Date.now() + totalLeft).toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" });
  const name = (r?: TrackRow) => (r ? `${r.mainArtist ? `${r.mainArtist} — ` : ""}${r.title ?? r.fileName}${r.version ? ` (${r.version})` : ""}` : "…");

  const stop = async () => {
    if (p.locked && !(await askConfirm({ title: t("continuous.stopTitle"), text: t("continuous.stopConfirm"), okLabel: t("continuous.stopOk"), danger: true }))) return;
    void continuousStop();
  };
  const skip = () => {
    if (!s.nextReady) return p.onToast(t("continuous.nextNotReady"));
    void continuousSkip();
  };
  useAction("continuous.skip", skip, s.active);
  useAction("continuous.stop", stop, s.active);
  useAction("continuous.fullscreen", () => setFull((f) => !f), s.active);

  // Index dans la file du cœur : le suivant déjà préparé n'en fait plus partie.
  const coreIndex = (i: number) => (s.next != null ? i - 1 : i);

  if (!s.active) {
    return (
      <div className="empty continuous-empty">
        <h1>{t("continuous.title")}</h1>
        <p>{t("continuous.intro")}</p>
        <button className="btn btn-primary" disabled={p.selection.length === 0} onClick={p.onStart}>
          {t("continuous.startSelection", { count: p.selection.length })}
        </button>
        <p className="hint">{t("continuous.startHint")}</p>
      </div>
    );
  }

  return (
    <div className="cont-wrap">
    <div className={`continuous${full ? " fullscreen" : ""}`}>
      <div className="cont-now">
        <div className="muted small">{t("continuous.now")}</div>
        <div className="cont-title">{name(cur)}</div>
        <div className="cont-bar" aria-hidden>
          <span style={{ width: `${s.durationMs ? Math.min(100, (s.positionMs / s.durationMs) * 100) : 0}%` }} />
        </div>
        <div className="cont-times tabular">
          <span>{formatDuration(s.positionMs)}</span>
          <span>−{formatDuration(remainingCur)}</span>
        </div>
        <div className="cont-next">
          <span className="muted">{t("continuous.next")}</span> {next ? name(next) : t("continuous.nothingNext")}
          {s.queue.length > 0 && !s.nextReady && <span className="muted small"> · {t("continuous.preparing")}</span>}
        </div>
        <div className="muted">{t("continuous.endAt", { time: endAt, count: s.queue.length })}</div>
        {Math.abs(s.rate - 1) > 0.0005 && <div className="cont-rate small">{t("continuous.rateNow", { pct: ((s.rate - 1) * 100).toLocaleString(i18n.language, { minimumFractionDigits: 1, maximumFractionDigits: 1 }) })}</div>}
        <div className="cont-buttons">
          <button className="btn btn-big" onClick={skip} disabled={!s.nextReady || s.stopping}>
            <SkipForward size={20} aria-hidden /> {t("continuous.skip")}
          </button>
          <button className="btn btn-big danger" onClick={stop} disabled={s.stopping}>
            <Square size={20} aria-hidden /> {s.stopping ? t("continuous.stopping") : t("continuous.stop")}
          </button>
          <HelpTip id="protection" />
          <button className="icon-btn" aria-pressed={p.locked} onClick={() => p.onLockedChange(!p.locked)} title={p.locked ? t("continuous.lockedHint") : t("continuous.unlockedHint")}>
            {p.locked ? <Lock size={18} aria-hidden /> : <LockOpen size={18} aria-hidden />}
          </button>
          <button className="icon-btn" onClick={() => setFull((f) => !f)} title={full ? t("continuous.exitFull") : t("continuous.full")} aria-label={full ? t("continuous.exitFull") : t("continuous.full")}>
            {full ? <Minimize2 size={18} aria-hidden /> : <Maximize2 size={18} aria-hidden />}
          </button>
        </div>
      </div>

      <div className="cont-side">
        {!full && (
          <>
            <div className="cont-tools">
              <button className="btn btn-small" disabled={p.selection.length === 0} onClick={() => void continuousAdd(p.selection, 0)}>
                <Plus size={14} aria-hidden /> {t("continuous.selectionNext", { count: p.selection.length })}
              </button>
              <button className="btn btn-small" disabled={p.selection.length === 0} onClick={() => void continuousAdd(p.selection, null)}>
                <Plus size={14} aria-hidden /> {t("continuous.selectionEnd", { count: p.selection.length })}
              </button>
              <label className="small">
                {t("continuous.transition")}
                <select className="text-input" value={kind} onChange={(e) => setOptions(e.target.value, matchBpm)}>
                  {["fade", "filter", "echo", "cut"].map((k) => (
                    <option key={k} value={k}>{t(`continuous.kinds.${k}`)}</option>
                  ))}
                </select>
              </label>
              <label className="check-row small" title={t("continuous.matchBpmHint")}>
                <input type="checkbox" checked={matchBpm} onChange={(e) => setOptions(kind, e.target.checked)} /> {t("continuous.matchBpm")}
              </label>
              <label className="small">
                {t("continuous.fade")} {fade} s
                <input type="range" min={0} max={12} step={1} value={fade} onChange={(e) => setFade(Number(e.target.value))} onMouseUp={() => void continuousFade(fade * 1000)} onKeyUp={() => void continuousFade(fade * 1000)} />
              </label>
            </div>
            <h3>{t("continuous.upcoming", { count: s.queue.length })}</h3>
            <ol className="cont-queue">
              {s.queue.map((id, i) => {
                const r = rows.get(id);
                const prepared = i === 0 && s.next === id;
                return (
                  <li key={`${id}-${i}`}>
                    <span className="u-title">{name(r)}</span>
                    <span className="muted small tabular">{r?.durationMs ? formatDuration(r.durationMs) : ""}</span>
                    {prepared ? (
                      <span className="match-badge">{s.nextReady ? t("continuous.ready") : t("continuous.preparing")}</span>
                    ) : (
                      <>
                        <button className="icon-btn" disabled={coreIndex(i) <= 0} onClick={() => void continuousMove(coreIndex(i), coreIndex(i) - 1)} aria-label={t("continuous.up")}><ArrowUp size={14} aria-hidden /></button>
                        <button className="icon-btn" disabled={i === s.queue.length - 1} onClick={() => void continuousMove(coreIndex(i), coreIndex(i) + 1)} aria-label={t("continuous.down")}><ArrowDown size={14} aria-hidden /></button>
                        <button className="icon-btn" onClick={() => void continuousRemove(coreIndex(i))} aria-label={t("continuous.remove")}><X size={14} aria-hidden /></button>
                      </>
                    )}
                  </li>
                );
              })}
            </ol>
            {sugg.length > 0 && (
              <div className="cont-sugg">
                <h3>{t("continuous.suggestions")}</h3>
                {sugg.map((x) => (
                  <div key={x.id} className="cont-sugg-row">
                    <span className="u-title">{name(rows.get(x.id))}</span>
                    <span className="muted small tabular">
                      {x.keyCompat ? t(`continuous.keyCompat.${x.keyCompat}`, { defaultValue: x.keyCompat }) : ""}
                      {x.bpmDiff != null ? ` · ${x.bpmDiff > 0 ? "+" : ""}${x.bpmDiff.toLocaleString(i18n.language, { minimumFractionDigits: 1, maximumFractionDigits: 1 })} % BPM` : ""}
                    </span>
                    <button className="btn btn-small" onClick={() => add([x.id], 0)}>{t("continuous.playNext")}</button>
                    <button className="btn btn-small" onClick={() => add([x.id], null)}>{t("continuous.addEnd")}</button>
                  </div>
                ))}
              </div>
            )}
            {s.skipped.length > 0 && (
              <details>
                <summary className="small">{t("continuous.skippedList", { count: s.skipped.length })}</summary>
                <ul className="small">
                  {s.skipped.map(([id, why], i) => (
                    <li key={i}>
                      {name(rows.get(id))} — {why}
                    </li>
                  ))}
                </ul>
              </details>
            )}
          </>
        )}
      </div>
    </div>
    {!full && <ContLibrary keyNotation={p.keyNotation} onAdd={add} />}
    </div>
  );
}
