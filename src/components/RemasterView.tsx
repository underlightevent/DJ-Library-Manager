import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { FileDown, Info, Play, RotateCcw, Save, Scissors, Square, Trash2, WandSparkles } from "lucide-react";
import { getSettings, isCoreError, setSetting } from "../core/api";
import { SpectrumPanel } from "./SpectrumPanel";
import { EQ_COLORS, EqGraph, useCompare } from "./EqGraph";
import { Knob } from "./Knob";
import { toSixBands, SIX_BANDS } from "../core/eqcurve";
import { structureGet } from "../core/prep";
import { libraryRows, type TrackRow } from "../core/library";
import { playerCommand } from "../core/player";
import {
  DEFAULT_SETTINGS,
  PRESETS,
  remasterAb,
  remasterAuto,
  remasterBatch,
  remasterExport,
  EXPORT_FORMATS,
  type ExportFormat,
  remasterGet,
  remasterLevel,
  remasterListen,
  remasterUpdate,
  parseUserPresets,
  type Prepared,
  type RemasterSettings,
  type UserPreset,
} from "../core/remaster";

interface Props {
  selection: number[];
  /** Morceau en cours dans le lecteur du bas (pour savoir si l'écoute Remaster joue). */
  playingId: number | null;
  onToast: (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
  onOpenTrack: (id: number) => void;
}


const decimals = (step: number) => (String(step).split(".")[1] ?? "").length;

/** Champ chiffré : la saisie est validée à Entrée ou en quittant le champ (ramenée dans les bornes). */
export function NumInput(p: { value: number; min: number; max: number; step: number; disabled?: boolean; label: string; onChange: (v: number) => void }) {
  const { i18n } = useTranslation();
  const d = decimals(p.step);
  // Virgule décimale en français.
  const shown = p.value.toFixed(d).replace(".", i18n.language.startsWith("fr") ? "," : ".");
  const [draft, setDraft] = useState<string | null>(null);
  const commit = () => {
    if (draft == null) return;
    const v = Number(draft.replace(",", "."));
    setDraft(null);
    if (!Number.isFinite(v)) return;
    const k = Math.round(v / p.step) * p.step;
    p.onChange(Number(Math.min(p.max, Math.max(p.min, k)).toFixed(d)));
  };
  return (
    <input
      className="rm-num tabular"
      type="text"
      inputMode="decimal"
      aria-label={p.label}
      disabled={p.disabled}
      value={draft ?? shown}
      onChange={(e) => setDraft(e.target.value)}
      onBlur={commit}
      onKeyDown={(e) => {
        if (e.key === "Enter") commit();
        if (e.key === "Escape") setDraft(null);
        if (e.key === "ArrowUp" || e.key === "ArrowDown") {
          e.preventDefault();
          const base = draft != null ? Number(draft.replace(",", ".")) || p.value : p.value;
          const k = base + (e.key === "ArrowUp" ? p.step : -p.step) * (e.shiftKey ? 10 : 1);
          setDraft(null);
          p.onChange(Number(Math.min(p.max, Math.max(p.min, k)).toFixed(d)));
        }
      }}
    />
  );
}

/** 83,4 s → « 1:23,4 ». */
function clock(sec: number, lang: string) {
  const m = Math.floor(sec / 60);
  const r = sec - m * 60;
  return `${m}:${r.toLocaleString(lang, { minimumIntegerDigits: 2, minimumFractionDigits: 1, maximumFractionDigits: 1 })}`;
}

/** Écran Remaster : réglages, écoute avant / après au même volume, export WAV. */
export function RemasterView({ selection, playingId, onToast, onOpenTrack }: Props) {
  const { t, i18n } = useTranslation();
  const id = selection[0] ?? null;
  const [row, setRow] = useState<TrackRow | null>(null);
  const [s, setS] = useState<RemasterSettings>(DEFAULT_SETTINGS);
  const [preset, setPreset] = useState<string>("auto");
  const [prep, setPrep] = useState<Prepared | null>(null);
  const [listening, setListening] = useState(false);
  const [bypass, setBypass] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const levelTimer = useRef<number | undefined>(undefined);
  const [userPresets, setUserPresets] = useState<UserPreset[]>([]);
  const [naming, setNaming] = useState<string | null>(null);
  const [band, setBand1] = useState<number | null>(0);

  useEffect(() => {
    void getSettings().then((v) => setUserPresets(parseUserPresets(v.remaster_presets)));
  }, []);
  const saveUserPresets = async (list: UserPreset[]) => {
    setUserPresets(list);
    await setSetting("remaster_presets", JSON.stringify(list));
  };

  const errText = (e: unknown) => (isCoreError(e) ? t(`errors.${e.code}`, { defaultValue: e.detail }) : t("errors.internal"));
  const nf = (v: number, d = 1) => v.toLocaleString(i18n.language, { maximumFractionDigits: d, minimumFractionDigits: d });

  // Morceau choisi : ses informations et ses derniers réglages.
  useEffect(() => {
    setPrep(null);
    setListening(false);
    if (id == null) return setRow(null);
    void libraryRows([id]).then((r) => setRow(r[0] ?? null));
    void remasterGet(id).then((saved) => {
      const v = saved ?? DEFAULT_SETTINGS;
      setS({ ...v, bands: toSixBands(v.bands) });
    });
  }, [id]);

  // L'écoute s'arrête si un autre morceau est lancé dans le lecteur.
  useEffect(() => {
    if (listening && playingId !== id) setListening(false);
  }, [playingId, id, listening]);

  /** Changement de réglage : appliqué tout de suite à l'écoute, volume recalculé ensuite. */
  const change = useCallback(
    (raw: RemasterSettings) => {
      const next = { ...raw, bands: toSixBands(raw.bands) };
      setS(next);
      if (!listening || id == null) return;
      remasterUpdate(next);
      window.clearTimeout(levelTimer.current);
      levelTimer.current = window.setTimeout(() => {
        void remasterLevel(id, next).then(setPrep).catch(() => {});
      }, 900);
    },
    [listening, id],
  );
  const set = (patch: Partial<RemasterSettings>) => change({ ...s, ...patch });
  const setBand = (i: number, patch: { gainDb?: number; freq?: number; q?: number }) => change({ ...s, bands: s.bands.map((b, k) => (k === i ? { ...b, ...patch } : b)) });
  const cmp = useCompare(id, s);
  const userPreset = preset.startsWith("user:") ? userPresets.find((p) => p.name === preset.slice(5)) ?? null : null;
  const presetLabel = userPreset ? userPreset.name : t(`remaster.presets.${preset}`, { defaultValue: preset });
  /** La coupe (début / fin) est propre au morceau : un préréglage ne la change pas. */
  const keepTrim = (next: RemasterSettings) => ({ ...next, startS: s.startS, endS: s.endS });

  const applyPreset = async () => {
    if (id == null) return;
    if (userPreset) {
      change(keepTrim(userPreset.settings));
      onToast(t("remaster.presetApplied", { preset: userPreset.name }));
      return;
    }
    setBusy("auto");
    try {
      // Les préréglages intégrés ne touchent ni à la coupe ni aux fondus.
      change({ ...(await remasterAuto(id, preset)), startS: s.startS, endS: s.endS, fadeInS: s.fadeInS, fadeOutS: s.fadeOutS });
      onToast(t("remaster.presetApplied", { preset: presetLabel }));
    } catch (e) {
      onToast(errText(e), undefined, "error");
    } finally {
      setBusy(null);
    }
  };

  const listen = async () => {
    if (id == null) return;
    if (listening) {
      playerCommand("stop");
      setListening(false);
      return;
    }
    setBusy("listen");
    try {
      setPrep(await remasterListen(id, s));
      setListening(true);
      setBypass(false);
    } catch (e) {
      onToast(errText(e), undefined, "error");
    } finally {
      setBusy(null);
    }
  };

  const toggleAb = (v: boolean) => {
    setBypass(v);
    remasterAb(v);
  };

  // Format d'export, gardé d'une session à l'autre (préférence d'affichage seulement).
  const [format, setFormatState] = useState<ExportFormat>(() => {
    try {
      const f = localStorage.getItem("remaster.format") as ExportFormat | null;
      return f && EXPORT_FORMATS.includes(f) ? f : "wav";
    } catch {
      return "wav";
    }
  });
  const setFormat = (f: ExportFormat) => {
    setFormatState(f);
    try {
      localStorage.setItem("remaster.format", f);
    } catch {
      /* sans importance */
    }
  };

  const exportWav = async () => {
    if (id == null) return;
    setBusy("export");
    try {
      const r = await remasterExport(id, s, format);
      onToast(t("remaster.exported", { name: r.fileName, lufs: nf(r.lufs), peak: nf(r.peakDb) }), { label: t("remaster.open"), run: () => onOpenTrack(r.trackId) });
    } catch (e) {
      onToast(errText(e), undefined, "error");
    } finally {
      setBusy(null);
    }
  };

  const savePreset = async () => {
    const name = (naming ?? "").trim();
    if (!name) return setNaming(null);
    const settings = { ...s, startS: 0, endS: 0 };
    await saveUserPresets([...userPresets.filter((p) => p.name !== name), { name, settings }].sort((a, b) => a.name.localeCompare(b.name)));
    setPreset(`user:${name}`);
    setNaming(null);
    onToast(t("remaster.presetSaved", { name }));
  };

  const deletePreset = async () => {
    if (!userPreset) return;
    const before = userPresets;
    await saveUserPresets(userPresets.filter((p) => p.name !== userPreset.name));
    setPreset("auto");
    onToast(t("remaster.presetDeleted", { name: userPreset.name }), { label: t("remaster.undo"), run: () => void saveUserPresets(before) });
  };

  const batch = async () => {
    const ok = await remasterBatch(selection, preset, userPreset ? userPreset.settings : null, format);
    onToast(ok ? t("remaster.batchStarted", { count: selection.length }) : t("remaster.batchRunning"));
  };

  if (id == null) {
    return (
      <div className="settings remaster">
        <h1>{t("nav.remaster")}</h1>
        <div className="empty small-empty">
          <WandSparkles size={36} strokeWidth={1.5} className="empty-icon" aria-hidden />
          <p>{t("remaster.pick")}</p>
        </div>
        <p className="note-info small"><Info size={14} aria-hidden /> {t("remaster.limits")}</p>
      </div>
    );
  }

  const dur = row?.durationMs ? Math.floor(row.durationMs / 100) / 10 : 0;
  const maxT = Math.max(dur, s.startS, s.endS, 1);
  const keptS = Math.max(0, (s.endS > 0 ? s.endS : dur) - s.startS);

  return (
    <div className="settings remaster">
      <h1>{t("nav.remaster")}</h1>
      <p className="rm-track">
        <strong>{row?.title ?? row?.fileName ?? "…"}</strong>
        {row?.version && <span className="muted"> ({row.version})</span>}
        <span className="muted"> — {row?.artists.join(", ")}</span>
        {selection.length > 1 && <span className="muted small"> · {t("remaster.firstOfSelection", { count: selection.length })}</span>}
      </p>

      <div className="folder-actions rm-transport">
        <button className="btn btn-primary" disabled={busy != null} onClick={() => void listen()}>
          {listening ? <Square size={16} aria-hidden /> : <Play size={16} aria-hidden />} {busy === "listen" ? t("remaster.preparing") : listening ? t("remaster.stop") : t("remaster.listen")}
        </button>
        <div className="segmented" role="group" aria-label={t("remaster.ab")}>
          <button aria-pressed={bypass} disabled={!listening} onClick={() => toggleAb(true)}>{t("remaster.before")}</button>
          <button aria-pressed={!bypass} disabled={!listening} onClick={() => toggleAb(false)}>{t("remaster.after")}</button>
        </div>
        {prep && (
          <span className="muted small tabular">
            {t("remaster.levels", { before: nf(prep.beforeLufs), after: nf(prep.afterLufs), peak: nf(prep.afterPeakDb) })}
          </span>
        )}
      </div>
      {listening && <p className="muted small">{t("remaster.abHint")}</p>}

      <div className="folder-actions">
        <label className="chip-select">
          {t("remaster.preset")}
          <select value={preset} onChange={(e) => setPreset(e.target.value)}>
            <optgroup label={t("remaster.builtinPresets")}>
              {PRESETS.map((p) => (
                <option key={p} value={p}>{t(`remaster.presets.${p}`)}</option>
              ))}
            </optgroup>
            {userPresets.length > 0 && (
              <optgroup label={t("remaster.myPresets")}>
                {userPresets.map((p) => (
                  <option key={p.name} value={`user:${p.name}`}>{p.name}</option>
                ))}
              </optgroup>
            )}
          </select>
        </label>
        <button className="btn btn-small" disabled={busy != null} onClick={() => void applyPreset()}>
          <WandSparkles size={14} aria-hidden /> {busy === "auto" ? t("remaster.analyzing") : userPreset ? t("remaster.applyUserPreset") : t("remaster.applyPreset")}
        </button>
        {userPreset && (
          <button className="btn btn-small" onClick={() => void deletePreset()} title={t("remaster.deletePreset")}>
            <Trash2 size={14} aria-hidden /> {t("remaster.deletePreset")}
          </button>
        )}
        <button className="btn btn-small" onClick={() => change({ ...DEFAULT_SETTINGS, startS: s.startS, endS: s.endS })}>
          <RotateCcw size={14} aria-hidden /> {t("remaster.reset")}
        </button>
        {naming == null ? (
          <button className="btn btn-small" onClick={() => setNaming(userPreset?.name ?? "")}>
            <Save size={14} aria-hidden /> {t("remaster.savePreset")}
          </button>
        ) : (
          <span className="rm-naming">
            <input
              autoFocus
              type="text"
              maxLength={60}
              placeholder={t("remaster.presetName")}
              value={naming}
              onChange={(e) => setNaming(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") void savePreset();
                if (e.key === "Escape") setNaming(null);
              }}
            />
            <button className="btn btn-small btn-primary" disabled={!naming.trim()} onClick={() => void savePreset()}>{t("remaster.save")}</button>
            <button className="btn btn-small" onClick={() => setNaming(null)}>{t("remaster.cancel")}</button>
          </span>
        )}
      </div>
      {naming != null && <p className="muted small">{t("remaster.presetHint")}</p>}

      <section className="rm-card rm-eq">
        <div className="rm-card-head">
          <h2>{t("remaster.eq")}</h2>
          <label className="switch">
            <input type="checkbox" checked={s.eqOn} onChange={(e) => set({ eqOn: e.target.checked })} /> {s.eqOn ? t("remaster.on") : t("remaster.off")}
          </label>
          <span className="spacer" />
          <button className="btn btn-small" disabled={!s.eqOn} onClick={() => change({ ...s, bands: SIX_BANDS })}>
            <RotateCcw size={14} aria-hidden /> {t("remaster.eqFlat")}
          </button>
        </div>
        <EqGraph settings={s} data={cmp.data} busy={cmp.busy} selected={band} onSelect={setBand1} onBands={(bands) => change({ ...s, bands })} />
        {cmp.error && <p className="text-error small">{cmp.error}</p>}
        <div className="rm-bands">
          {s.bands.map((b, i) => (
            <button key={i} className={`rm-band-chip${band === i ? " active" : ""}`} onClick={() => setBand1(i)}>
              <span className="rm-band-dot" style={{ background: EQ_COLORS[i] }}>{i + 1}</span>
              <span className="small">{b.freq >= 1000 ? `${nf(b.freq / 1000)} kHz` : `${Math.round(b.freq)} Hz`}</span>
              <span className={`small tabular ${Math.abs(b.gainDb) < 0.05 ? "muted" : ""}`}>{b.gainDb > 0 ? "+" : ""}{nf(b.gainDb)} dB</span>
            </button>
          ))}
        </div>
        {(() => {
          const b = band != null ? s.bands[band] : null;
          if (!b || band == null) return null;
          return (
            <div className="rm-knobs">
              <span className="rm-knobs-title"><span className="rm-band-dot" style={{ background: EQ_COLORS[band] }}>{band + 1}</span> {t(`remaster.bandKinds.${b.kind}`)}</span>
              <Knob label={t("remaster.freq")} value={b.freq} min={20} max={20000} step={1} def={SIX_BANDS[band].freq} unit="Hz" log disabled={!s.eqOn} onChange={(v) => setBand(band, { freq: v })} />
              <Knob label={t("remaster.gain")} value={b.gainDb} min={-12} max={12} step={0.1} def={0} unit="dB" disabled={!s.eqOn} onChange={(v) => setBand(band, { gainDb: v })} />
              {b.kind === "peak" && <Knob label={t("remaster.q")} value={b.q} min={0.2} max={8} step={0.01} def={1} log disabled={!s.eqOn} onChange={(v) => setBand(band, { q: v })} />}
              <Knob label={t("remaster.highpass")} value={s.highpassHz} min={0} max={200} step={1} def={25} unit="Hz" onChange={(v) => set({ highpassHz: v })} />
            </div>
          );
        })()}
      </section>

      <div className="rm-grid">
        <section className="rm-card">
          <h2>{t("remaster.stereo")}</h2>
          <div className="rm-knobs">
            <Knob label={t("remaster.width")} value={Math.round(s.width * 100)} min={0} max={150} step={1} def={100} unit="%" onChange={(v) => set({ width: v / 100 })} />
            <Knob label={t("remaster.monoBass")} value={s.monoBassHz} min={0} max={300} step={1} def={0} unit="Hz" onChange={(v) => set({ monoBassHz: v })} />
          </div>
          <label className="checks">
            <span><input type="checkbox" checked={s.width === 0} onChange={(e) => set({ width: e.target.checked ? 0 : 1 })} /> {t("remaster.fullMono")}</span>
          </label>
          <p className="muted small">{t("remaster.stereoHint")}</p>
        </section>

        <section className="rm-card">
          <div className="rm-card-head">
            <h2>{t("remaster.comp")}</h2>
            <label className="switch">
              <input type="checkbox" checked={s.compOn} onChange={(e) => set({ compOn: e.target.checked })} /> {s.compOn ? t("remaster.on") : t("remaster.off")}
            </label>
          </div>
          <div className="rm-knobs">
            <Knob label={t("remaster.threshold")} value={s.thresholdDb} min={-60} max={0} step={0.1} def={-18} unit="dB" disabled={!s.compOn} onChange={(v) => set({ thresholdDb: v })} />
            <Knob label={t("remaster.ratio")} value={s.ratio} min={1} max={20} step={0.05} def={2} unit=": 1" log disabled={!s.compOn} onChange={(v) => set({ ratio: v })} />
            <Knob label={t("remaster.attack")} value={s.attackMs} min={0.1} max={200} step={0.1} def={20} unit="ms" log disabled={!s.compOn} onChange={(v) => set({ attackMs: v })} />
            <Knob label={t("remaster.release")} value={s.releaseMs} min={10} max={2000} step={1} def={200} unit="ms" log disabled={!s.compOn} onChange={(v) => set({ releaseMs: v })} />
            <Knob label={t("remaster.makeup")} value={s.makeupDb} min={-12} max={24} step={0.1} def={0} unit="dB" disabled={!s.compOn} onChange={(v) => set({ makeupDb: v })} />
          </div>
        </section>

        <section className="rm-card">
          <h2>{t("remaster.loudness")}</h2>
          <div className="rm-knobs">
            <Knob label={t("remaster.target")} value={s.targetLufs ?? -9} min={-30} max={-4} step={0.1} def={-9} unit="LUFS" disabled={s.targetLufs == null} onChange={(v) => set({ targetLufs: v })} />
            <Knob label={t("remaster.ceiling")} value={s.ceilingDb} min={-6} max={0} step={0.05} def={-1} unit="dB" disabled={!s.limiterOn} onChange={(v) => set({ ceilingDb: v })} />
          </div>
          <label className="checks">
            <span><input type="checkbox" checked={s.targetLufs != null} onChange={(e) => set({ targetLufs: e.target.checked ? -9 : null })} /> {t("remaster.targetOn")}</span>
          </label>
          <label className="checks">
            <span><input type="checkbox" checked={s.limiterOn} onChange={(e) => set({ limiterOn: e.target.checked })} /> {t("remaster.limiter")}</span>
          </label>
          <p className="muted small">{t("remaster.loudnessHint")}</p>
        </section>

        <section className="rm-card">
          <h2><Scissors size={16} aria-hidden /> {t("remaster.trim")}</h2>
          <div className="rm-fields">
            {(
              [
                ["start", s.startS, (v: number) => set({ startS: v, endS: s.endS > 0 && s.endS <= v ? 0 : s.endS })],
                ["end", s.endS > 0 ? s.endS : dur, (v: number) => set({ endS: v >= dur || v <= s.startS ? 0 : v })],
                ["fadeIn", s.fadeInS, (v: number) => set({ fadeInS: v })],
                ["fadeOut", s.fadeOutS, (v: number) => set({ fadeOutS: v })],
              ] as [string, number, (v: number) => void][]
            ).map(([k, v, on]) => (
              <label key={k} className="chip-select">
                {t(`remaster.${k}`)}
                <NumInput label={t(`remaster.${k}`)} value={v} min={0} max={k.startsWith("fade") ? 30 : maxT} step={0.1} onChange={on} /> s
              </label>
            ))}
          </div>
          <p className="muted small tabular">
            {t("remaster.kept", { from: clock(s.startS, i18n.language), to: s.endS > 0 ? clock(s.endS, i18n.language) : t("remaster.toEnd"), len: clock(keptS, i18n.language) })}
          </p>
          <div className="folder-actions">
            <button
              className="btn btn-small"
              onClick={async () => {
                const st = await structureGet(id).catch(() => null);
                if (!st) return onToast(t("prep.silencesUnknown"));
                const lead = Math.floor(st.leadSilenceMs / 100) / 10;
                const tail = st.tailSilenceMs >= 300 ? Math.floor((st.durationMs - st.tailSilenceMs + 200) / 100) / 10 : 0;
                set({ startS: lead >= 0.2 ? lead : s.startS, endS: tail > 0 ? tail : s.endS });
                onToast(t("prep.silencesCut", { lead: lead.toLocaleString(i18n.language), tail: (st.tailSilenceMs / 1000).toLocaleString(i18n.language, { maximumFractionDigits: 1 }) }));
              }}
            >
              <Scissors size={14} aria-hidden /> {t("prep.cutSilences")}
            </button>
          </div>
          <p className="muted small">{t("remaster.trimHint")}</p>
        </section>
      </div>

      <details className="rm-details">
        <summary>{t("remaster.detailsTitle")}</summary>
        <SpectrumPanel id={id} settings={s} external={{ data: cmp.data, busy: cmp.busy }} />
      </details>

      <div className="folder-actions rm-export">
        <label className="rm-format">
          {t("remaster.format")}
          <select className="text-input" value={format} onChange={(e) => setFormat(e.target.value as ExportFormat)} disabled={busy != null}>
            {EXPORT_FORMATS.map((f) => (
              <option key={f} value={f}>{t(`remaster.formats.${f}`)}</option>
            ))}
            <option value="mp3" disabled>{t("remaster.formats.mp3")}</option>
          </select>
        </label>
        <button className="btn btn-primary" disabled={busy != null} onClick={() => void exportWav()}>
          <FileDown size={16} aria-hidden /> {busy === "export" ? t("remaster.exporting") : t("remaster.exportAs", { format: format.toUpperCase() })}
        </button>
        {selection.length > 1 && (
          <button className="btn" disabled={busy != null} onClick={() => void batch()}>
            <WandSparkles size={16} aria-hidden /> {t("remaster.batch", { count: selection.length, preset: presetLabel })}
          </button>
        )}
      </div>
      <p className="note-info small"><Info size={14} aria-hidden /> {t("remaster.exportHint")}</p>
      <p className="note-info small"><Info size={14} aria-hidden /> {t("remaster.limits")}</p>
    </div>
  );
}
