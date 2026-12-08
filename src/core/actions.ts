/**
 * Registre d'actions (lot A1) : toute action de l'application, avec son outil, sa portée et ses
 * raccourcis par défaut. Les menus, la palette de commandes, l'aide-mémoire, l'écran
 * Réglages › Raccourcis et le moteur de raccourcis (`core/keys.ts`) lisent tous ce registre.
 *
 * Libellé : `shortcuts.actions.<id>` (ou `labelKey`), description : `shortcuts.desc.<id>`,
 * en français et en anglais (vérifié par un test).
 */

/** Outils, dans l'ordre d'affichage de l'écran des raccourcis. */
export const TOOLS = ["general", "library", "search", "split", "player", "continuous", "review", "setlist", "studio", "djedit", "bpmTap", "help"] as const;
export type Tool = (typeof TOOLS)[number];

/** Outils qui vivent dans une fenêtre : leurs raccourcis ne gênent pas ceux de l'écran derrière. */
export const WINDOW_TOOLS: Tool[] = ["djedit", "bpmTap"];

export interface ActionDef {
  id: string;
  tool: Tool;
  /** « global » : partout ; « tool » : seulement quand l'outil est affiché. */
  scope: "global" | "tool";
  /** Raccourcis par défaut (deux au plus), notation de `core/keys.ts` (« Mod+Shift+K »). */
  defaults: string[];
  /** Libellé déjà existant ailleurs (sinon `shortcuts.actions.<id>`). */
  labelKey?: string;
  /** Raccourci non modifiable (navigation interne), affiché pour information. */
  fixed?: string;
  /** Actif aussi quand le curseur est dans un champ de texte (combinaisons avec Mod seulement). */
  inFields?: boolean;
  /** Actif aussi quand une fenêtre est ouverte. */
  everywhere?: boolean;
  /** Peut fonctionner quand l'application n'est pas au premier plan (option « Raccourcis système »). */
  system?: boolean;
  /** Action d'un menu « … » (identifiant de l'entrée du menu). */
  menu?: string;
}

const menu = (id: string, labelKey: string, tool: Tool = "library"): ActionDef => ({ id: `menu.${id}`, tool, scope: "tool", defaults: [], labelKey, menu: id });

export const ACTIONS: ActionDef[] = [
  // ---------- Général ----------
  { id: "general.palette", tool: "general", scope: "global", defaults: ["Mod+K"], inFields: true, everywhere: false },
  { id: "general.undo", tool: "general", scope: "global", defaults: ["Mod+Z"] },
  { id: "general.redo", tool: "general", scope: "global", defaults: ["Mod+Shift+Z", "Mod+Y"] },
  { id: "general.toggleDetail", tool: "general", scope: "global", defaults: ["Mod+I"], inFields: true },
  { id: "general.goLibrary", tool: "general", scope: "global", defaults: [] },
  { id: "general.goInbox", tool: "general", scope: "global", defaults: [] },
  { id: "general.goReview", tool: "general", scope: "global", defaults: [] },
  { id: "general.goSets", tool: "general", scope: "global", defaults: [] },
  { id: "general.goSettings", tool: "general", scope: "global", defaults: [] },
  { id: "general.toggleTheme", tool: "general", scope: "global", defaults: [] },
  { id: "general.addFolder", tool: "general", scope: "global", defaults: [] },
  // ---------- Recherche ----------
  { id: "search.focus", tool: "search", scope: "global", defaults: ["Mod+F"], inFields: true },
  // ---------- Vue partagée (lot C1) ----------
  { id: "split.toggle", tool: "split", scope: "global", defaults: ["Mod+Alt+S"] },
  { id: "split.switch", tool: "split", scope: "tool", defaults: ["Mod+Alt+ArrowRight", "Mod+Alt+ArrowLeft"] },
  { id: "split.stack", tool: "split", scope: "tool", defaults: [] },
  // ---------- Lecture continue (lot C2) ----------
  { id: "continuous.skip", tool: "continuous", scope: "tool", defaults: ["Mod+Alt+N"] },
  { id: "continuous.stop", tool: "continuous", scope: "tool", defaults: [] },
  { id: "continuous.fullscreen", tool: "continuous", scope: "tool", defaults: ["Mod+Shift+F"] },
  // ---------- Studio (lot E) ----------
  { id: "studio.playA", tool: "studio", scope: "tool", defaults: ["Q"] },
  { id: "studio.playB", tool: "studio", scope: "tool", defaults: ["P"] },
  { id: "studio.syncB", tool: "studio", scope: "tool", defaults: ["S"] },
  { id: "studio.prepare", tool: "studio", scope: "tool", defaults: ["Mod+Enter"] },
  { id: "studio.replay", tool: "studio", scope: "tool", defaults: ["R"] },
  { id: "studio.record", tool: "studio", scope: "tool", defaults: ["Shift+R"] },
  { id: "search.online", tool: "search", scope: "global", defaults: ["Mod+L"] },
  { id: "search.addWishlist", tool: "search", scope: "tool", defaults: ["Mod+D"], inFields: true },
  // ---------- Bibliothèque ----------
  { id: "library.rename", tool: "library", scope: "tool", defaults: ["Mod+R"] },
  { id: "library.reveal", tool: "library", scope: "tool", defaults: ["Mod+Shift+R"] },
  { id: "library.pasteCover", tool: "library", scope: "tool", defaults: ["Mod+V"] },
  { id: "library.editTitle", tool: "library", scope: "tool", defaults: ["F2"] },
  { id: "library.rate0", tool: "library", scope: "tool", defaults: ["0"] },
  { id: "library.rate1", tool: "library", scope: "tool", defaults: ["1"] },
  { id: "library.rate2", tool: "library", scope: "tool", defaults: ["2"] },
  { id: "library.rate3", tool: "library", scope: "tool", defaults: ["3"] },
  { id: "library.rate4", tool: "library", scope: "tool", defaults: ["4"] },
  { id: "library.rate5", tool: "library", scope: "tool", defaults: ["5"] },
  { id: "library.navigate", tool: "library", scope: "tool", defaults: [], fixed: "↑ ↓ ⇞ ⇟ ⇱ ⇲" },
  { id: "library.selectAll", tool: "library", scope: "tool", defaults: [], fixed: "Mod+A" },
  { id: "library.playRow", tool: "library", scope: "tool", defaults: [], fixed: "Enter" },
  menu("analyze", "actions.analyzeAll"),
  menu("latin", "actions.latin"),
  menu("languages", "actions.languages"),
  menu("continuous", "actions.continuous"),
  menu("import-playlist", "actions.importPlaylist", "general"),
  menu("tour", "help.tour.again", "help"),
  menu("bug-report", "bug.menu", "help"),
  menu("export-to", "actions.exportTo"),
  menu("playlist-add", "actions.addToPlaylist"),
  menu("clean", "actions.clean"),
  menu("parse", "actions.parse"),
  menu("swap", "actions.swap"),
  menu("copy", "actions.copyTags"),
  menu("paste", "actions.pasteTags"),
  menu("quarantine", "actions.quarantine"),
  menu("convert", "actions.convertLossless"),
  menu("tags", "actions.tags"),
  menu("usb", "actions.usbCopy"),
  menu("remaster", "actions.remaster"),
  menu("dates", "actions.repairDates"),
  menu("similar", "actions.similar"),
  menu("transition", "actions.transition"),
  menu("djedit", "actions.djedit"),
  menu("stems", "actions.stems"),
  menu("usbcheck", "actions.usbCheck", "general"),
  menu("bpmtap", "actions.bpmTap", "general"),
  // ---------- Lecteur ----------
  { id: "player.playPause", tool: "player", scope: "global", defaults: ["Space", "MediaPlayPause"], system: true },
  { id: "player.next", tool: "player", scope: "global", defaults: ["Shift+ArrowRight", "MediaTrackNext"], system: true },
  { id: "player.prev", tool: "player", scope: "global", defaults: ["Shift+ArrowLeft", "MediaTrackPrevious"], system: true },
  { id: "player.seekBack", tool: "player", scope: "global", defaults: ["ArrowLeft"] },
  { id: "player.seekFwd", tool: "player", scope: "global", defaults: ["ArrowRight"] },
  // ---------- À valider ----------
  { id: "review.accept", tool: "review", scope: "tool", defaults: ["Enter"] },
  { id: "review.reject", tool: "review", scope: "tool", defaults: ["Escape"] },
  { id: "review.next", tool: "review", scope: "tool", defaults: ["ArrowDown"] },
  { id: "review.prev", tool: "review", scope: "tool", defaults: ["ArrowUp"] },
  { id: "review.pick", tool: "review", scope: "tool", defaults: [], fixed: "1 … 9" },
  // ---------- DJ edit (fenêtre) ----------
  { id: "djedit.play", tool: "djedit", scope: "tool", defaults: ["Space"] },
  { id: "djedit.loop", tool: "djedit", scope: "tool", defaults: ["L"] },
  { id: "djedit.tap", tool: "djedit", scope: "tool", defaults: ["T"] },
  { id: "djedit.back", tool: "djedit", scope: "tool", defaults: ["ArrowLeft"] },
  { id: "djedit.fwd", tool: "djedit", scope: "tool", defaults: ["ArrowRight"] },
  { id: "djedit.back4", tool: "djedit", scope: "tool", defaults: ["Shift+ArrowLeft"] },
  { id: "djedit.fwd4", tool: "djedit", scope: "tool", defaults: ["Shift+ArrowRight"] },
  { id: "djedit.start", tool: "djedit", scope: "tool", defaults: ["Home"] },
  { id: "djedit.end", tool: "djedit", scope: "tool", defaults: ["End"] },
  { id: "djedit.undo", tool: "djedit", scope: "tool", defaults: ["Mod+Z"] },
  { id: "djedit.redo", tool: "djedit", scope: "tool", defaults: ["Mod+Y", "Mod+Shift+Z"] },
  { id: "djedit.delete", tool: "djedit", scope: "tool", defaults: ["Delete"] },
  // ---------- Outil BPM (fenêtre) ----------
  { id: "bpmTap.tap", tool: "bpmTap", scope: "tool", defaults: ["Space", "T"] },
  // ---------- Aide ----------
  { id: "help.cheatsheet", tool: "help", scope: "global", defaults: ["Mod+/"], inFields: true, everywhere: true },
  { id: "help.open", tool: "help", scope: "global", defaults: ["F1"], inFields: true },
  { id: "help.tour", tool: "help", scope: "global", defaults: [] },
];

export const ACTION_BY_ID: Record<string, ActionDef> = Object.fromEntries(ACTIONS.map((a) => [a.id, a]));

export const labelKeyOf = (a: ActionDef) => a.labelKey ?? `shortcuts.actions.${a.id}`;
export const descKeyOf = (a: ActionDef) => `shortcuts.desc.${a.id}`;
/** Identifiant d'aide de l'action (lot F). */
export const helpIdOf = (a: ActionDef) => `action:${a.id}`;
