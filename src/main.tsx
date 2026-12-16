import React from "react";
import ReactDOM from "react-dom/client";
import "./styles/tokens.css";
import "./styles/app.css";
import "./i18n";
import App from "./App";
import { logMessage } from "./core/api";
import { installBrowserShortcutBlocker } from "./core/shortcuts";
import { installShortcutDispatcher } from "./core/keys";
import { installCutTextTooltips } from "./core/tooltips";
import { applyTheme, isThemeSetting, resolveTheme, systemPrefersDark } from "./core/theme";

// Évite un éclair blanc : on applique tout de suite le dernier thème connu.
// La valeur de référence reste celle de la base, chargée juste après.
try {
  const cached = localStorage.getItem("theme");
  if (isThemeSetting(cached)) applyTheme(resolveTheme(cached, systemPrefersDark()));
} catch {
  /* stockage indisponible : thème clair par défaut */
}

installBrowserShortcutBlocker();
installShortcutDispatcher();
installCutTextTooltips();

window.addEventListener("error", (e) => logMessage("error", `Erreur interface : ${e.message}`));
// Action demandée par l'utilisateur et restée sans réponse : on le dit à l'écran, pas seulement
// dans le journal (0.9.46). Une tâche de fond, loin de tout clic, reste discrète.
let lastAction = 0;
for (const type of ["pointerdown", "keydown"]) window.addEventListener(type, () => (lastAction = Date.now()), true);
window.addEventListener("unhandledrejection", (e) => {
  const r = e.reason as { code?: string; detail?: string } | undefined;
  logMessage("error", `Promesse rejetée : ${r && typeof r === "object" && "code" in r ? JSON.stringify(r) : String(e.reason)}`);
  if (Date.now() - lastAction < 10_000) window.dispatchEvent(new CustomEvent("app:failed", { detail: r?.code ?? "" }));
});

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
