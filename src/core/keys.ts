/**
 * Moteur de raccourcis (lot A1) : notation des combinaisons, raccourcis modifiés par
 * l'utilisateur, conflits, combinaisons réservées et répartition des touches vers les actions.
 *
 * Notation enregistrée : modificateurs puis touche, séparés par « + » : « Mod+Shift+K ».
 * « Mod » = Cmd sur macOS, Ctrl sur Windows (un même réglage marche sur les deux).
 */
import { useEffect, useRef, useSyncExternalStore } from "react";
import { ACTIONS, ACTION_BY_ID, WINDOW_TOOLS, type ActionDef, type Tool } from "./actions";

export const IS_MAC = typeof navigator !== "undefined" && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

const MODIFIER_KEYS = new Set(["Control", "Meta", "Shift", "Alt", "AltGraph", "OS", "Hyper", "Super"]);
const NAMED: Record<string, string> = { " ": "Space", Spacebar: "Space", Esc: "Escape", Del: "Delete", Left: "ArrowLeft", Right: "ArrowRight", Up: "ArrowUp", Down: "ArrowDown" };

/** Combinaison d'un appui clavier (null : modificateur seul). */
export function comboFromEvent(e: Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "metaKey" | "altKey" | "shiftKey">, mac = IS_MAC): string | null {
  if (!e.key || MODIFIER_KEYS.has(e.key)) return null;
  let key = NAMED[e.key] ?? e.key;
  let shift = e.shiftKey;
  const digit = /^(?:Digit|Numpad)(\d)$/.exec(e.code ?? "");
  if (digit) {
    // Rangée des chiffres (AZERTY compris : « & » sans Maj) et pavé numérique.
    key = digit[1];
    shift = false;
  } else if (key.length === 1) {
    if (/[a-z]/i.test(key)) key = key.toUpperCase();
    else shift = false; // caractère obtenu avec Maj (« / » sur AZERTY) : Maj ne compte pas
  }
  const parts: string[] = [];
  if (mac ? e.metaKey : e.ctrlKey) parts.push("Mod");
  if (mac && e.ctrlKey) parts.push("Ctrl");
  if (!mac && e.metaKey) parts.push("Meta");
  if (e.altKey) parts.push("Alt");
  if (shift) parts.push("Shift");
  parts.push(key);
  return parts.join("+");
}

/** Normalise une combinaison saisie à la main ou importée (ordre des modificateurs, casse). */
export function normalizeCombo(c: string): string {
  const parts = c.split("+").map((p) => p.trim()).filter(Boolean);
  if (parts.length === 0) return "";
  // « Ctrl++ » : la touche « + » elle-même.
  if (c.endsWith("++")) parts.push("+");
  const key = parts[parts.length - 1];
  const mods = new Set(parts.slice(0, -1).map((m) => ({ cmd: "Mod", ctrl: "Ctrl", control: "Ctrl", alt: "Alt", option: "Alt", shift: "Shift", maj: "Shift", mod: "Mod", meta: "Meta" })[m.toLowerCase()] ?? m));
  const k = key.length === 1 && /[a-z]/i.test(key) ? key.toUpperCase() : NAMED[key] ?? key;
  return [...["Mod", "Ctrl", "Meta", "Alt", "Shift"].filter((m) => mods.has(m)), k].join("+");
}

const ARROWS: Record<string, string> = { ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓" };

/** Texte affiché d'une combinaison (symboles natifs sur Mac). `names` : touches traduites. */
export function formatCombo(c: string, names: Record<string, string> = {}, mac = IS_MAC): string {
  if (!c) return "";
  const parts = c.split("+");
  const key = c.endsWith("++") ? "+" : parts[parts.length - 1];
  const mods = c.endsWith("++") ? parts.slice(0, -2) : parts.slice(0, -1);
  const keyText = ARROWS[key] ?? names[key] ?? key;
  if (mac) {
    const sym: Record<string, string> = { Mod: "⌘", Ctrl: "⌃", Alt: "⌥", Shift: "⇧", Meta: "⌘" };
    return mods.map((m) => sym[m] ?? m).join("") + keyText;
  }
  const txt: Record<string, string> = { Mod: "Ctrl", Ctrl: "Ctrl", Alt: "Alt", Shift: names.Shift ?? "Maj", Meta: "Win" };
  return [...mods.map((m) => txt[m] ?? m), keyText].join("+");
}

/** Combinaisons réservées par le système : refusées (clé de l'explication), sinon null. */
export function reservedReason(c: string, mac = IS_MAC): string | null {
  const n = normalizeCombo(c);
  const mac_ = ["Mod+Q", "Mod+Tab", "Mod+Space", "Mod+H", "Mod+M", "Mod+Alt+Escape", "Mod+Shift+3", "Mod+Shift+4", "Mod+Shift+5", "Ctrl+Space"];
  const win = ["Alt+F4", "Alt+Tab", "Mod+Alt+Delete", "Mod+Escape", "Mod+Shift+Escape", "Alt+Space", "Alt+Escape"];
  if ((mac ? mac_ : win).includes(n)) return "system";
  if (!mac && n.split("+").includes("Meta")) return "windowsKey";
  // Touches de lecture du clavier : seulement pour le lecteur (la vérification est ailleurs).
  if (["Tab", "Shift+Tab"].includes(n)) return "navigation";
  return null;
}

// =====================================================================
// Raccourcis de l'utilisateur
// =====================================================================

type Overrides = Record<string, string[]>;
let overrides: Overrides = {};
let version = 0;
const listeners = new Set<() => void>();

/** Raccourcis modifiés, lus depuis le réglage « shortcuts » (JSON). */
export function setOverridesJson(json: string | undefined) {
  let next: Overrides = {};
  try {
    const raw = JSON.parse(json || "{}") as Record<string, unknown>;
    for (const [id, v] of Object.entries(raw)) {
      if (ACTION_BY_ID[id] && Array.isArray(v)) next[id] = v.filter((x): x is string => typeof x === "string").map(normalizeCombo).filter(Boolean).slice(0, 2);
    }
  } catch {
    next = {};
  }
  if (JSON.stringify(next) === JSON.stringify(overrides)) return;
  overrides = next;
  version++;
  listeners.forEach((l) => l());
}

export const overridesJson = (o: Overrides = overrides) => JSON.stringify(o);
export const currentOverrides = () => overrides;

/** Raccourcis effectifs d'une action. */
export function bindingsOf(id: string, o: Overrides = overrides): string[] {
  const a = ACTION_BY_ID[id];
  if (!a) return [];
  return o[id] ?? a.defaults;
}

/** Re-rendu quand les raccourcis changent. */
export function useShortcutsVersion(): number {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => version,
  );
}

/** Deux actions se gênent-elles ? Même outil, ou l'une est « partout » (sauf fenêtres). */
export function clash(a: ActionDef, b: ActionDef): boolean {
  if (a.id === b.id) return false;
  if (a.tool === b.tool) return true;
  const win = (x: ActionDef) => WINDOW_TOOLS.includes(x.tool);
  if (win(a) || win(b)) return false;
  return a.scope === "global" || b.scope === "global";
}

/** Action qui utilise déjà cette combinaison et gênerait `id`, sinon null. */
export function conflictOf(id: string, combo: string, o: Overrides = overrides): ActionDef | null {
  const me = ACTION_BY_ID[id];
  const c = normalizeCombo(combo);
  return ACTIONS.find((a) => clash(me, a) && bindingsOf(a.id, o).includes(c)) ?? null;
}

// =====================================================================
// Répartition des touches vers les actions
// =====================================================================

type Handler = { fn: (e: KeyboardEvent) => void; enabled: boolean };
const handlers = new Map<string, Set<Handler>>();

/** Branche une action sur une fonction tant que le composant est affiché (et `enabled`). */
export function useAction(id: string, fn: (e: KeyboardEvent) => void, enabled = true) {
  const ref = useRef<Handler>({ fn, enabled });
  ref.current.fn = fn;
  ref.current.enabled = enabled;
  useEffect(() => {
    const h = ref.current;
    if (!handlers.has(id)) handlers.set(id, new Set());
    handlers.get(id)!.add(h);
    return () => {
      handlers.get(id)?.delete(h);
    };
  }, [id]);
}

/** Outils dont des actions sont actives en ce moment (aide-mémoire). */
export function activeTools(): Set<Tool> {
  const out = new Set<Tool>();
  for (const [id, set] of handlers) {
    if ([...set].some((h) => h.enabled) && ACTION_BY_ID[id]) out.add(ACTION_BY_ID[id].tool);
  }
  return out;
}

/** Lance une action (palette, raccourci système). Vrai si une fonction l'a prise. */
export function runAction(id: string, e?: KeyboardEvent): boolean {
  const h = [...(handlers.get(id) ?? [])].reverse().find((x) => x.enabled);
  if (!h) return false;
  h.fn(e ?? new KeyboardEvent("keydown"));
  return true;
}

function typingIn(el: EventTarget | null): boolean {
  const t = el as HTMLElement | null;
  return !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
}

/** Action à lancer pour un appui (règles de portée, champs de texte, fenêtres). */
export function resolve(combo: string, ctx: { typing: boolean; windowOpen: boolean }): ActionDef | null {
  const withMod = /(^|\+)(Mod|Ctrl|Alt)\+/.test(combo) || /^F\d{1,2}$/.test(combo);
  const live = ACTIONS.filter((a) => bindingsOf(a.id).includes(combo) && [...(handlers.get(a.id) ?? [])].some((h) => h.enabled));
  const ok = live.filter((a) => {
    if (ctx.typing && !(a.inFields && withMod)) return false;
    if (ctx.windowOpen) return WINDOW_TOOLS.includes(a.tool) || !!a.everywhere;
    return true;
  });
  // L'action propre à l'outil affiché passe avant une action « partout ».
  return ok.find((a) => a.scope === "tool") ?? ok[0] ?? null;
}

/** Saisie d'un raccourci en cours (Réglages) : les touches ne lancent rien. */
let capturing = false;
export function setCapturing(on: boolean) {
  capturing = on;
}

let installed = false;
/** Écoute du clavier, une seule fois pour toute l'application. */
export function installShortcutDispatcher() {
  if (installed) return;
  installed = true;
  window.addEventListener(
    "keydown",
    (e) => {
      if (capturing) return;
      const combo = comboFromEvent(e);
      if (!combo) return;
      const a = resolve(combo, { typing: typingIn(e.target), windowOpen: !!document.querySelector(".modal, .dialog, .onboarding") });
      if (!a) return;
      e.preventDefault();
      e.stopPropagation();
      runAction(a.id, e);
    },
    { capture: true },
  );
}

// =====================================================================
// Raccourcis système (application au second plan)
// =====================================================================

const ACCEL_KEY: Record<string, string> = { ArrowLeft: "Left", ArrowRight: "Right", ArrowUp: "Up", ArrowDown: "Down", Escape: "Esc" };

/** Combinaison → raccourci système (null si elle n'a pas de modificateur : trop gênant hors de l'application). */
export function toAccelerator(c: string): string | null {
  const parts = normalizeCombo(c).split("+");
  const key = parts.pop()!;
  if (key.startsWith("Media")) return parts.length ? null : key;
  if (!parts.some((p) => p === "Mod" || p === "Ctrl" || p === "Alt")) return null;
  const mods = parts.map((p) => ({ Mod: "CommandOrControl", Ctrl: "Control", Alt: "Alt", Shift: "Shift" })[p] ?? p);
  return [...mods, ACCEL_KEY[key] ?? key].join("+");
}

/** (Ré)inscrit les raccourcis système des actions qui le permettent. Renvoie ceux refusés. */
export async function syncSystemShortcuts(enabled: boolean): Promise<string[]> {
  const inTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  if (!inTauri) return [];
  const gs = await import("@tauri-apps/plugin-global-shortcut");
  await gs.unregisterAll().catch(() => {});
  if (!enabled) return [];
  const refused: string[] = [];
  for (const a of ACTIONS.filter((x) => x.system)) {
    for (const c of bindingsOf(a.id)) {
      const acc = toAccelerator(c);
      if (!acc) continue;
      try {
        await gs.register(acc, (ev) => {
          if (ev.state === "Pressed") runAction(a.id);
        });
      } catch {
        refused.push(c);
      }
    }
  }
  return refused;
}
