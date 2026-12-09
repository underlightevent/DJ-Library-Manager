import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Loader2, Maximize2, X } from "lucide-react";

/** Réaffiche en bas à droite les tâches réduites (bouton de la liste des tâches). */
export const showTaskOverlay = () => window.dispatchEvent(new Event("tasks:overlay-show"));
import { onEvent, taskCancel, tasksList, type TaskInfo } from "../core/library";

/** Tâches dont l'arrêt a été demandé : le bouton affiche « Arrêt en cours… » tout de suite,
 * même si le moteur termine d'abord le fichier en cours. */
const stopping = new Set<number>();
function requestCancel(id: number) {
  stopping.add(id);
  window.dispatchEvent(new Event("tasks:stopping"));
  void taskCancel(id);
}
function useStopping(): Set<number> {
  const [, tick] = useState(0);
  useEffect(() => {
    const f = () => tick((x) => x + 1);
    window.addEventListener("tasks:stopping", f);
    return () => window.removeEventListener("tasks:stopping", f);
  }, []);
  return stopping;
}

/** Suit les tâches de fond envoyées par le cœur. */
export function useTasks() {
  const [tasks, setTasks] = useState<Map<number, TaskInfo>>(new Map());
  useEffect(() => {
    void tasksList().then((list) => setTasks(new Map(list.map((t) => [t.id, t]))));
    return onEvent<TaskInfo>("tasks:update", (t) =>
      setTasks((prev) => {
        const next = new Map(prev);
        next.set(t.id, t);
        return next;
      }),
    );
  }, []);
  const list = [...tasks.values()].sort((a, b) => b.id - a.id);
  return { list, running: list.filter((t) => t.state === "running") };
}

function eta(t: TaskInfo): number | null {
  if (t.state !== "running" || t.done < 5 || t.total <= t.done) return null;
  const elapsed = Date.now() - t.started_ms;
  return ((t.total - t.done) * elapsed) / t.done;
}

export function TasksPanel({ list, onClose }: { list: TaskInfo[]; onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const stop = useStopping();
  const nf = new Intl.NumberFormat(i18n.language);
  return (
    <>
      <div className="menu-backdrop" onClick={onClose} />
      <div className="popover tasks-panel" role="dialog" aria-label={t("tasks.title")}>
        <div className="popover-title">{t("tasks.title")}</div>
        {list.some((x) => x.state === "running") && (
          <button
            className="btn btn-small tasks-show"
            onClick={() => {
              showTaskOverlay();
              onClose();
            }}
          >
            <Maximize2 size={14} aria-hidden /> {t("tasks.showOverlay")}
          </button>
        )}
        {list.length === 0 && <p className="muted">{t("tasks.none")}</p>}
        {list.slice(0, 8).map((task) => {
          const pct = task.total > 0 ? Math.min(100, (task.done / task.total) * 100) : null;
          const remaining = eta(task);
          return (
            <div key={task.id} className="task">
              <div className="task-head">
                {task.state === "running" && <Loader2 size={14} className="spin" aria-hidden />}
                <span className="task-label">{t(task.label)}</span>
                <span className="task-state">{t(`tasks.state.${task.state}`)}</span>
                {task.state === "running" && (
                  stop.has(task.id) ? (
                    <span className="muted small">{t("tasks.stopping")}</span>
                  ) : (
                    <button className="icon-btn small" onClick={() => requestCancel(task.id)} aria-label={t("tasks.cancel")} title={t("tasks.cancel")}>
                      <X size={14} aria-hidden />
                    </button>
                  )
                )}
              </div>
              {task.detail && <div className="task-detail" title={task.detail}>{task.detail}</div>}
              {task.state === "running" && (
                <>
                  <div className="progress" role="progressbar" aria-valuemin={0} aria-valuemax={task.total || undefined} aria-valuenow={task.done}>
                    <div className={`progress-bar ${pct == null ? "indeterminate" : ""}`} style={pct == null ? undefined : { width: `${pct}%` }} />
                  </div>
                  <div className="task-detail tabular">
                    {task.total > 0 ? `${nf.format(task.done)} / ${nf.format(task.total)}` : ""}
                    {remaining != null && ` · ${t("tasks.remaining", { minutes: Math.max(1, Math.round(remaining / 60000)) })}`}
                  </div>
                </>
              )}
              {task.error && <div className="task-detail text-error">{task.error}</div>}
            </div>
          );
        })}
      </div>
    </>
  );
}

/** Délai avant d'afficher une tâche en bas à droite : les tâches très courtes ne clignotent pas. */
const OVERLAY_DELAY_MS = 1200;

/** Progression des tâches en cours, toujours en bas à droite de l'écran. « Réduire » la range dans la liste
 * des tâches (en haut) ; elle reste suivie là. L'écran reste utilisable pendant ce temps. */
export function TaskOverlay({ running }: { running: TaskInfo[] }) {
  const { t, i18n } = useTranslation();
  const stop = useStopping();
  const nf = new Intl.NumberFormat(i18n.language);
  const [hidden, setHidden] = useState<Set<number>>(new Set());
  const [, tick] = useState(0);
  // Réveil régulier : pour passer le délai d'affichage et rafraîchir le temps restant.
  useEffect(() => {
    if (!running.length) return;
    const h = setInterval(() => tick((x) => x + 1), 500);
    return () => clearInterval(h);
  }, [running.length]);
  useEffect(() => {
    const show = () => setHidden(new Set());
    window.addEventListener("tasks:overlay-show", show);
    return () => window.removeEventListener("tasks:overlay-show", show);
  }, []);
  const now = Date.now();
  const shown = running.filter((task) => !hidden.has(task.id) && now - task.started_ms >= OVERLAY_DELAY_MS);
  const reduced = running.filter((task) => hidden.has(task.id));
  if (!shown.length) {
    if (!reduced.length) return null;
    // Tâches réduites : une pastille en bas à droite les réaffiche d'un clic.
    const first = reduced[0];
    const pct = first.total > 0 ? Math.floor(Math.min(100, (first.done / first.total) * 100)) : null;
    return (
      <button className="task-pill" onClick={() => setHidden(new Set())} title={t("tasks.showOverlay")} aria-label={t("tasks.showOverlay")}>
        <Loader2 size={14} className="spin" aria-hidden />
        <span className="task-pill-label">{t(first.label)}</span>
        {pct != null && <span className="tabular">{pct} %</span>}
        {reduced.length > 1 && <span className="muted">+{reduced.length - 1}</span>}
        <Maximize2 size={14} aria-hidden />
      </button>
    );
  }
  const hide = () => setHidden((h) => new Set([...h, ...shown.map((x) => x.id)]));
  return (
    <div className="task-overlay" role="status" aria-live="polite">
      <div className="task-overlay-card">
        {shown.slice(0, 3).map((task) => {
          const pct = task.total > 0 ? Math.min(100, (task.done / task.total) * 100) : null;
          const remaining = eta(task);
          return (
            <div key={task.id} className="task-overlay-item">
              <div className="task-overlay-head">
                <Loader2 size={18} className="spin" aria-hidden />
                <strong>{t(task.label)}</strong>
                {pct != null && <span className="task-overlay-pct tabular">{Math.floor(pct)} %</span>}
              </div>
              {task.detail && <div className="task-detail" title={task.detail}>{task.detail}</div>}
              <div className="progress task-overlay-bar" role="progressbar" aria-valuemin={0} aria-valuemax={task.total || undefined} aria-valuenow={task.done}>
                <div className={`progress-bar ${pct == null ? "indeterminate" : ""}`} style={pct == null ? undefined : { width: `${pct}%` }} />
              </div>
              <div className="task-overlay-foot">
                <span className="muted small tabular">
                  {task.total > 0 ? `${nf.format(task.done)} / ${nf.format(task.total)}` : t("tasks.working")}
                  {remaining != null && ` · ${t("tasks.remaining", { minutes: Math.max(1, Math.round(remaining / 60000)) })}`}
                </span>
                <button className="btn btn-small" disabled={stop.has(task.id)} onClick={() => requestCancel(task.id)}>
                  {stop.has(task.id) ? t("tasks.stopping") : t("tasks.cancelShort")}
                </button>
              </div>
            </div>
          );
        })}
        {shown.length > 3 && <div className="muted small">{t("tasks.more", { count: shown.length - 3 })}</div>}
        <div className="task-overlay-actions">
          <span className="muted small">{t("tasks.overlayHint")}</span>
          <button className="btn btn-small btn-primary" onClick={hide}>{t("tasks.minimize")}</button>
        </div>
      </div>
    </div>
  );
}
