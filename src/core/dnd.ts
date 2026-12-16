/**
 * Glisser-déposer interne, à la souris.
 *
 * Sous Windows, Tauri intercepte le glisser-déposer du système (pour recevoir les fichiers
 * venus de l'Explorateur) : le glisser-déposer HTML5 ne fonctionne alors pas dans la
 * fenêtre. Ce petit module le remplace pour les déplacements internes (morceaux vers un
 * dossier, ordre des colonnes, ordre des artistes).
 */
import { useEffect, useRef, type MouseEvent as ReactMouseEvent, type RefObject } from "react";

export type Payload =
  | { kind: "tracks"; ids: number[]; from?: string }
  | { kind: "column"; id: string }
  | { kind: "artist"; index: number }
  | { kind: "setRow"; id: number }
  | { kind: "genre"; name: string };

interface Target {
  kind: Payload["kind"];
  onDrop: (p: Payload, ev: MouseEvent) => void;
}

const targets = new Map<HTMLElement, Target>();
let dragging: Payload | null = null;

export function isDragging(kind?: Payload["kind"]): boolean {
  return dragging != null && (kind == null || dragging.kind === kind);
}

function targetAt(x: number, y: number, kind: Payload["kind"]): HTMLElement | null {
  let el = document.elementFromPoint(x, y) as HTMLElement | null;
  while (el) {
    const t = targets.get(el);
    if (t && t.kind === kind) return el;
    el = el.parentElement;
  }
  return null;
}

/**
 * Sortie vers une autre application (0.9.45). Le glissement interne ne quitte pas la fenêtre : dès
 * que le pointeur passe au-dessus d'une autre application, il est confié au système, qui copie les
 * fichiers là où ils sont lâchés. S'ils reviennent sur l'application, le dépôt interne reprend.
 */
export interface DragOutHandler {
  /** Le pointeur est-il sur une autre application ? (null : le système ne le dit pas) */
  isOutside: () => Promise<boolean | null>;
  /** Lance la copie par le système ; se termine au relâchement de la souris. */
  start: (ids: number[]) => Promise<void>;
}
let dragOut: DragOutHandler | null = null;
let outgoing: Payload | null = null;
let outgoingOver: HTMLElement | null = null;

export function setDragOut(h: DragOutHandler | null) {
  dragOut = h;
}

function highlight(el: HTMLElement | null) {
  if (el === outgoingOver) return;
  outgoingOver?.classList.remove("drop-over");
  el?.classList.add("drop-over");
  outgoingOver = el;
}

/** Nos propres morceaux repassent au-dessus de l'application. Faux : ce sont d'autres fichiers. */
export function outgoingMove(x: number, y: number): boolean {
  if (!outgoing) return false;
  highlight(targetAt(x, y, outgoing.kind));
  return true;
}

export function outgoingLeave() {
  highlight(null);
}

/** Nos propres morceaux sont lâchés sur l'application : même effet qu'un dépôt interne, et jamais
 * un ajout de fichiers. Faux : ce sont d'autres fichiers. */
export function outgoingDrop(x: number, y: number): boolean {
  const p = outgoing;
  if (!p) return false;
  const t = targetAt(x, y, p.kind);
  highlight(null);
  outgoing = null;
  if (t) targets.get(t)?.onDrop(p, new MouseEvent("mouseup", { clientX: x, clientY: y }));
  return true;
}

const OUT_CHECK_MS = 60;

let justDragged = false;

/** Vrai juste après un glisser-déposer : le clic qui suit le relâchement doit être ignoré. */
export function consumeDragClick(): boolean {
  const v = justDragged;
  justDragged = false;
  return v;
}

/** À appeler sur mousedown : le glissement commence après 5 pixels de mouvement.
 *  `onNoDrag` est appelé si la souris est relâchée sans avoir glissé. */
export function startDrag(e: ReactMouseEvent, payload: () => Payload | null, label: () => string, onNoDrag?: () => void) {
  if (e.button !== 0) return;
  const startX = e.clientX;
  const startY = e.clientY;
  let ghost: HTMLDivElement | null = null;
  let over: HTMLElement | null = null;
  let p: Payload | null = null;
  let lastCheck = 0;
  let ended = false;

  /** Pointeur sorti vers une autre application : le système prend le relais. */
  const tryOut = async (ev: MouseEvent) => {
    const h = dragOut;
    if (!h || p?.kind !== "tracks" || p.ids.length === 0) return;
    const now = performance.now();
    if (now - lastCheck < OUT_CHECK_MS) return;
    lastCheck = now;
    const past = ev.clientX < 0 || ev.clientY < 0 || ev.clientX >= window.innerWidth || ev.clientY >= window.innerHeight;
    const outside = (await h.isOutside().catch(() => null)) ?? past;
    if (!outside || ended || outgoing) return;
    const mine = p;
    cleanup();
    outgoing = mine;
    try {
      await h.start(mine.ids);
    } finally {
      // Le dépôt sur l'application peut être annoncé juste après la fin du glissement.
      window.setTimeout(() => {
        if (outgoing === mine) {
          outgoing = null;
          highlight(null);
        }
      }, 400);
    }
  };

  const move = (ev: MouseEvent) => {
    if (!ghost) {
      if (Math.abs(ev.clientX - startX) + Math.abs(ev.clientY - startY) < 6) return;
      p = payload();
      if (!p) return cleanup();
      dragging = p;
      ghost = document.createElement("div");
      ghost.className = "drag-ghost";
      ghost.textContent = label();
      document.body.appendChild(ghost);
      document.body.classList.add("is-dragging");
    }
    ev.preventDefault();
    ghost.style.transform = `translate(${ev.clientX + 12}px, ${ev.clientY + 8}px)`;
    void tryOut(ev);
    const t = targetAt(ev.clientX, ev.clientY, p!.kind);
    if (t !== over) {
      over?.classList.remove("drop-over");
      t?.classList.add("drop-over");
      over = t;
    }
  };
  const up = (ev: MouseEvent) => {
    if (ghost && p) {
      justDragged = true;
      window.setTimeout(() => (justDragged = false), 0);
      const t = targetAt(ev.clientX, ev.clientY, p.kind);
      if (t) targets.get(t)?.onDrop(p, ev);
    } else {
      onNoDrag?.();
    }
    cleanup();
  };
  const key = (ev: KeyboardEvent) => {
    if (ev.key === "Escape") cleanup();
  };
  function cleanup() {
    ended = true;
    window.removeEventListener("mousemove", move);
    window.removeEventListener("mouseup", up);
    window.removeEventListener("keydown", key, true);
    over?.classList.remove("drop-over");
    ghost?.remove();
    document.body.classList.remove("is-dragging");
    dragging = null;
  }
  window.addEventListener("mousemove", move);
  window.addEventListener("mouseup", up);
  window.addEventListener("keydown", key, true);
}

/** Déclare un élément comme cible de dépôt pour un type de contenu. */
export function useDropTarget<T extends HTMLElement>(kind: Payload["kind"], onDrop: (p: Payload, ev: MouseEvent) => void, enabled = true): RefObject<T | null> {
  const ref = useRef<T | null>(null);
  const handler = useRef(onDrop);
  handler.current = onDrop;
  useEffect(() => {
    const el = ref.current;
    if (!el || !enabled) return;
    targets.set(el, { kind, onDrop: (p, ev) => handler.current(p, ev) });
    return () => {
      targets.delete(el);
    };
  }, [kind, enabled]);
  return ref;
}
