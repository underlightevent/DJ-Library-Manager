import { askConfirm } from "../core/dialogs";
import { useEffect, useMemo, useState } from "react";
import { useTranslation } from "react-i18next";
import { Download, Keyboard, RotateCcw, Upload, X } from "lucide-react";
import { Modal } from "./Modal";
import { HelpTip } from "./HelpUi";
import { ACTIONS, TOOLS, descKeyOf, labelKeyOf, type ActionDef, type Tool } from "../core/actions";
import {
  IS_MAC,
  activeTools,
  bindingsOf,
  comboFromEvent,
  conflictOf,
  currentOverrides,
  formatCombo,
  normalizeCombo,
  overridesJson,
  reservedReason,
  setCapturing,
  useShortcutsVersion,
} from "../core/keys";
import { pickSave } from "../core/rekordbox";
import { pickTextFile, readTextFile, writeTextFile } from "../core/files";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

/** Noms des touches traduits. */
export function useKeyNames(): Record<string, string> {
  const { t } = useTranslation();
  return useMemo(
    () => Object.fromEntries(["Space", "Enter", "Escape", "Delete", "Backspace", "Home", "End", "PageUp", "PageDown", "Shift", "MediaPlayPause", "MediaTrackNext", "MediaTrackPrevious", "Tab"].map((k) => [k, t(`shortcuts.keys.${k}`)])),
    [t],
  );
}

/** Texte d'un raccourci non modifiable (« Mod+A » → « Ctrl+A », « Enter » → « Entrée »). */
function fixedText(fixed: string, names: Record<string, string>): string {
  return /^[A-Za-z+]+$/.test(fixed.replace(/\//g, "")) ? formatCombo(normalizeCombo(fixed), names) : fixed;
}

/** Texte du premier raccourci d'une action (« » s'il n'en a pas). Suit les modifications. */
export function useShortcutText(): (id: string) => string {
  useShortcutsVersion();
  const names = useKeyNames();
  return (id: string) => {
    const b = bindingsOf(id)[0];
    return b ? formatCombo(b, names) : "";
  };
}

/** Réglages › Raccourcis clavier. */
export function ShortcutsSettings({ values, onSettingChange, onToast }: { values: Record<string, string>; onSettingChange: (k: string, v: string) => void; onToast: Toast }) {
  const { t } = useTranslation();
  useShortcutsVersion();
  const names = useKeyNames();
  const [q, setQ] = useState("");
  const [recording, setRecording] = useState<{ id: string; slot: number } | null>(null);
  const [pending, setPending] = useState<{ id: string; slot: number; combo: string; other: ActionDef } | null>(null);
  useEffect(() => {
    setCapturing(recording != null);
    return () => setCapturing(false);
  }, [recording]);
  const save = (o: Record<string, string[]>) => onSettingChange("shortcuts", overridesJson(o));
  const setBinding = (id: string, slot: number, combo: string | null, replaceIn?: ActionDef) => {
    const o: Record<string, string[]> = { ...currentOverrides() };
    const cur = [...bindingsOf(id)];
    if (combo) cur[slot] = combo;
    else cur.splice(slot, 1);
    o[id] = cur.filter(Boolean).slice(0, 2);
    if (replaceIn) o[replaceIn.id] = bindingsOf(replaceIn.id).filter((c) => c !== combo);
    save(o);
  };
  const reset = (ids: string[]) => {
    const o = { ...currentOverrides() };
    for (const id of ids) delete o[id];
    save(o);
  };
  const onRecord = (e: React.KeyboardEvent) => {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return setRecording(null);
    if (e.key === "Backspace") {
      setBinding(recording.id, recording.slot, null);
      return setRecording(null);
    }
    const combo = comboFromEvent(e.nativeEvent);
    if (!combo) return;
    const why = reservedReason(combo);
    if (why) {
      onToast(t(`shortcuts.reserved.${why}`, { combo: formatCombo(combo, names) }), undefined, "error");
      return setRecording(null);
    }
    const other = conflictOf(recording.id, combo);
    setRecording(null);
    if (other) return setPending({ ...recording, combo, other });
    setBinding(recording.id, recording.slot, combo);
  };
  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const needle = fold(q.trim());
  const comboNeedle = q.includes("+") || q.length === 1 ? normalizeCombo(q.replace(/cmd|⌘/i, "Mod").replace(/ctrl/i, IS_MAC ? "Ctrl" : "Mod")) : "";
  const match = (a: ActionDef) =>
    !needle ||
    fold(t(labelKeyOf(a))).includes(needle) ||
    fold(t(descKeyOf(a))).includes(needle) ||
    bindingsOf(a.id).some((c) => fold(formatCombo(c, names)).includes(needle) || (comboNeedle && c === comboNeedle));
  const exportProfile = async () => {
    const p = await pickSave(t("shortcuts.export"), "raccourcis.json", "json", "JSON");
    if (!p) return;
    await writeTextFile(p, JSON.stringify({ app: "Noise", shortcuts: currentOverrides() }, null, 2));
    onToast(t("shortcuts.exported"));
  };
  const importProfile = async () => {
    const p = await pickTextFile(t("shortcuts.import"), "json");
    if (!p) return;
    try {
      const raw = JSON.parse(await readTextFile(p)) as { shortcuts?: Record<string, string[]> };
      save(raw.shortcuts ?? {});
      onToast(t("shortcuts.imported"));
    } catch {
      onToast(t("shortcuts.importError"), undefined, "error");
    }
  };
  const groups = TOOLS.map((tool) => [tool, ACTIONS.filter((a) => a.tool === tool && match(a))] as const).filter(([, l]) => l.length);
  return (
    <section>
      <h2><Keyboard size={16} aria-hidden /> {t("shortcuts.title")} <HelpTip id="shortcutScope" /></h2>
      <p className="hint">{t("shortcuts.hint")}</p>
      <div className="folder-actions">
        <input className="text-input" value={q} onChange={(e) => setQ(e.target.value)} placeholder={t("shortcuts.search")} aria-label={t("shortcuts.search")} />
        <span className="spacer" />
        <button className="btn btn-small" onClick={() => void exportProfile()}><Download size={14} aria-hidden /> {t("shortcuts.export")}</button>
        <button className="btn btn-small" onClick={() => void importProfile()}><Upload size={14} aria-hidden /> {t("shortcuts.import")}</button>
        <button className="btn btn-small" onClick={() => void askConfirm({ title: t("shortcuts.resetAll"), text: t("shortcuts.resetAllConfirm") }).then((ok) => { if (ok) save({}); })}><RotateCcw size={14} aria-hidden /> {t("shortcuts.resetAll")}</button>
      </div>
      <label className="checks">
        <span>
          <input type="checkbox" checked={values.shortcuts_system === "true"} onChange={(e) => onSettingChange("shortcuts_system", e.target.checked ? "true" : "false")} /> {t("shortcuts.system")}
        </span>
      </label>
      <p className="hint small">{t("shortcuts.systemHint")}</p>
      <div className="shortcut-table" onKeyDown={onRecord}>
        {groups.map(([tool, list]) => (
          <div key={tool} className="shortcut-group">
            <h3>
              {t(`shortcuts.tools.${tool}`)}
              <button className="link-btn small" onClick={() => reset(list.map((a) => a.id))}>{t("shortcuts.resetTool")}</button>
            </h3>
            <table className="plain-table">
              <thead>
                <tr>
                  <th>{t("shortcuts.col.action")}</th>
                  <th>{t("shortcuts.col.tool")}</th>
                  <th>{t("shortcuts.col.scope")}</th>
                  <th>{t("shortcuts.col.keys")}</th>
                  <th>{t("shortcuts.col.default")}</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {list.map((a) => {
                  const b = bindingsOf(a.id);
                  const changed = currentOverrides()[a.id] != null;
                  return (
                    <tr key={a.id}>
                      <td>
                        <div>{t(labelKeyOf(a))}</div>
                        <div className="muted small">{t(descKeyOf(a))}</div>
                      </td>
                      <td className="small">{t(`shortcuts.tools.${a.tool}`)}</td>
                      <td className="small">{t(a.scope === "global" ? "shortcuts.scope.global" : "shortcuts.scope.tool")}</td>
                      <td>
                        {a.fixed ? (
                          <span className="kbd-fixed" title={t("shortcuts.fixed")}>{fixedText(a.fixed, names)}</span>
                        ) : (
                          <div className="dje-row">
                            {[0, 1].map((slot) =>
                              recording?.id === a.id && recording.slot === slot ? (
                                <button key={slot} className="kbd-slot recording" autoFocus onBlur={() => setRecording(null)}>{t("shortcuts.press")}</button>
                              ) : (
                                <button key={slot} className={`kbd-slot${b[slot] ? "" : " empty"}`} onClick={() => setRecording({ id: a.id, slot: Math.min(slot, b.length) })} title={t("shortcuts.editHint")}>
                                  {b[slot] ? formatCombo(b[slot], names) : slot === 0 || b[0] ? "+" : ""}
                                </button>
                              ),
                            )}
                          </div>
                        )}
                      </td>
                      <td className="small muted">{a.defaults.map((c) => formatCombo(c, names)).join(" · ") || "—"}</td>
                      <td>{changed && <button className="icon-btn" onClick={() => reset([a.id])} title={t("shortcuts.reset")} aria-label={t("shortcuts.reset")}><RotateCcw size={14} aria-hidden /></button>}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        ))}
      </div>
      {pending && (
        <Modal
          title={t("shortcuts.conflictTitle")}
          onClose={() => setPending(null)}
          footer={
            <>
              <button className="btn" onClick={() => setPending(null)}>{t("common.cancel")}</button>
              <button
                className="btn btn-primary"
                onClick={() => {
                  setBinding(pending.id, pending.slot, pending.combo, pending.other);
                  setPending(null);
                }}
              >
                {t("shortcuts.replace")}
              </button>
            </>
          }
        >
          <p>{t("shortcuts.conflict", { combo: formatCombo(pending.combo, names), other: t(labelKeyOf(pending.other)), tool: t(`shortcuts.tools.${pending.other.tool}`) })}</p>
        </Modal>
      )}
    </section>
  );
}

/** Aide-mémoire (Mod+/) : raccourcis de l'outil affiché, plus ceux valables partout. */
export function Cheatsheet({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation();
  useShortcutsVersion();
  const names = useKeyNames();
  const active = activeTools();
  const tools: Tool[] = TOOLS.filter((tool) => active.has(tool) || tool === "general" || tool === "help");
  return (
    <Modal title={t("shortcuts.cheatsheet")} onClose={onClose} wide footer={<button className="btn" onClick={onClose}><X size={14} aria-hidden /> {t("common.close")}</button>}>
      <div className="cheatsheet">
        {tools.map((tool) => {
          const list = ACTIONS.filter((a) => a.tool === tool && (a.fixed || bindingsOf(a.id).length));
          if (!list.length) return null;
          return (
            <section key={tool}>
              <h3>{t(`shortcuts.tools.${tool}`)}</h3>
              <dl>
                {list.map((a) => (
                  <div key={a.id}>
                    <dt>{a.fixed ? fixedText(a.fixed, names) : bindingsOf(a.id).map((c) => formatCombo(c, names)).join(" · ")}</dt>
                    <dd>{t(labelKeyOf(a))}</dd>
                  </div>
                ))}
              </dl>
            </section>
          );
        })}
      </div>
    </Modal>
  );
}
