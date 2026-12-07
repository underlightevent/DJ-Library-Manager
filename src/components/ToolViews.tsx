/** Outils de la barre de gauche qui travaillent sur un morceau : DJ Edit, Suppression du
 * silence, Structure. Chacun commence par le choix du morceau (sélection de la bibliothèque,
 * ou recherche). */
import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { TFunction } from "i18next";
import { Check, Layers, Pause, VolumeX, Play, Plus, RotateCcw, Save, Scissors, Search, Square, Trash2 } from "lucide-react";
import { emptyQuery, libraryQuery, libraryRows, onEvent, type TrackRow } from "../core/library";
import { playerCommand, playerLoad, waveform, type PlayerState } from "../core/player";
import {
  SILENCE_DEFAULT_DB,
  silenceApply,
  silenceDetect,
  silenceListen,
  structureGet,
  structureReset,
  structureSave,
  type Cue,
  type Section,
  type SilenceDetection,
  type Structure,
} from "../core/prep";
import { isCoreError } from "../core/api";
import { DjEditDialog } from "./DjEditDialog";
import { SectionsBar } from "./PrepDialogs";
import { NumInput } from "./RemasterView";
import { Modal } from "./Modal";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

function rowLabel(r: TrackRow): string {
  const who = r.artists.join(", ");
  const title = r.title ?? r.fileName;
  return `${who ? `${who} – ` : ""}${title}${r.version ? ` (${r.version})` : ""}`;
}

/** 83 400 ms → « 1:23,4 ». */
function clock(ms: number, lang: string): string {
  const sec = Math.max(0, ms) / 1000;
  const m = Math.floor(sec / 60);
  const r = sec - m * 60;
  return `${m}:${r.toLocaleString(lang, { minimumIntegerDigits: 2, minimumFractionDigits: 1, maximumFractionDigits: 1 })}`;
}

function errText(t: TFunction, e: unknown): string {
  if (isCoreError(e)) return t(`errors.${e.code}`, { defaultValue: e.detail ?? e.code });
  return String(e);
}

/** Morceau sur lequel travaille l'outil : la sélection de la bibliothèque, ou une recherche. */
export function ToolTrackPicker({ selection, onPick, current }: { selection: number[]; current: TrackRow | null; onPick: (r: TrackRow | null) => void }) {
  const { t } = useTranslation();
  const [text, setText] = useState("");
  const [found, setFound] = useState<TrackRow[]>([]);
  const first = selection[0] ?? null;
  // La sélection de la bibliothèque sert de point de départ.
  useEffect(() => {
    if (first == null) return;
    void libraryRows([first]).then((r) => r[0] && onPick(r[0]));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [first]);
  useEffect(() => {
    const q = text.trim();
    if (!q) return setFound([]);
    const timer = window.setTimeout(() => {
      void libraryQuery({ ...emptyQuery, search: q })
        .then((ids) => libraryRows(ids.slice(0, 12)))
        .then(setFound)
        .catch(() => setFound([]));
    }, 250);
    return () => window.clearTimeout(timer);
  }, [text]);
  return (
    <div className="tool-picker">
      <div className="tool-picker-current">
        {current ? (
          <>
            <span className="muted small">{t("tools.track")}</span> <strong>{rowLabel(current)}</strong>
            <span className="muted small"> · {current.fileName}</span>
          </>
        ) : (
          <span className="muted">{t("tools.pickHint")}</span>
        )}
      </div>
      <label className="tool-search">
        <Search size={14} aria-hidden />
        <input className="text-input" placeholder={t("tools.searchPlaceholder")} value={text} onChange={(e) => setText(e.target.value)} aria-label={t("tools.searchPlaceholder")} />
      </label>
      {found.length > 0 && (
        <ul className="tool-results" role="listbox" aria-label={t("tools.results")}>
          {found.map((r) => (
            <li key={r.id}>
              <button
                role="option"
                aria-selected={current?.id === r.id}
                className={current?.id === r.id ? "on" : ""}
                onClick={() => {
                  onPick(r);
                  setText("");
                  setFound([]);
                }}
              >
                {rowLabel(r)} <span className="muted small">· {r.format.toUpperCase()}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

// =====================================================================
// DJ Edit
// =====================================================================

export function DjEditView({ selection, onToast, onCreated }: { selection: number[]; onToast: Toast; onCreated: (id: number) => void }) {
  const { t } = useTranslation();
  const [row, setRow] = useState<TrackRow | null>(null);
  const [open, setOpen] = useState(false);
  return (
    <div className="tool-view">
      <h1 className="tool-title"><Scissors size={20} aria-hidden /> {t("nav.djedit")}</h1>
      <p className="hint">{t("tools.djeditHint")}</p>
      <ToolTrackPicker selection={selection} current={row} onPick={setRow} />
      <button className="btn btn-primary" disabled={!row || !row.online} onClick={() => setOpen(true)}>
        <Scissors size={16} aria-hidden /> {t("tools.djeditOpen")}
      </button>
      {row && !row.online && <p className="text-warning small">{t("tools.offline")}</p>}
      {open && row && <DjEditDialog row={row} onClose={() => setOpen(false)} onToast={onToast} onCreated={onCreated} />}
    </div>
  );
}

// =====================================================================
// Forme d'onde avec zones coupées et curseur
// =====================================================================

function Wave({ peaks, durationMs, cutStart, cutEnd, cursor, playMs, onSeek, markers }: { peaks: number[]; durationMs: number; cutStart?: number; cutEnd?: number; cursor: number; playMs: number | null; onSeek: (ms: number) => void; markers?: { ms: number; label: string; hot: boolean }[] }) {
  const ref = useRef<HTMLDivElement>(null);
  const pct = (ms: number) => `${(Math.min(Math.max(ms, 0), durationMs) / Math.max(durationMs, 1)) * 100}%`;
  const max = Math.max(0.0001, ...peaks);
  return (
    <div
      ref={ref}
      className="tool-wave"
      role="slider"
      tabIndex={0}
      aria-valuemin={0}
      aria-valuemax={Math.round(durationMs)}
      aria-valuenow={Math.round(cursor)}
      onClick={(e) => {
        const r = ref.current?.getBoundingClientRect();
        if (!r) return;
        onSeek(((e.clientX - r.left) / r.width) * durationMs);
      }}
      onKeyDown={(e) => {
        const step = e.shiftKey ? 10_000 : 1_000;
        if (e.key === "ArrowRight") onSeek(Math.min(durationMs, cursor + step));
        if (e.key === "ArrowLeft") onSeek(Math.max(0, cursor - step));
      }}
    >
      <div className="tool-wave-bars" aria-hidden>
        {peaks.map((p, i) => (
          <span key={i} style={{ height: `${Math.max(1, (p / max) * 100)}%` }} />
        ))}
      </div>
      {cutStart != null && cutStart > 0 && <div className="tool-wave-cut" style={{ left: 0, width: pct(cutStart) }} aria-hidden />}
      {cutEnd != null && cutEnd < durationMs && <div className="tool-wave-cut" style={{ left: pct(cutEnd), right: 0 }} aria-hidden />}
      {markers?.map((m, i) => (
        <span key={i} className={`tool-wave-marker ${m.hot ? "hot" : ""}`} style={{ left: pct(m.ms) }} title={m.label} aria-hidden />
      ))}
      <span className="tool-wave-cursor" style={{ left: pct(cursor) }} aria-hidden />
      {playMs != null && <span className="tool-wave-play" style={{ left: pct(playMs) }} aria-hidden />}
    </div>
  );
}

// =====================================================================
// Suppression du silence
// =====================================================================

const THRESHOLDS = [-60, -50, -40] as const;

interface BatchLine {
  row: TrackRow;
  det: SilenceDetection | null;
  error: string | null;
  checked: boolean;
  result?: { ok: boolean; text: string };
}

/** Suppression du silence sur plusieurs morceaux : mesure de chacun, liste à vérifier, application en une fois. */
function SilenceBatch({ ids, onOpenOne, onToast, onOpenTrack }: { ids: number[]; onOpenOne: (r: TrackRow) => void; onToast: Toast; onOpenTrack: (id: number) => void }) {
  const { t, i18n } = useTranslation();
  const lang = i18n.language;
  const [thr, setThr] = useState<number>(SILENCE_DEFAULT_DB);
  const [keep, setKeep] = useState(false);
  const [lines, setLines] = useState<BatchLine[]>([]);
  const [measured, setMeasured] = useState(0);
  const [applying, setApplying] = useState<number | null>(null);
  const [confirm, setConfirm] = useState(false);
  const sec = (ms: number) => (ms / 1000).toLocaleString(lang, { maximumFractionDigits: 1 });
  const key = ids.join(",");

  // Mesure, un morceau après l'autre (la liste se remplit au fur et à mesure).
  useEffect(() => {
    let stale = false;
    setLines([]);
    setMeasured(0);
    void (async () => {
      const rows = await libraryRows(ids);
      if (stale) return;
      setLines(rows.map((row) => ({ row, det: null, error: null, checked: false })));
      for (let i = 0; i < rows.length; i++) {
        let line: Partial<BatchLine>;
        try {
          const det = await silenceDetect(rows[i].id, thr);
          line = { det, checked: !det.unsupported && !det.nothing && rows[i].online };
        } catch (e) {
          line = { error: errText(t, e) };
        }
        if (stale) return;
        setLines((ls) => ls.map((l, k) => (k === i ? { ...l, ...line } : l)));
        setMeasured(i + 1);
      }
    })();
    return () => {
      stale = true;
    };
  }, [key, thr, t]); // eslint-disable-line react-hooks/exhaustive-deps

  const todo = lines.filter((l) => l.checked && l.det && !l.result);
  const totalCut = todo.reduce((n, l) => n + (l.det ? l.det.keepStartMs + (l.det.durationMs - l.det.keepEndMs) : 0), 0);
  const inRb = todo.filter((l) => l.det?.inRekordbox).length;
  const done = measured === lines.length && lines.length > 0;

  const applyAll = async () => {
    setConfirm(false);
    playerCommand("stop");
    let ok = 0;
    let failed = 0;
    for (let i = 0; i < lines.length; i++) {
      const l = lines[i];
      if (!l.checked || !l.det || l.result) continue;
      setApplying(i);
      let result: BatchLine["result"];
      try {
        const r = await silenceApply(l.row.id, thr, keep, t("silence.label"));
        result = { ok: true, text: t("silence.batchCut", { seconds: sec(r.removedMs) }) };
        ok++;
      } catch (e) {
        result = { ok: false, text: errText(t, e) };
        failed++;
      }
      setLines((ls) => ls.map((x, k) => (k === i ? { ...x, result, checked: false } : x)));
    }
    setApplying(null);
    onToast(failed ? t("silence.batchDoneErrors", { ok, failed }) : t("silence.batchDone", { count: ok }), undefined, failed ? "error" : undefined);
  };

  return (
    <>
      <div className="tool-row">
        <label className="form-label" htmlFor="sil-thr-b">{t("silence.threshold")}</label>
        <select id="sil-thr-b" value={thr} disabled={applying != null} onChange={(e) => setThr(Number(e.target.value))}>
          {THRESHOLDS.map((v) => (
            <option key={v} value={v}>{t(`silence.thresholds.${-v}`)}</option>
          ))}
        </select>
        <span className="muted small">{done ? t("silence.batchMeasured", { count: lines.length }) : t("silence.batchMeasuring", { done: measured, total: lines.length })}</span>
      </div>
      <table className="batch-table">
        <thead>
          <tr>
            <th />
            <th>{t("silence.batchTrack")}</th>
            <th className="num">{t("silence.batchLead")}</th>
            <th className="num">{t("silence.batchTail")}</th>
            <th>{t("silence.batchState")}</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {lines.map((l, i) => {
            const can = !!l.det && !l.det.unsupported && !l.det.nothing && l.row.online && !l.result;
            return (
              <tr key={l.row.id} className={applying === i ? "on" : undefined}>
                <td>
                  <input type="checkbox" aria-label={rowLabel(l.row)} disabled={!can || applying != null} checked={l.checked} onChange={(e) => setLines((ls) => ls.map((x, k) => (k === i ? { ...x, checked: e.target.checked } : x)))} />
                </td>
                <td className="batch-name" title={l.row.fileName}>{rowLabel(l.row)}</td>
                <td className="num tabular">{l.det && !l.det.unsupported ? sec(l.det.keepStartMs) + " s" : ""}</td>
                <td className="num tabular">{l.det && !l.det.unsupported ? sec(l.det.durationMs - l.det.keepEndMs) + " s" : ""}</td>
                <td className="small">
                  {l.result ? (
                    <span className={l.result.ok ? "text-success" : "text-error"}>{l.result.text}</span>
                  ) : applying === i ? (
                    t("silence.working")
                  ) : l.error ? (
                    <span className="text-error">{l.error}</span>
                  ) : !l.det ? (
                    <span className="muted">{t("silence.measuring")}</span>
                  ) : l.det.unsupported ? (
                    <span className="text-warning">{t("silence.batchUnsupported", { format: l.det.format.toUpperCase() })}</span>
                  ) : l.det.nothing ? (
                    <span className="muted">{t("silence.batchNothing")}</span>
                  ) : !l.row.online ? (
                    <span className="text-warning">{t("badges.offlineShort")}</span>
                  ) : (
                    <span>{t("silence.batchReady")}</span>
                  )}
                </td>
                <td>
                  {l.result?.ok ? (
                    <button className="btn btn-small" onClick={() => onOpenTrack(l.row.id)}>{t("silence.show")}</button>
                  ) : (
                    <button className="btn btn-small" disabled={applying != null} onClick={() => onOpenOne(l.row)} title={t("silence.batchCheckHint")}>{t("silence.batchCheck")}</button>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <label className="check-line">
        <input type="checkbox" checked={keep} disabled={applying != null} onChange={(e) => setKeep(e.target.checked)} />
        {t("silence.keepOriginal")}
      </label>
      {inRb > 0 && !keep && <p className="text-warning small">{t("silence.batchRekordbox", { count: inRb })}</p>}
      <div className="tool-row">
        <button className="btn btn-primary" disabled={!done || todo.length === 0 || applying != null} onClick={() => setConfirm(true)}>
          <Check size={16} aria-hidden /> {t("silence.batchApply", { count: todo.length })}
        </button>
        {applying != null && <span className="muted small">{t("silence.batchApplying", { done: lines.slice(0, applying).filter((l) => l.result).length + 1, total: todo.length + lines.slice(0, applying).filter((l) => l.result).length })}</span>}
      </div>
      {confirm && (
        <Modal
          title={t("silence.confirmTitle")}
          onClose={() => setConfirm(false)}
          footer={
            <>
              <button className="btn" onClick={() => setConfirm(false)}>{t("common.cancel")}</button>
              <button className="btn btn-primary" autoFocus onClick={() => void applyAll()}>{t("silence.batchApply", { count: todo.length })}</button>
            </>
          }
        >
          <p>{t("silence.batchConfirm", { count: todo.length, seconds: sec(totalCut) })}</p>
          <p className="hint">{keep ? t("silence.confirmKeep") : t("silence.confirmReplace")}</p>
        </Modal>
      )}
    </>
  );
}

export function SilenceView({ selection, player, onToast, onOpenTrack }: { selection: number[]; player: PlayerState; onToast: Toast; onOpenTrack: (id: number) => void }) {
  const { t, i18n } = useTranslation();
  const lang = i18n.language;
  const [row, setRow] = useState<TrackRow | null>(null);
  const [thr, setThr] = useState<number>(SILENCE_DEFAULT_DB);
  const [det, setDet] = useState<SilenceDetection | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [cursor, setCursor] = useState(0);
  const [keep, setKeep] = useState(false);
  const [busy, setBusy] = useState(false);
  const [mode, setMode] = useState<"before" | "after" | null>(null);
  const [confirm, setConfirm] = useState(false);
  // Plusieurs morceaux choisis dans la bibliothèque : mode « liste » proposé d'abord.
  const [batch, setBatch] = useState(selection.length > 1);
  useEffect(() => setBatch(selection.length > 1), [selection.length]);

  useEffect(() => {
    setDet(null);
    setError(null);
    setMode(null);
    if (!row) return;
    let stale = false;
    setLoading(true);
    void silenceDetect(row.id, thr)
      .then((d) => {
        if (stale) return;
        setDet(d);
        setCursor(Math.max(0, d.keepStartMs - 3000));
      })
      .catch((e) => !stale && setError(errText(t, e)))
      .finally(() => !stale && setLoading(false));
    return () => {
      stale = true;
    };
  }, [row, thr, t]);

  // Fin de l'écoute : un autre morceau lancé dans le lecteur du bas.
  const svc = player.external?.service;
  useEffect(() => {
    if (mode && (!player.playing || (svc !== "silenceBefore" && svc !== "silenceAfter"))) setMode(null);
  }, [player.playing, svc, mode]);

  const listen = async (after: boolean) => {
    if (!row || !det) return;
    if (mode === (after ? "after" : "before")) {
      playerCommand("pause");
      return setMode(null);
    }
    try {
      const from = after ? Math.max(0, Math.min(cursor, det.keepEndMs) - det.keepStartMs) : cursor;
      await silenceListen(row.id, thr, after, from);
      setMode(after ? "after" : "before");
    } catch (e) {
      onToast(errText(t, e), undefined, "error");
    }
  };

  // Position de lecture sur la forme d'onde de l'original.
  const playMs = mode === "before" ? player.positionMs : mode === "after" && det ? player.positionMs + det.keepStartMs : null;

  const apply = async () => {
    if (!row || !det) return;
    setConfirm(false);
    setBusy(true);
    playerCommand("stop");
    setMode(null);
    try {
      const r = await silenceApply(row.id, thr, keep, t("silence.label"));
      onToast(
        t(r.quarantined ? "silence.doneReplaced" : "silence.doneKept", { seconds: (r.removedMs / 1000).toLocaleString(lang, { maximumFractionDigits: 1 }), name: r.fileName }),
        { label: t("silence.show"), run: () => onOpenTrack(r.trackId) },
      );
      const rows = await libraryRows([r.trackId]);
      setRow(rows[0] ?? null);
    } catch (e) {
      onToast(t("silence.failed", { detail: errText(t, e) }), undefined, "error");
    } finally {
      setBusy(false);
    }
  };

  const afterMs = det ? det.keepEndMs - det.keepStartMs : 0;
  const sec = (ms: number) => (ms / 1000).toLocaleString(lang, { maximumFractionDigits: 1 });

  return (
    <div className="tool-view">
      <h1 className="tool-title"><VolumeX size={20} aria-hidden /> {t("nav.silence")}</h1>
      <p className="hint">{t("silence.hint")}</p>
      {selection.length > 1 && (
        <div className="segmented">
          <button aria-pressed={!batch} onClick={() => setBatch(false)}>{t("silence.modeOne")}</button>
          <button aria-pressed={batch} onClick={() => setBatch(true)}>{t("silence.modeMany", { count: selection.length })}</button>
        </div>
      )}
      {batch && selection.length > 1 ? (
        <SilenceBatch ids={selection} onToast={onToast} onOpenTrack={onOpenTrack} onOpenOne={(r) => { setRow(r); setBatch(false); }} />
      ) : (
      <>
      <ToolTrackPicker selection={selection} current={row} onPick={setRow} />
      {row && (
        <div className="tool-row">
          <label className="form-label" htmlFor="sil-thr">{t("silence.threshold")}</label>
          <select id="sil-thr" value={thr} onChange={(e) => setThr(Number(e.target.value))}>
            {THRESHOLDS.map((v) => (
              <option key={v} value={v}>{t(`silence.thresholds.${-v}`)}</option>
            ))}
          </select>
        </div>
      )}
      {loading && <p className="muted">{t("silence.measuring")}</p>}
      {error && <p className="text-error">{error}</p>}
      {det && row && (
        <>
          <p className="tool-summary">
            {t("silence.summary", { lead: sec(det.leadMs), tail: sec(det.tailMs) })}
            {" · "}
            {t("silence.durations", { before: clock(det.durationMs, lang), after: clock(afterMs, lang) })}
          </p>
          <Wave peaks={det.peaks} durationMs={det.durationMs} cutStart={det.keepStartMs} cutEnd={det.keepEndMs} cursor={cursor} playMs={playMs} onSeek={setCursor} />
          <input
            className="tool-range"
            type="range"
            min={0}
            max={Math.round(det.durationMs)}
            step={100}
            value={Math.round(cursor)}
            onChange={(e) => setCursor(Number(e.target.value))}
            aria-label={t("silence.cursor")}
          />
          <div className="tool-row">
            <span className="tabular small">{t("silence.at", { time: clock(cursor, lang) })}</span>
            <span style={{ flex: 1 }} />
            <button className="btn" onClick={() => void listen(false)}>
              {mode === "before" ? <Pause size={14} aria-hidden /> : <Play size={14} aria-hidden />} {t("silence.listenBefore")}
            </button>
            <button className="btn" disabled={!!det.unsupported || det.nothing} onClick={() => void listen(true)}>
              {mode === "after" ? <Pause size={14} aria-hidden /> : <Play size={14} aria-hidden />} {t("silence.listenAfter")}
            </button>
            {mode && (
              <button className="btn" onClick={() => { playerCommand("stop"); setMode(null); }} aria-label={t("silence.stop")}>
                <Square size={14} aria-hidden />
              </button>
            )}
          </div>
          <p className="hint small">{t("silence.legend")}</p>
          {det.unsupported ? (
            <p className="text-warning">{t("silence.unsupported", { format: det.format.toUpperCase() })}</p>
          ) : det.nothing ? (
            <p className="muted">{t("silence.nothing")}</p>
          ) : (
            <>
              {det.inRekordbox && !keep && <p className="text-warning small">{t("silence.rekordbox")}</p>}
              <label className="check-line">
                <input type="checkbox" checked={keep} onChange={(e) => setKeep(e.target.checked)} />
                {t("silence.keepOriginal")}
              </label>
              <div className="tool-row">
                <button className="btn btn-primary" disabled={busy || !row.online} onClick={() => setConfirm(true)}>
                  <Check size={16} aria-hidden /> {keep ? t("silence.applyKeep") : t("silence.applyReplace")}
                </button>
                {busy && <span className="muted small">{t("silence.working")}</span>}
              </div>
            </>
          )}
        </>
      )}
      {confirm && det && row && (
        <Modal
          title={t("silence.confirmTitle")}
          onClose={() => setConfirm(false)}
          footer={
            <>
              <button className="btn" onClick={() => setConfirm(false)}>{t("common.cancel")}</button>
              <button className="btn btn-primary" autoFocus onClick={() => void apply()}>{keep ? t("silence.applyKeep") : t("silence.applyReplace")}</button>
            </>
          }
        >
          <p>{t("silence.confirmText", { lead: sec(det.keepStartMs), tail: sec(det.durationMs - det.keepEndMs), name: row.fileName })}</p>
          <p className="hint">{keep ? t("silence.confirmKeep") : t("silence.confirmReplace")}</p>
        </Modal>
      )}
      </>
      )}
    </div>
  );
}

// =====================================================================
// Structure
// =====================================================================

const KINDS: Section["kind"][] = ["intro", "build", "drop", "break", "outro", "main"];
const HOT = ["A", "B", "C", "D", "E", "F", "G", "H"];

export function StructureView({ selection, player, onToast }: { selection: number[]; player: PlayerState; onToast: Toast }) {
  const { t, i18n } = useTranslation();
  const lang = i18n.language;
  const [row, setRow] = useState<TrackRow | null>(null);
  const [st, setSt] = useState<Structure | null | undefined>(undefined);
  const [draft, setDraft] = useState<Structure | null>(null);
  const [busy, setBusy] = useState(false);
  const [cursor, setCursor] = useState(0);
  const [tick, setTick] = useState(0);
  const [peaks, setPeaks] = useState<number[]>([]);
  useEffect(() => onEvent("library:changed", () => setTick((n) => n + 1)), []);
  useEffect(() => {
    setPeaks([]);
    if (row) void waveform(row.id).then((p) => setPeaks(p ?? [])).catch(() => {});
  }, [row]);

  useEffect(() => {
    setSt(undefined);
    setDraft(null);
    if (!row) return;
    let stale = false;
    void structureGet(row.id)
      .then((s) => {
        if (stale) return;
        setSt(s);
        setDraft((d) => d ?? (s ? structuredClone(s) : null));
      })
      .catch(() => !stale && setSt(null));
    return () => {
      stale = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [row]);
  // Une analyse terminée ailleurs : relue si rien n'est en cours de modification.
  useEffect(() => {
    if (!row || tick === 0) return;
    void structureGet(row.id).then((s) => {
      setSt(s);
      setDraft((d) => (d && st && JSON.stringify(d) !== JSON.stringify(st) ? d : s ? structuredClone(s) : null));
    });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tick]);

  const dirty = useMemo(() => !!draft && !!st && JSON.stringify(draft) !== JSON.stringify(st), [draft, st]);
  const playing = row != null && player.trackId === row.id && !player.external;
  const playMs = playing ? player.positionMs : null;
  const barMs = draft ? (60_000 / draft.bpm) * 4 : 1;
  const barAt = (ms: number) => (draft ? Math.max(0, Math.round((ms - draft.firstBeatMs) / barMs)) : 0);

  const listenAt = async (ms: number) => {
    if (!row) return;
    try {
      if (!playing) await playerLoad(row.id, true);
      playerCommand("seek", Math.max(0, ms));
      if (playing && !player.playing) playerCommand("play");
    } catch (e) {
      onToast(errText(t, e), undefined, "error");
    }
  };

  const analyze = async () => {
    if (!row) return;
    setBusy(true);
    try {
      const s = await structureReset(row.id);
      setSt(s);
      setDraft(structuredClone(s));
    } catch (e) {
      onToast(errText(t, e), undefined, "error");
    } finally {
      setBusy(false);
    }
  };
  const save = async () => {
    if (!row || !draft) return;
    setBusy(true);
    try {
      const s = await structureSave(row.id, draft);
      setSt(s);
      setDraft(structuredClone(s));
      onToast(t("structureTool.saved"));
    } catch (e) {
      onToast(errText(t, e), undefined, "error");
    } finally {
      setBusy(false);
    }
  };

  const patch = (p: Partial<Structure>) => draft && setDraft({ ...draft, ...p });
  const setSection = (i: number, p: Partial<Section>) => draft && setDraft({ ...draft, sections: draft.sections.map((s, k) => (k === i ? { ...s, ...p } : s)) });
  const setCue = (i: number, p: Partial<Cue>) => draft && setDraft({ ...draft, cues: draft.cues.map((c, k) => (k === i ? { ...c, ...p } : c)) });
  const cueName = (n: string) => t(`structureTool.cueNames.${n}`, { defaultValue: n });

  return (
    <div className="tool-view">
      <h1 className="tool-title"><Layers size={20} aria-hidden /> {t("nav.structure")}</h1>
      <p className="hint">{t("structureTool.hint")}</p>
      <ToolTrackPicker selection={selection} current={row} onPick={setRow} />
      {row && st === null && (
        <div className="tool-row">
          <span className="muted">{t("structureTool.none")}</span>
          <button className="btn btn-primary" disabled={busy || !row.online} onClick={() => void analyze()}>{busy ? t("structureTool.analyzing") : t("structureTool.analyze")}</button>
        </div>
      )}
      {row && draft && (
        <>
          <div className="tool-row">
            {st?.edited ? <span className="badge">{t("structureTool.editedBadge")}</span> : <span className="muted small">{t("structureTool.autoBadge")}</span>}
            <span style={{ flex: 1 }} />
            <button className="btn" disabled={busy || !row.online} onClick={() => void analyze()} title={t("structureTool.resetHint")}>
              <RotateCcw size={14} aria-hidden /> {t("structureTool.reset")}
            </button>
            <button className="btn" disabled={!dirty || busy} onClick={() => st && setDraft(structuredClone(st))}>{t("structureTool.undo")}</button>
            <button className="btn btn-primary" disabled={!dirty || busy} onClick={() => void save()}>
              <Save size={14} aria-hidden /> {t("structureTool.save")}
            </button>
          </div>
          <SectionsBar st={draft} />
          <Wave
            peaks={peaks}
            durationMs={draft.durationMs}
            cursor={cursor}
            playMs={playMs}
            onSeek={(ms) => {
              setCursor(ms);
              void listenAt(ms);
            }}
            markers={draft.cues.map((c) => ({ ms: c.ms, label: `${c.hot != null ? HOT[c.hot] + " · " : ""}${cueName(c.name)}`, hot: c.hot != null }))}
          />
          <div className="tool-row">
            <span className="tabular small">{t("silence.at", { time: clock(playMs ?? cursor, lang) })} · {t("structureTool.barAt", { bar: barAt(playMs ?? cursor) + 1 })}</span>
            <span style={{ flex: 1 }} />
            <button className="btn" onClick={() => (playing && player.playing ? playerCommand("pause") : void listenAt(cursor))}>
              {playing && player.playing ? <Pause size={14} aria-hidden /> : <Play size={14} aria-hidden />} {playing && player.playing ? t("review.pause") : t("structureTool.listen")}
            </button>
          </div>

          <h3 className="detail-section">{t("structureTool.grid")}</h3>
          <div className="tool-grid">
            <label>
              {t("structureTool.bpm")}
              <NumInput value={draft.bpm} min={40} max={250} step={0.01} label={t("structureTool.bpm")} onChange={(v) => patch({ bpm: v })} />
            </label>
            <label>
              {t("structureTool.firstBeat")}
              <NumInput value={draft.firstBeatMs / 1000} min={0} max={draft.durationMs / 1000} step={0.001} label={t("structureTool.firstBeat")} onChange={(v) => patch({ firstBeatMs: v * 1000 })} />
            </label>
            <button className="btn btn-small" disabled={playMs == null && cursor === 0} onClick={() => patch({ firstBeatMs: playMs ?? cursor })}>{t("structureTool.firstBeatHere")}</button>
          </div>

          <h3 className="detail-section">{t("structureTool.sections")}</h3>
          <table className="tool-table">
            <thead>
              <tr>
                <th>{t("structureTool.kind")}</th>
                <th>{t("structureTool.startBar")}</th>
                <th>{t("structureTool.bars")}</th>
                <th>{t("structureTool.time")}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {draft.sections.map((s, i) => (
                <tr key={i}>
                  <td>
                    <select value={s.kind} onChange={(e) => setSection(i, { kind: e.target.value as Section["kind"] })} aria-label={t("structureTool.kind")}>
                      {KINDS.map((k) => (
                        <option key={k} value={k}>{t(`prep.sections.${k}`)}</option>
                      ))}
                    </select>
                  </td>
                  <td><NumInput value={s.startBar + 1} min={1} max={Math.max(1, draft.bars)} step={1} label={t("structureTool.startBar")} onChange={(v) => setSection(i, { startBar: v - 1 })} /></td>
                  <td><NumInput value={s.bars} min={1} max={Math.max(1, draft.bars)} step={1} label={t("structureTool.bars")} onChange={(v) => setSection(i, { bars: v })} /></td>
                  <td className="tabular small">
                    <button className="btn btn-small" onClick={() => { const ms = draft.firstBeatMs + s.startBar * barMs; setCursor(ms); void listenAt(ms); }} title={t("structureTool.listen")}>
                      <Play size={12} aria-hidden /> {clock(draft.firstBeatMs + s.startBar * barMs, lang)}
                    </button>
                  </td>
                  <td>
                    <button className="btn btn-small" aria-label={t("structureTool.remove")} onClick={() => setDraft({ ...draft, sections: draft.sections.filter((_, k) => k !== i) })}>
                      <Trash2 size={12} aria-hidden />
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <button
            className="btn btn-small"
            onClick={() => {
              const at = barAt(playMs ?? cursor);
              setDraft({ ...draft, sections: [...draft.sections, { kind: "main" as const, startBar: at, bars: 8, startMs: 0, endMs: 0 }].sort((a, b) => a.startBar - b.startBar) });
            }}
          >
            <Plus size={12} aria-hidden /> {t("structureTool.addSection")}
          </button>

          <h3 className="detail-section">{t("structureTool.cues")}</h3>
          <table className="tool-table">
            <thead>
              <tr>
                <th>{t("structureTool.cueType")}</th>
                <th>{t("structureTool.cueName")}</th>
                <th>{t("structureTool.time")}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {draft.cues.map((c, i) => (
                <tr key={i}>
                  <td>
                    <select value={c.hot ?? -1} onChange={(e) => setCue(i, { hot: Number(e.target.value) < 0 ? null : Number(e.target.value) })} aria-label={t("structureTool.cueType")}>
                      <option value={-1}>{t("structureTool.memory")}</option>
                      {HOT.map((h, k) => (
                        <option key={h} value={k}>{t("structureTool.hot", { letter: h })}</option>
                      ))}
                    </select>
                  </td>
                  <td>
                    <input className="text-input" value={cueName(c.name)} onChange={(e) => setCue(i, { name: e.target.value })} aria-label={t("structureTool.cueName")} />
                  </td>
                  <td className="tool-cell-time">
                    <NumInput value={c.ms / 1000} min={0} max={draft.durationMs / 1000} step={0.01} label={t("structureTool.time")} onChange={(v) => setCue(i, { ms: v * 1000 })} />
                    <button className="btn btn-small" onClick={() => { setCursor(c.ms); void listenAt(c.ms); }} aria-label={t("structureTool.listen")}><Play size={12} aria-hidden /></button>
                    <button className="btn btn-small" disabled={playMs == null} onClick={() => playMs != null && setCue(i, { ms: playMs })}>{t("structureTool.here")}</button>
                  </td>
                  <td>
                    <button className="btn btn-small" aria-label={t("structureTool.remove")} onClick={() => setDraft({ ...draft, cues: draft.cues.filter((_, k) => k !== i) })}>
                      <Trash2 size={12} aria-hidden />
                    </button>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <button className="btn btn-small" onClick={() => setDraft({ ...draft, cues: [...draft.cues, { hot: null, name: t("structureTool.newCue"), ms: playMs ?? cursor }].sort((a, b) => a.ms - b.ms) })}>
            <Plus size={12} aria-hidden /> {t("structureTool.addCue")}
          </button>

          <h3 className="detail-section">{t("structureTool.tempoChanges")}</h3>
          <p className="hint small">{t("structureTool.tempoHint")}</p>
          {(draft.tempoChanges ?? []).length > 0 && (
            <table className="tool-table">
              <thead>
                <tr>
                  <th>{t("structureTool.time")}</th>
                  <th>{t("structureTool.newBpm")}</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {(draft.tempoChanges ?? []).map((c, i) => {
                  const setTc = (p: Partial<{ atMs: number; bpm: number }>) =>
                    setDraft({ ...draft, tempoChanges: (draft.tempoChanges ?? []).map((x, k) => (k === i ? { ...x, ...p } : x)) });
                  return (
                    <tr key={i}>
                      <td className="tool-cell-time">
                        <NumInput value={c.atMs / 1000} min={0} max={draft.durationMs / 1000} step={0.01} label={t("structureTool.time")} onChange={(v) => setTc({ atMs: v * 1000 })} />
                        <button className="btn btn-small" onClick={() => { setCursor(c.atMs); void listenAt(c.atMs); }} aria-label={t("structureTool.listen")}><Play size={12} aria-hidden /></button>
                        <button className="btn btn-small" disabled={playMs == null} onClick={() => playMs != null && setTc({ atMs: playMs })}>{t("structureTool.here")}</button>
                      </td>
                      <td>
                        <NumInput value={c.bpm} min={40} max={250} step={0.01} label={t("structureTool.newBpm")} onChange={(v) => setTc({ bpm: v })} />
                      </td>
                      <td>
                        <button className="btn btn-small" aria-label={t("structureTool.remove")} onClick={() => setDraft({ ...draft, tempoChanges: (draft.tempoChanges ?? []).filter((_, k) => k !== i) })}>
                          <Trash2 size={12} aria-hidden />
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
          <button
            className="btn btn-small"
            onClick={() =>
              setDraft({ ...draft, tempoChanges: [...(draft.tempoChanges ?? []), { atMs: playMs ?? cursor, bpm: draft.bpm }].sort((x, y) => x.atMs - y.atMs) })
            }
          >
            <Plus size={12} aria-hidden /> {t("structureTool.addTempo")}
          </button>
          <p className="hint small">{t("structureTool.rekordboxHint")}</p>
        </>
      )}
    </div>
  );
}
