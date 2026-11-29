import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Cloud, FolderOpen, RefreshCw } from "lucide-react";
import { Modal } from "./Modal";
import { isCoreError } from "../core/api";
import { onEvent, pickFolder } from "../core/library";
import { CLOUD_PROVIDERS, cloudDetect, cloudSync, libraryAddCloudRoot, type CloudProvider, type SyncStatus } from "../core/cloud";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

/** Fenêtre « Ajouter un dossier cloud » : dossier de l'application du service, service, conseils. */
export function CloudFolderDialog({ onClose, onAdded, onToast }: { onClose: () => void; onAdded: () => void; onToast: Toast }) {
  const { t } = useTranslation();
  const [path, setPath] = useState<string | null>(null);
  const [provider, setProvider] = useState<CloudProvider>("onedrive");
  const [busy, setBusy] = useState(false);
  const choose = async () => {
    const p = await pickFolder(t("cloud.pick"));
    if (!p) return;
    setPath(p);
    setProvider(await cloudDetect(p));
  };
  const add = async () => {
    if (!path) return;
    setBusy(true);
    try {
      await libraryAddCloudRoot(path, provider);
      onToast(t("cloud.added"));
      onAdded();
      onClose();
    } catch (e) {
      onToast(isCoreError(e) ? t(`errors.${e.code}`, { defaultValue: e.detail }) : t("errors.internal"), undefined, "error");
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal
      title={t("cloud.title")}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>{t("common.cancel")}</button>
          <button className="btn btn-primary" disabled={!path || busy} onClick={() => void add()}>
            <Cloud size={16} aria-hidden /> {t("cloud.add")}
          </button>
        </>
      }
    >
      <p>{t("cloud.intro")}</p>
      <div className="folder-actions">
        <button className="btn" onClick={() => void choose()}>
          <FolderOpen size={16} aria-hidden /> {path ? t("cloud.change") : t("cloud.choose")}
        </button>
        {path && <code className="small">{path}</code>}
      </div>
      <label className="field">
        <span>{t("cloud.provider")}</span>
        <select value={provider} onChange={(e) => setProvider(e.target.value as CloudProvider)}>
          {CLOUD_PROVIDERS.map((p) => (
            <option key={p} value={p}>{t(`cloud.providers.${p}`)}</option>
          ))}
        </select>
      </label>
      <p className="hint small">{t(`cloud.tips.${provider}`)}</p>
      <p className="hint small">{t("cloud.shareHint")}</p>
    </Modal>
  );
}

/** État de la bibliothèque partagée (écran Dossiers), avec « Synchroniser maintenant ». */
export function SharedStatus({ onToast }: { onToast: Toast }) {
  const { t, i18n } = useTranslation();
  const [st, setSt] = useState<SyncStatus | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    void cloudSync(false).then(setSt).catch(() => {});
    return onEvent<SyncStatus>("shared:status", setSt);
  }, []);
  if (!st || st.roots === 0) return null;
  const when = (s: number) => (s ? new Date(s * 1000).toLocaleString(i18n.language, { dateStyle: "short", timeStyle: "short" }) : t("cloud.never"));
  const now = async () => {
    setBusy(true);
    try {
      const s = await cloudSync(true);
      setSt(s);
      const m = s.merged;
      onToast(m.tracks + m.tags + m.playlists + m.analyses > 0 ? t("cloud.synced", { ...m }) : t("cloud.upToDate"));
    } catch {
      onToast(t("errors.internal"), undefined, "error");
    } finally {
      setBusy(false);
    }
  };
  return (
    <section className="shared-status">
      <h2><Cloud size={16} aria-hidden /> {t("cloud.sharedTitle")}</h2>
      <p className="small">
        {t("cloud.lastSync", { when: when(st.lastSync) })}
        {" · "}
        {st.computers.length ? t("cloud.others", { list: st.computers.map(([n, at]) => `${n} (${when(at)})`).join(", ") }) : t("cloud.alone")}
      </p>
      {st.error && <p className="text-error small">{st.error}</p>}
      <button className="btn btn-small" disabled={busy} onClick={() => void now()}>
        <RefreshCw size={14} aria-hidden /> {busy ? t("prep.working") : t("cloud.syncNow")}
      </button>
      <p className="hint small">{t("cloud.sharedHint")}</p>
    </section>
  );
}
