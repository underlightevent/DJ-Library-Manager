import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import type { MoreAction } from "./TopBar";

type Item = (MoreAction & { danger?: boolean }) | "sep";

/** Menu du clic droit sur les morceaux : les actions les plus utiles au quotidien. */
export function RowContextMenu({ x, y, items, onClose }: { x: number; y: number; items: Item[]; onClose: () => void }) {
  const { t } = useTranslation();
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: x, top: y });
  // Le menu reste dans la fenêtre (près des bords droit et bas).
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const r = el.getBoundingClientRect();
    setPos({ left: Math.max(4, Math.min(x, window.innerWidth - r.width - 4)), top: Math.max(4, Math.min(y, window.innerHeight - r.height - 4)) });
  }, [x, y]);
  useEffect(() => {
    ref.current?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        const list = [...(ref.current?.querySelectorAll<HTMLButtonElement>("button:not(:disabled)") ?? [])];
        const i = list.indexOf(document.activeElement as HTMLButtonElement);
        list[(i + (e.key === "ArrowDown" ? 1 : list.length - 1)) % list.length]?.focus();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);
  // Pas deux séparateurs de suite, ni au début ou à la fin.
  const shown = items.filter((it, i, all) => it !== "sep" || (i > 0 && all[i - 1] !== "sep" && i < all.length - 1));
  return (
    <>
      <div className="menu-backdrop" onClick={onClose} onContextMenu={(e) => { e.preventDefault(); onClose(); }} />
      <div ref={ref} className="menu row-menu" role="menu" aria-label={t("rowMenu.label")} style={pos}>
        {shown.map((it, i) =>
          it === "sep" ? (
            <div key={`s${i}`} className="menu-sep" role="separator" />
          ) : (
            <button
              key={it.id}
              role="menuitem"
              className={`menu-item${it.danger ? " danger" : ""}`}
              disabled={it.disabled}
              onClick={() => {
                onClose();
                void it.run();
              }}
            >
              {it.label}
            </button>
          ),
        )}
      </div>
    </>
  );
}
