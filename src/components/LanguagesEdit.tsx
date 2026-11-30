import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Plus, X } from "lucide-react";
import { tracksSetLanguages, type TrackRow } from "../core/library";
import { lyricsGet } from "../core/prep";
import { COMMON_LANGS, langLabel } from "./QuickFilters";
import { Modal } from "./Modal";

/** Langues d'un morceau dans le panneau de détail (lot A4) : jamais devinées. La langue des
 * paroles trouvées en ligne est seulement proposée. */
export function LanguagesLine({ row }: { row: TrackRow }) {
  const { t, i18n } = useTranslation();
  const [suggest, setSuggest] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  useEffect(() => {
    let alive = true;
    setSuggest(null);
    void lyricsGet(row.id)
      .then((l) => alive && l?.found && l.language && !row.languages.includes(l.language) && setSuggest(l.language))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [row.id, row.languages]);
  const ui = i18n.language;
  return (
    <div className="field languages-line">
      <span className="field-label">{t("languages.label")}</span>
      <span className="chips">
        {row.languages.map((l) => (
          <span key={l} className="chip chip-static">
            {langLabel(l, ui)}
            <button className="icon-btn" aria-label={t("languages.remove", { name: langLabel(l, ui) })} onClick={() => void tracksSetLanguages([row.id], [l], "remove")}>
              <X size={12} aria-hidden />
            </button>
          </span>
        ))}
        {adding ? (
          <select
            autoFocus
            className="text-input"
            aria-label={t("languages.add")}
            onChange={(e) => {
              setAdding(false);
              if (e.target.value) void tracksSetLanguages([row.id], [e.target.value], "add");
            }}
            onBlur={() => setAdding(false)}
            defaultValue=""
          >
            <option value="">{t("languages.choose")}</option>
            {COMMON_LANGS.filter((c) => !row.languages.includes(c)).map((c) => (
              <option key={c} value={c}>{langLabel(c, ui)}</option>
            ))}
          </select>
        ) : (
          <button className="icon-btn" aria-label={t("languages.add")} title={t("languages.add")} onClick={() => setAdding(true)}>
            <Plus size={14} aria-hidden />
          </button>
        )}
      </span>
      {suggest && (
        <span className="small muted languages-suggest">
          {t("languages.suggest", { name: langLabel(suggest, ui) })}{" "}
          <button className="link-btn" onClick={() => void tracksSetLanguages([row.id], [suggest], "add")}>{t("languages.apply")}</button>
        </span>
      )}
    </div>
  );
}

/** « … › Langues… » : ajouter, retirer ou remplacer les langues des morceaux choisis. */
export function LanguagesDialog({ ids, onClose, onDone }: { ids: number[]; onClose: () => void; onDone: (n: number) => void }) {
  const { t, i18n } = useTranslation();
  const [picked, setPicked] = useState<string[]>([]);
  const run = async (mode: "set" | "add" | "remove") => {
    const n = await tracksSetLanguages(ids, picked, mode);
    onDone(n);
    onClose();
  };
  return (
    <Modal title={t("languages.dialogTitle", { count: ids.length })} onClose={onClose}>
      <p className="hint">{t("languages.dialogHint")}</p>
      <div className="lang-grid">
        {COMMON_LANGS.map((c) => (
          <label key={c} className="small">
            <input type="checkbox" checked={picked.includes(c)} onChange={() => setPicked((p) => (p.includes(c) ? p.filter((x) => x !== c) : [...p, c]))} /> {langLabel(c, i18n.language)}
          </label>
        ))}
      </div>
      <div className="dialog-actions">
        <button className="btn" onClick={onClose}>{t("common.cancel")}</button>
        <button className="btn" disabled={!picked.length} onClick={() => void run("remove")}>{t("languages.removeMode")}</button>
        <button className="btn" onClick={() => void run("set")}>{t("languages.setMode")}</button>
        <button className="btn btn-primary" disabled={!picked.length} onClick={() => void run("add")}>{t("languages.addMode")}</button>
      </div>
    </Modal>
  );
}
