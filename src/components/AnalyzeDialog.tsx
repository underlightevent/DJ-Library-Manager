import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Sparkles } from "lucide-react";
import { Modal } from "./Modal";
import { prepError } from "./PrepDialogs";
import { analysisRun, loudnessRun } from "../core/djtools";
import { qualityAnalyze } from "../core/quality";
import { LYRICS_LANGS, langName, lyricsSearch, stemsStatus, structureRun, vocalsDetect } from "../core/prep";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
const KINDS = ["bpmKey", "structure", "quality", "loudness", "lyrics", "vocals"] as const;
type Kind = (typeof KINDS)[number];
const STORE = "analyze.choice";
const DEFAULT: Kind[] = ["bpmKey", "structure", "quality", "loudness", "lyrics"];

function loadChoice(): Set<Kind> {
  try {
    const raw = localStorage.getItem(STORE);
    if (raw) return new Set((JSON.parse(raw) as string[]).filter((k): k is Kind => (KINDS as readonly string[]).includes(k)));
  } catch {
    /* rien de gardé */
  }
  return new Set(DEFAULT);
}

/** Une seule fenêtre pour toutes les analyses d'une sélection, avec le choix de celles à faire. */
export function AnalyzeDialog({ ids, onClose, onToast, onNeedStems }: { ids: number[]; onClose: () => void; onToast: Toast; onNeedStems: () => void }) {
  const { t, i18n } = useTranslation();
  const [choice, setChoice] = useState<Set<Kind>>(loadChoice);
  const [stemsReady, setStemsReady] = useState(true);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    void stemsStatus().then((s) => setStemsReady(s.installed)).catch(() => {});
  }, []);
  const toggle = (k: Kind) =>
    setChoice((c) => {
      const n = new Set(c);
      if (n.has(k)) n.delete(k);
      else n.add(k);
      try {
        localStorage.setItem(STORE, JSON.stringify([...n]));
      } catch {
        /* sans mémoire du choix */
      }
      return n;
    });
  const run = async () => {
    if (choice.has("vocals") && !stemsReady) return onNeedStems();
    setBusy(true);
    const started: string[] = [];
    const busyOnes: string[] = [];
    const step = async (k: Kind, f: () => Promise<boolean>) => {
      if (!choice.has(k)) return;
      try {
        ((await f()) ? started : busyOnes).push(t(`analyzeAll.kinds.${k}`));
      } catch (e) {
        onToast(`${t(`analyzeAll.kinds.${k}`)} : ${prepError(t, e)}`, undefined, "error");
      }
    };
    await step("bpmKey", () => analysisRun(ids));
    await step("structure", () => structureRun(ids));
    await step("quality", () => qualityAnalyze(ids));
    await step("loudness", () => loudnessRun(ids));
    await step("lyrics", () => lyricsSearch(ids, { word: t("prep.lyricsWord"), names: Object.fromEntries(LYRICS_LANGS.map((c) => [c, langName(c, i18n.language)])) }));
    await step("vocals", () => vocalsDetect(ids, t("prep.tagVocals"), t("prep.tagInstrumental")));
    setBusy(false);
    if (started.length) onToast(t("analyzeAll.started", { count: ids.length, list: started.join(", ") }));
    if (busyOnes.length) onToast(t("analyzeAll.alreadyRunning", { list: busyOnes.join(", ") }));
    onClose();
  };
  return (
    <Modal
      title={t("analyzeAll.title", { count: ids.length })}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>{t("common.cancel")}</button>
          <button className="btn btn-primary" disabled={busy || choice.size === 0} onClick={() => void run()}>
            <Sparkles size={16} aria-hidden /> {t("analyzeAll.run")}
          </button>
        </>
      }
    >
      <p className="hint">{t("analyzeAll.intro")}</p>
      <div className="analyze-list">
        {KINDS.map((k) => (
          <label key={k} className={`analyze-item${choice.has(k) ? " on" : ""}`}>
            <input type="checkbox" checked={choice.has(k)} onChange={() => toggle(k)} />
            <span>
              <strong>{t(`analyzeAll.kinds.${k}`)}</strong>
              <span className="small muted">{t(`analyzeAll.hints.${k}`)}</span>
              {k === "vocals" && choice.has(k) && !stemsReady && <span className="small text-warning">{t("analyzeAll.vocalsNeedModel")}</span>}
            </span>
          </label>
        ))}
      </div>
    </Modal>
  );
}
