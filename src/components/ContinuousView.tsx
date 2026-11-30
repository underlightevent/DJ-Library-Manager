import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { ArrowDown, ArrowUp, Lock, LockOpen, Maximize2, Minimize2, Plus, Search, SkipForward, Square, X } from "lucide-react";
import { continuousAdd, continuousFade, continuousMove, continuousRemove, continuousSkip, continuousStop, useContinuous } from "../core/continuous";
import { libraryQuery, libraryRows, emptyQuery, type TrackRow } from "../core/library";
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
}

/** Écran Lecture continue (lot C2) : morceau en cours en grand, suivant, file, heure de fin. */
export function ContinuousView(p: Props) {
  const { t, i18n } = useTranslation();
  const s = useContinuous();
  const [rows, setRows] = useState<Map<number, TrackRow>>(new Map());
  const [full, setFull] = useState(false);
  const [search, setSearch] = useState("");
  const [found, setFound] = useState<TrackRow[]>([]);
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

  // Recherche pour ajouter un morceau (mode plein écran surtout).
  useEffect(() => {
    if (!search.trim()) return setFound([]);
    let alive = true;
    const h = setTimeout(async () => {
      const r = await libraryQuery({ ...emptyQuery, search });
      const rs = await libraryRows(r.slice(0, 8));
      if (alive) setFound(rs);
    }, 200);
    return () => {
      alive = false;
      clearTimeout(h);
    };
  }, [search]);

  const cur = s.current != null ? rows.get(s.current) : undefined;
  const next = s.queue[0] != null ? rows.get(s.queue[0]) : undefined;
  const remainingCur = Math.max(0, s.durationMs - s.positionMs);
  const totalLeft = remainingCur + s.queue.reduce((sum, id) => sum + Math.max(0, (rows.get(id)?.durationMs ?? 0) - s.fadeMs), 0);
  const endAt = new Date(Date.now() + totalLeft).toLocaleTimeString(i18n.language, { hour: "2-digit", minute: "2-digit" });
  const name = (r?: TrackRow) => (r ? `${r.mainArtist ? `${r.mainArtist} — ` : ""}${r.title ?? r.fileName}${r.version ? ` (${r.version})` : ""}` : "…");

  const stop = () => {
    if (p.locked && !window.confirm(t("continuous.stopConfirm"))) return;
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
        <label className="search cont-search">
          <Search size={14} aria-hidden />
          <input value={search} placeholder={t("continuous.searchAdd")} aria-label={t("continuous.searchAdd")} onChange={(e) => setSearch(e.target.value)} />
        </label>
        {found.length > 0 && (
          <ul className="cont-found">
            {found.map((r) => (
              <li key={r.id}>
                <span className="u-title">{name(r)}</span>
                <button className="btn btn-small" onClick={() => void continuousAdd([r.id], 0).then(() => p.onToast(t("continuous.addedNext")))}>{t("continuous.playNext")}</button>
                <button className="btn btn-small" onClick={() => void continuousAdd([r.id], null).then(() => p.onToast(t("continuous.addedEnd")))}>{t("continuous.addEnd")}</button>
              </li>
            ))}
          </ul>
        )}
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
  );
}
