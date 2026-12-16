/** Texte coupé par « … » : le nom entier apparaît au survol, partout dans l'application. */
export function installCutTextTooltips() {
  let shown: HTMLElement | null = null;
  document.addEventListener("mouseover", (e) => {
    if (shown) {
      shown.removeAttribute("title");
      shown = null;
    }
    let el = e.target instanceof HTMLElement ? e.target : null;
    if (el?.closest("[title]")) return;
    for (let i = 0; el && i < 3; i++, el = el.parentElement) {
      if (el.scrollWidth <= el.clientWidth + 1 || getComputedStyle(el).textOverflow !== "ellipsis") continue;
      const text = el.textContent?.trim();
      if (!text) return;
      el.title = text;
      shown = el;
      return;
    }
  });
}
