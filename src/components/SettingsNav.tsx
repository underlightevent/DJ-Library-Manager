import { useEffect, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { Search, X } from "lucide-react";

const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

/** Texte d'une rubrique tel qu'on le cherche : titres, libellés, aides, textes des champs. */
function textOf(el: HTMLElement): string {
  const extra = [...el.querySelectorAll<HTMLElement>("[placeholder], [aria-label], [title]")].flatMap((x) => ["placeholder", "aria-label", "title"].map((a) => x.getAttribute(a) ?? ""));
  return fold(`${el.textContent ?? ""} ${extra.join(" ")}`);
}

/**
 * Réglages : sommaire toujours visible et recherche. Les rubriques sont lues dans la page (chaque
 * `section` et son titre) : une nouvelle rubrique apparaît donc toute seule dans le sommaire.
 */
export function SettingsNav({ children }: { children: ReactNode }) {
  const { t } = useTranslation();
  const body = useRef<HTMLDivElement>(null);
  const [items, setItems] = useState<string[]>([]);
  const [search, setSearch] = useState("");
  const [current, setCurrent] = useState(0);
  const [none, setNone] = useState(false);
  const [visible, setVisible] = useState<Set<number>>(new Set());

  const sections = () => [...(body.current?.querySelectorAll<HTMLElement>("section") ?? [])].filter((s) => s.querySelector("h2"));

  useEffect(() => {
    const el = body.current;
    if (!el) return;
    const refresh = () => {
      const list = sections();
      const names = list.map((s) => s.querySelector("h2")?.textContent?.trim() ?? "");
      setItems((old) => (old.join("\n") === names.join("\n") ? old : names));
      const words = fold(search.trim()).split(/\s+/).filter(Boolean);
      const shown = new Set<number>();
      list.forEach((s, i) => {
        const text = words.length ? textOf(s) : "";
        const ok = words.every((w) => text.includes(w));
        if (ok) shown.add(i);
        if (s.hidden !== !ok) s.hidden = !ok;
      });
      setVisible((old) => (old.size === shown.size && [...shown].every((i) => old.has(i)) ? old : shown));
      setNone(words.length > 0 && shown.size === 0);
    };
    refresh();
    const mo = new MutationObserver(refresh);
    mo.observe(el, { childList: true, subtree: true, characterData: true });
    return () => mo.disconnect();
  }, [search]);

  // Rubrique en haut de l'écran, montrée dans le sommaire.
  useEffect(() => {
    const scroller = body.current?.closest<HTMLElement>(".main");
    if (!scroller) return;
    const on = () => {
      const top = scroller.getBoundingClientRect().top + 80;
      const list = sections();
      let at = list.findIndex((s) => !s.hidden);
      list.forEach((s, i) => {
        if (!s.hidden && s.getBoundingClientRect().top <= top) at = i;
      });
      // Tout en bas : les dernières rubriques, trop courtes, n'atteignent jamais le haut.
      if (scroller.scrollTop + scroller.clientHeight >= scroller.scrollHeight - 4) at = list.length - 1;
      setCurrent(Math.max(0, at));
    };
    scroller.addEventListener("scroll", on, { passive: true });
    return () => scroller.removeEventListener("scroll", on);
  }, []);

  const go = (i: number) => {
    sections()[i]?.scrollIntoView({ block: "start" });
    setCurrent(i);
  };

  return (
    <div className="settings-layout">
      <aside className="settings-nav">
        <label className="search">
          <Search size={16} aria-hidden />
          <input type="text" value={search} placeholder={t("settings.search")} aria-label={t("settings.search")} onChange={(e) => setSearch(e.target.value)} />
          {search && (
            <button className="icon-btn small" onClick={() => setSearch("")} aria-label={t("topbar.clearSearch")}>
              <X size={14} aria-hidden />
            </button>
          )}
        </label>
        <nav aria-label={t("settings.toc")}>
          {items.map((name, i) =>
            visible.has(i) ? (
              <button key={`${i}-${name}`} className="settings-link" aria-current={i === current ? "true" : undefined} title={name} onClick={() => go(i)}>
                {name}
              </button>
            ) : null,
          )}
        </nav>
        <select className="text-input settings-jump" value={current} aria-label={t("settings.toc")} onChange={(e) => go(Number(e.target.value))}>
          {items.map((name, i) => (visible.has(i) ? <option key={`${i}-${name}`} value={i}>{name}</option> : null))}
        </select>
      </aside>
      <div className="settings" ref={body}>
        {children}
        {none && <p className="muted">{t("settings.searchNone", { text: search.trim() })}</p>}
      </div>
    </div>
  );
}
