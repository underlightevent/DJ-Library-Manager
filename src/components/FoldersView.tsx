import { askConfirm } from "../core/dialogs";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { Cloud, Folder, FolderPlus, HardDrive, RefreshCw, Trash2, Unplug } from "lucide-react";
import { CloudFolderDialog, SharedStatus } from "./CloudFolders";
import { libraryRemoveRoot, libraryRescan, type RootInfo } from "../core/library";

interface Props {
  roots: RootInfo[];
  onAddFolder: () => void;
  onChanged: () => void;
  onToast: (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;
}

/** Dossiers de la bibliothèque. L'arborescence complète et les déplacements arrivent au lot E. */
export function FoldersView({ roots, onAddFolder, onChanged, onToast }: Props) {
  const { t, i18n } = useTranslation();
  const [cloudOpen, setCloudOpen] = useState(false);
  const nf = new Intl.NumberFormat(i18n.language);

  const remove = async (r: RootInfo) => {
    if (!(await askConfirm({ title: t("folders.removeTitle"), text: t("folders.removeText", { path: r.path ?? r.relPath }), okLabel: t("folders.remove") }))) return;
    try {
      await libraryRemoveRoot(r.id);
      onToast(t("folders.removed"));
      onChanged();
    } catch {
      onToast(t("errors.internal"));
    }
  };

  return (
    <div className="settings folders">
      <h1>{t("folders.title")}</h1>
      <p className="hint">{t("folders.hint")}</p>
      <div className="folder-actions">
        <button className="btn btn-primary" onClick={onAddFolder}>
          <FolderPlus size={16} aria-hidden />
          {t("views.library.action")}
        </button>
        <button className="btn" onClick={() => setCloudOpen(true)} title={t("cloud.addHint")}>
          <Cloud size={16} aria-hidden />
          {t("cloud.addButton")}
        </button>
        <button className="btn" onClick={() => void libraryRescan()}>
          <RefreshCw size={16} aria-hidden />
          {t("folders.rescan")}
        </button>
      </div>
      <ul className="folder-list">
        {roots.map((r) => (
          <li key={r.id} className={`folder-item ${r.online ? "" : "offline"}`}>
            {r.cloud ? <Cloud size={20} aria-hidden /> : <Folder size={20} aria-hidden />}
            <div className="folder-main">
              <div className="folder-path" title={r.path ?? r.relPath}>
                {r.path ?? `${r.volumeLabel}/${r.relPath}`}
              </div>
              <div className="folder-meta">
                {r.online ? <HardDrive size={12} aria-hidden /> : <Unplug size={12} aria-hidden />}
                {r.cloud ? t(`cloud.providers.${r.cloud}`) : r.online ? r.volumeLabel : t("library.diskOffline", { disk: r.volumeLabel })}
                {" · "}
                {t("library.count", { count: r.trackCount, formatted: nf.format(r.trackCount) })}
              </div>
            </div>
            <button className="icon-btn" onClick={() => void remove(r)} aria-label={t("folders.remove")} title={t("folders.remove")}>
              <Trash2 size={16} aria-hidden />
            </button>
          </li>
        ))}
      </ul>

      <SharedStatus onToast={onToast} />
      {cloudOpen && <CloudFolderDialog onClose={() => setCloudOpen(false)} onAdded={onChanged} onToast={onToast} />}
    </div>
  );
}
