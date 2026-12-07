import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Download, ExternalLink, Loader2, RefreshCw } from "lucide-react";
import { Modal } from "./Modal";
import { openReleasePage, updateCheck, updateInstall, type UpdateInfo } from "../core/rekordbox";
import { isCoreError } from "../core/api";

/** Rechercher une mise à jour : version actuelle, dernière version publiée, nouveautés ;
 * sous Windows, « Télécharger et installer » (fichier vérifié puis installateur lancé). */
export function UpdateDialog({ onClose, initial }: { onClose: () => void; initial?: UpdateInfo | null }) {
  const { t } = useTranslation();
  const [info, setInfo] = useState<UpdateInfo | null>(initial ?? null);
  const [state, setState] = useState<"checking" | "ready" | "failed" | "installing">(initial ? "ready" : "checking");
  const [error, setError] = useState<string | null>(null);

  const check = () => {
    setState("checking");
    setError(null);
    updateCheck()
      .then((u) => {
        setInfo(u);
        setState("ready");
      })
      .catch(() => setState("failed"));
  };
  useEffect(() => {
    if (!initial) check();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const install = async () => {
    setState("installing");
    setError(null);
    try {
      await updateInstall();
    } catch (e) {
      const code = isCoreError(e) ? e.code : "";
      const detail = isCoreError(e) ? `${e.code} ${String(e.detail ?? "")}` : String(e);
      setError(detail.includes("continuous_active") ? t("update.continuousActive") : code === "cancelled" ? t("update.cancelled") : t("update.installFailed", { detail }));
      setState("ready");
    }
  };

  const footer = (
    <>
      <button className="btn" onClick={onClose}>{t("common.close")}</button>
      {info?.newer && (
        <button className="btn" onClick={() => void openReleasePage(info.url)}>
          <ExternalLink size={16} aria-hidden /> {t("update.openPage")}
        </button>
      )}
      {info?.newer && (info.installer || info.signed) && (
        <button className="btn btn-primary" disabled={state === "installing"} onClick={() => void install()}>
          {state === "installing" ? <Loader2 size={16} className="spin" aria-hidden /> : <Download size={16} aria-hidden />} {t("update.install")}
        </button>
      )}
    </>
  );

  return (
    <Modal title={t("update.dialogTitle")} onClose={onClose} footer={footer}>
      <div className="update-dialog">
        {state === "checking" && (
          <p>
            <Loader2 size={16} className="spin" aria-hidden /> {t("update.checking")}
          </p>
        )}
        {state === "failed" && (
          <>
            <p className="text-error">{t("update.failed")}</p>
            <button className="btn" onClick={check}>
              <RefreshCw size={16} aria-hidden /> {t("update.retry")}
            </button>
          </>
        )}
        {info && state !== "checking" && state !== "failed" && (
          <>
            <div className="update-versions">
              <div>
                <span className="muted small">{t("update.current")}</span>
                <strong>{info.current}</strong>
              </div>
              <div>
                <span className="muted small">{t("update.latest")}</span>
                <strong className={info.newer ? "update-new" : undefined}>{info.latest || "—"}</strong>
              </div>
            </div>
            {info.newer ? (
              <>
                <p>{t("update.available", { version: info.latest })}</p>
                {info.installer || info.signed ? <p className="hint">{t("update.installHint")}</p> : <p className="hint">{t("update.pageHint")}</p>}
                {state === "installing" && <p className="hint">{t("update.installing")}</p>}
                {info.notes && <pre className="update-notes">{info.notes}</pre>}
              </>
            ) : (
              <p>{t("update.upToDate", { version: info.current })}</p>
            )}
            {error && <p className="text-error">{error}</p>}
          </>
        )}
      </div>
    </Modal>
  );
}
