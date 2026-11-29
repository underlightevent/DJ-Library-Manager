import { useState } from "react";
import { useTranslation } from "react-i18next";
import { FileDown } from "lucide-react";
import { Modal } from "./Modal";
import { isCoreError } from "../core/api";
import { chosenSoftware, exportSerato, exportTraktor, exportVirtualdj, type DjSoftware } from "../core/exports";
import { exportM3u, pickSave, rekordboxExportXml } from "../core/rekordbox";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

/** Boutons d'export vers les logiciels DJ choisis dans les réglages (et M3U8, toujours). */
export function ExportButtons({ ids, name, setId, values, onToast }: { ids: number[]; name: string; setId?: number; values: Record<string, string>; onToast: Toast }) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState<string | null>(null);
  const soft = chosenSoftware(values);
  const err = (e: unknown) => (isCoreError(e) ? t(`errors.${e.code}`, { defaultValue: e.detail }) : t("errors.internal"));
  const run = async (k: DjSoftware | "m3u") => {
    setBusy(k);
    try {
      if (k === "rekordbox") {
        const p = await pickSave(t("rekordbox.exportXml"), `${name}.xml`, "xml", "XML");
        if (!p) return;
        const [n] = setId != null ? await rekordboxExportXml([], [setId], p) : await rekordboxExportXml(ids, [], p);
        onToast(t("exports.done.rekordbox", { count: n }));
      } else if (k === "serato") {
        const r = await exportSerato(ids, name);
        if (r.written.length) onToast(t("exports.done.serato", { count: r.tracks, files: r.written.join(" ; ") }));
        if (r.missing.length) onToast(t("exports.seratoMissing", { drives: r.missing.join(", ") }), undefined, "error");
      } else if (k === "traktor") {
        const p = await pickSave(t("exports.traktorSave"), `${name}.nml`, "nml", "Traktor NML");
        if (!p) return;
        const n = await exportTraktor(ids, name, p);
        onToast(t("exports.done.traktor", { count: n }));
      } else if (k === "virtualdj") {
        try {
          const f = await exportVirtualdj(ids, name);
          onToast(t("exports.done.virtualdj", { file: f }));
        } catch (e) {
          if (!(isCoreError(e) && (e.detail ?? "").includes("vdj_missing"))) throw e;
          // VirtualDJ introuvable : l'utilisateur choisit où écrire la playlist.
          const p = await pickSave(t("exports.vdjSave"), `${name}.m3u`, "m3u", "M3U");
          if (!p) return;
          const [n] = await exportM3u(ids, p);
          onToast(t("exports.done.m3u", { count: n }));
        }
      } else {
        const p = await pickSave(k === "engine" ? t("exports.engineSave") : t("playlists.exportM3u"), `${name}.m3u8`, "m3u8", "M3U8");
        if (!p) return;
        const [n] = await exportM3u(ids, p);
        onToast(k === "engine" ? t("exports.done.engine", { count: n }) : t("exports.done.m3u", { count: n }));
      }
    } catch (e) {
      onToast(err(e), undefined, "error");
    } finally {
      setBusy(null);
    }
  };
  return (
    <>
      {soft.map((k) => (
        <button key={k} className="btn btn-small" disabled={!ids.length || busy != null} onClick={() => void run(k)} title={t(`exports.hint.${k}`)}>
          <FileDown size={14} aria-hidden /> {busy === k ? t("prep.working") : t(`exports.software.${k}`)}
        </button>
      ))}
      <button className="btn btn-small" disabled={!ids.length || busy != null} onClick={() => void run("m3u")} title={t("exports.hint.m3u")}>
        <FileDown size={14} aria-hidden /> M3U8
      </button>
    </>
  );
}

/** Fenêtre « Exporter vers… » pour la sélection de la bibliothèque. */
export function ExportDialog({ ids, values, onClose, onToast, onSettings }: { ids: number[]; values: Record<string, string>; onClose: () => void; onToast: Toast; onSettings: () => void }) {
  const { t } = useTranslation();
  const [name, setName] = useState(t("exports.defaultName"));
  return (
    <Modal title={t("exports.title", { count: ids.length })} onClose={onClose} footer={<button className="btn" onClick={onClose}>{t("common.close")}</button>}>
      <label className="field">
        <span>{t("exports.name")}</span>
        <input className="text-input" value={name} onChange={(e) => setName(e.target.value)} />
      </label>
      <div className="folder-actions">
        <ExportButtons ids={ids} name={name.trim() || t("exports.defaultName")} values={values} onToast={onToast} />
      </div>
      <p className="hint small">
        {t("exports.chooseHint")}{" "}
        <button className="link-btn" onClick={onSettings}>{t("exports.openSettings")}</button>
      </p>
    </Modal>
  );
}

/** Réglages › Mes logiciels DJ : ceux proposés à l'export. */
export function DjSoftwareSettings({ values, onSettingChange }: { values: Record<string, string>; onSettingChange: (key: string, value: string) => void }) {
  const { t } = useTranslation();
  const soft = chosenSoftware(values);
  const toggle = (k: DjSoftware) => {
    const next = soft.includes(k) ? soft.filter((x) => x !== k) : [...soft, k];
    onSettingChange("dj_software", next.join(","));
  };
  return (
    <section>
      <h2>{t("exports.settingsTitle")}</h2>
      <p className="hint">{t("exports.settingsHint")}</p>
      <div className="analyze-list">
        {(["rekordbox", "serato", "traktor", "virtualdj", "engine"] as DjSoftware[]).map((k) => (
          <label key={k} className={`analyze-item${soft.includes(k) ? " on" : ""}`}>
            <input type="checkbox" checked={soft.includes(k)} onChange={() => toggle(k)} />
            <span>
              <strong>{t(`exports.software.${k}`)}</strong>
              <span className="small muted">{t(`exports.how.${k}`)}</span>
            </span>
          </label>
        ))}
      </div>
    </section>
  );
}
