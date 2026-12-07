import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Loader2 } from "lucide-react";
import { oldestPending, onPendingChange } from "../core/invoke";

/** Délai avant affichage : les opérations rapides ne font rien clignoter. */
const SHOW_AFTER_MS = 1000;

/**
 * « Travail en cours » : une fine barre animée en haut de la fenêtre et une petite étiquette avec
 * le temps écoulé, tant qu'une opération demandée au moteur dure plus d'une seconde. Le compteur
 * qui avance montre que le logiciel travaille et n'a pas planté. Rien n'est bloqué : l'indicateur
 * laisse passer les clics.
 */
export function BusyIndicator({ beside = false }: { beside?: boolean }) {
  const { t } = useTranslation();
  const [now, setNow] = useState(() => Date.now());
  const [since, setSince] = useState<number | null>(() => oldestPending()?.since ?? null);

  useEffect(() => onPendingChange(() => setSince(oldestPending()?.since ?? null)), []);

  useEffect(() => {
    if (since == null) return;
    setNow(Date.now());
    const timer = window.setInterval(() => setNow(Date.now()), 250);
    return () => window.clearInterval(timer);
  }, [since]);

  if (since == null || now - since < SHOW_AFTER_MS) return null;
  const seconds = Math.floor((now - since) / 1000);
  return (
    <>
      <div className="busy-bar" aria-hidden />
      <div className={`busy-badge${beside ? " beside" : ""}`} role="status" aria-live="polite">
        <Loader2 size={14} className="spin" aria-hidden />
        <span>{t("busy.working")}</span>
        <span className="busy-time">{t("busy.elapsed", { seconds })}</span>
      </div>
    </>
  );
}
