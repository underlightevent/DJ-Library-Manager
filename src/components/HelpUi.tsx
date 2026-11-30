import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { HelpCircle, Lightbulb, X } from "lucide-react";
import { BUBBLES, TIPS, TOURS, VERSION_TOUR, newerThan, parseChangelog, tipText, type ReleaseNote } from "../core/help";
import { useShortcutText } from "./Shortcuts";
import { Modal } from "./Modal";
import changelog from "../../CHANGELOG.md?raw";
import pkg from "../../package.json";

const SEEN_KEY = "help.tours.seen";

function seenTours(): string[] {
  try {
    return JSON.parse(localStorage.getItem(SEEN_KEY) ?? "[]") as string[];
  } catch {
    return [];
  }
}

export function markTourSeen(id: string) {
  try {
    localStorage.setItem(SEEN_KEY, JSON.stringify([...new Set([...seenTours(), id])]));
  } catch {
    /* confort */
  }
}

export function tourSeen(id: string): boolean {
  return seenTours().includes(id);
}

/** Visite guidée : met un élément en surbrillance, avec un texte court, Suivant, Précédent,
 * Passer. Flèches pour avancer, Échap pour fermer ; respecte « réduire les animations ». */
export function Tour({ id, onClose, onNeverAgain }: { id: string; onClose: () => void; onNeverAgain: () => void }) {
  const { t } = useTranslation();
  const steps = TOURS[id] ?? [];
  const [i, setI] = useState(0);
  const [box, setBox] = useState<DOMRect | null>(null);
  const card = useRef<HTMLDivElement>(null);
  const step = steps[i];
  useLayoutEffect(() => {
    if (!step) return;
    const el = document.querySelector(step.target) as HTMLElement | null;
    const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    el?.scrollIntoView({ block: "nearest", behavior: reduce ? "auto" : "smooth" });
    setBox(el ? el.getBoundingClientRect() : null);
  }, [step]);
  useEffect(() => {
    card.current?.focus();
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        e.stopPropagation();
        if (i < steps.length - 1) setI(i + 1);
        else onClose();
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        e.stopPropagation();
        setI(Math.max(0, i - 1));
      }
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [i, steps.length, onClose]);
  if (!step) return null;
  const pad = 6;
  const pos: React.CSSProperties = box
    ? { top: Math.min(window.innerHeight - 220, box.bottom + 12), left: Math.max(12, Math.min(window.innerWidth - 360, box.left)) }
    : { top: "40%", left: "50%", transform: "translateX(-50%)" };
  return (
    <div className="tour" role="dialog" aria-modal="false" aria-label={t("help.tour.title")}>
      {box && <div className="tour-spot" style={{ top: box.top - pad, left: box.left - pad, width: box.width + pad * 2, height: box.height + pad * 2 }} />}
      <div className="tour-card" style={pos} ref={card} tabIndex={-1}>
        <div className="row-between">
          <strong>{t(`help.tours.${id}.${step.key}.title`)}</strong>
          <button className="icon-btn" onClick={onClose} aria-label={t("help.tour.skip")}><X size={14} aria-hidden /></button>
        </div>
        <p>{t(`help.tours.${id}.${step.key}.text`)}</p>
        <div className="row-between">
          <span className="muted small">{i + 1} / {steps.length}</span>
          <span className="tour-buttons">
            <button className="link-btn small" onClick={onNeverAgain}>{t("help.tour.never")}</button>
            <button className="btn btn-small" disabled={i === 0} onClick={() => setI(i - 1)}>{t("help.tour.prev")}</button>
            {i < steps.length - 1 ? (
              <button className="btn btn-small btn-primary" onClick={() => setI(i + 1)}>{t("help.tour.next")}</button>
            ) : (
              <button className="btn btn-small btn-primary" onClick={onClose}>{t("help.tour.done")}</button>
            )}
          </span>
        </div>
      </div>
    </div>
  );
}

/** Bulle « ? » d'une fonction avancée : 1 à 3 phrases et « En savoir plus ». */
export function HelpTip({ id }: { id: keyof typeof BUBBLES | string }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => !ref.current?.contains(e.target as Node) && setOpen(false);
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);
  return (
    <span className="help-tip" ref={ref}>
      <button type="button" className="icon-btn help-tip-btn" aria-expanded={open} aria-label={t("help.more")} title={t("help.more")} onClick={() => setOpen((o) => !o)}>
        <HelpCircle size={14} aria-hidden />
      </button>
      {open && (
        <span className="help-tip-pop" role="tooltip">
          {t(`help.bubbles.${id}`)}{" "}
          <button className="link-btn small" onClick={() => window.dispatchEvent(new CustomEvent("help:goto", { detail: BUBBLES[id] ?? "" }))}>
            {t("help.learnMore")}
          </button>
        </span>
      )}
    </span>
  );
}

/** Astuce au démarrage : discrète, ne bloque rien ; « Astuce suivante », « Ne plus afficher ». */
export function TipOfTheDay({ onNeverAgain }: { onNeverAgain: () => void }) {
  const { t } = useTranslation();
  const sc = useShortcutText();
  const [i, setI] = useState(() => {
    try {
      const n = (Number(localStorage.getItem("help.tip")) || 0) % TIPS.length;
      localStorage.setItem("help.tip", String(n + 1));
      return n;
    } catch {
      return 0;
    }
  });
  const [open, setOpen] = useState(true);
  if (!open) return null;
  return (
    <aside className="tip-card" role="status" aria-label={t("help.tipTitle")}>
      <div className="row-between">
        <strong><Lightbulb size={14} aria-hidden /> {t("help.tipTitle")}</strong>
        <button className="icon-btn" onClick={() => setOpen(false)} aria-label={t("common.cancel")}><X size={14} aria-hidden /></button>
      </div>
      <p className="small">{tipText(i, (k, o) => t(k, o ?? {}), sc)}</p>
      <div className="row-between">
        <button className="link-btn small" onClick={onNeverAgain}>{t("help.tipNever")}</button>
        <button className="btn btn-small" onClick={() => setI((i + 1) % TIPS.length)}>{t("help.tipNext")}</button>
      </div>
    </aside>
  );
}

const NEWS_KEY = "help.news.seen";

/** Panneau Nouveautés : une seule fois après une mise à jour, d'après le journal des versions. */
export function NewsPanel({ onTour }: { onTour: (id: string) => void }) {
  const { t } = useTranslation();
  const [notes, setNotes] = useState<ReleaseNote[]>([]);
  useEffect(() => {
    let seen: string | null = null;
    try {
      seen = localStorage.getItem(NEWS_KEY);
    } catch {
      return;
    }
    // Première installation : rien à annoncer, la version courante est notée.
    if (seen == null) {
      try {
        localStorage.setItem(NEWS_KEY, pkg.version);
      } catch {
        /* confort */
      }
      return;
    }
    if (seen === pkg.version) return;
    setNotes(newerThan(parseChangelog(changelog), seen));
  }, []);
  const close = () => {
    try {
      localStorage.setItem(NEWS_KEY, pkg.version);
    } catch {
      /* confort */
    }
    setNotes([]);
  };
  if (!notes.length) return null;
  return (
    <Modal wide title={t("help.newsTitle", { version: pkg.version })} onClose={close}>
      <div className="news">
        {notes.map((n) => (
          <section key={n.version}>
            <h3>
              {n.version} — {n.title}
              {VERSION_TOUR[n.version] && (
                <button className="btn btn-small" onClick={() => { close(); onTour(VERSION_TOUR[n.version]); }}>{t("help.newsTour")}</button>
              )}
            </h3>
            <ul>
              {n.items.map((x, k) => (
                <li key={k}>{x}</li>
              ))}
            </ul>
          </section>
        ))}
      </div>
      <div className="dialog-actions">
        <button className="btn btn-primary" onClick={close}>{t("common.ok")}</button>
      </div>
    </Modal>
  );
}
