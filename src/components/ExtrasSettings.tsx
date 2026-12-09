import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Download, Loader2, Trash2, Wand2 } from "lucide-react";
import { formatSize } from "../core/format";
import { stemsInstall, stemsRemove, stemsStatus, type StemsStatus } from "../core/prep";
import { useTasks } from "./TasksPanel";

/**
 * Éléments à télécharger pour faire fonctionner certains outils (aujourd'hui : le moteur de
 * séparation des pistes). Affiché au premier lancement et dans Réglages. Rien n'est téléchargé
 * sans un clic de l'utilisateur.
 */
export function ExtrasList({ onToast }: { onToast?: (m: string, a?: undefined, kind?: "error") => void }) {
  const { t, i18n } = useTranslation();
  const [status, setStatus] = useState<StemsStatus | null>(null);
  const [confirmRemove, setConfirmRemove] = useState(false);
  const { list } = useTasks();
  const refresh = useCallback(() => void stemsStatus().then(setStatus).catch(() => setStatus(null)), []);
  useEffect(refresh, [refresh]);

  // Téléchargement en cours (suivi par les tâches de fond) ; à la fin, l'état est relu.
  const task = list.find((x) => x.label === "tasks.stemsInstall");
  const running = task?.state === "running";
  const wasRunning = useRef(false);
  useEffect(() => {
    if (wasRunning.current && !running) refresh();
    wasRunning.current = running;
  }, [running, refresh]);

  const install = async () => {
    const started = await stemsInstall().catch(() => false);
    if (!started) onToast?.(t("prep.stemsBusy"));
  };
  const remove = async () => {
    setConfirmRemove(false);
    try {
      await stemsRemove();
      onToast?.(t("extras.removed"));
    } catch {
      onToast?.(t("prep.stemsBusy"), undefined, "error");
    }
    refresh();
  };

  const pct = running && task && task.total > 0 ? Math.min(100, Math.floor((task.done / task.total) * 100)) : null;

  return (
    <div className="extras-list">
      <div className="ob-choice extras-item">
        <Wand2 size={20} aria-hidden />
        <div>
          <strong>{t("extras.stems")}</strong>
          <div className="hint small">{t("extras.stemsUses")}</div>
          {status && !status.supported && <div className="text-warning small">{t("prep.stemsUnsupported")}</div>}
          {running && (
            <div className="progress extras-progress" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={pct ?? undefined}>
              <div className={`progress-bar ${pct == null ? "indeterminate" : ""}`} style={pct == null ? undefined : { width: `${pct}%` }} />
            </div>
          )}
          {task?.state === "error" && !running && <div className="text-error small">{t("extras.failed")}</div>}
        </div>
        {status?.supported && running && (
          <span className="muted small extras-state">
            <Loader2 size={14} className="spin" aria-hidden /> {pct != null ? `${pct} %` : t("extras.downloading")}
          </span>
        )}
        {status?.supported && !running && !status.installed && (
          <button className="btn btn-primary" onClick={() => void install()}>
            <Download size={16} aria-hidden /> {t("extras.download", { size: formatSize(status.downloadBytes, i18n.language) })}
          </button>
        )}
        {status?.supported && !running && status.installed && (
          <span className="extras-state">
            <span className="text-success small"><Check size={14} aria-hidden /> {t("extras.installed")}</span>
            {confirmRemove ? (
              <>
                <button className="btn btn-small" onClick={() => setConfirmRemove(false)}>{t("common.cancel")}</button>
                <button className="btn btn-small btn-danger" onClick={() => void remove()}>{t("extras.removeConfirm")}</button>
              </>
            ) : (
              <button className="icon-btn small" onClick={() => setConfirmRemove(true)} title={t("extras.remove")} aria-label={t("extras.remove")}>
                <Trash2 size={14} aria-hidden />
              </button>
            )}
          </span>
        )}
      </div>
      <p className="hint small">{t("extras.privacy")}</p>
    </div>
  );
}

/** Réglages › Éléments à télécharger. */
export function ExtrasSettings({ onToast }: { onToast: (m: string, a?: undefined, kind?: "error") => void }) {
  const { t } = useTranslation();
  return (
    <section>
      <h2>{t("extras.title")}</h2>
      <p className="hint">{t("extras.hint")}</p>
      <ExtrasList onToast={onToast} />
    </section>
  );
}
