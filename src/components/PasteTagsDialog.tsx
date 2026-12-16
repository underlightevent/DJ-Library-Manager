import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { Changes } from "../core/edit";
import { Modal } from "./Modal";

type Field = "title" | "version" | "artists" | "album" | "year" | "genre" | "bpm" | "key" | "rating";
const FIELDS: Field[] = ["artists", "album", "year", "genre", "rating", "title", "version", "bpm", "key"];
/** Propres à chaque morceau : décochés au départ. */
const PERSONAL = new Set<Field>(["title", "version", "bpm", "key"]);

const isEmpty = (v: Changes[Field]) => v == null || v === "" || v === 0 || (Array.isArray(v) && v.length === 0);

/** Choix des champs à coller. Un champ vide du morceau copié n'efface jamais rien. */
export function PasteTagsDialog({ tags, count, onClose, onPaste }: { tags: Changes; count: number; onClose: () => void; onPaste: (c: Changes) => void }) {
  const { t } = useTranslation();
  const [on, setOn] = useState<Set<Field>>(() => new Set(FIELDS.filter((f) => !isEmpty(tags[f]) && !PERSONAL.has(f))));
  const text = (f: Field) => {
    const v = tags[f];
    if (isEmpty(v)) return t("pasteTags.empty");
    return Array.isArray(v) ? v.join(", ") : f === "rating" ? "★".repeat(Number(v)) : String(v);
  };
  const paste = () => {
    const c: Changes = {};
    for (const f of on) Object.assign(c, { [f]: tags[f] });
    onPaste(c);
    onClose();
  };
  return (
    <Modal
      title={t("pasteTags.title", { count })}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>{t("common.cancel")}</button>
          <button className="btn btn-primary" disabled={on.size === 0} onClick={paste}>{t("pasteTags.apply")}</button>
        </>
      }
    >
      <p className="hint">{t("pasteTags.hint")}</p>
      <ul className="paste-fields">
        {FIELDS.map((f) => (
          <li key={f}>
            <label>
              <input
                type="checkbox"
                disabled={isEmpty(tags[f])}
                checked={on.has(f)}
                onChange={() => setOn((s) => { const n = new Set(s); if (!n.delete(f)) n.add(f); return n; })}
              />
              <span className="paste-name">{t(`fields.${f}`)}</span>
              <span className={isEmpty(tags[f]) ? "muted" : ""}>{text(f)}</span>
            </label>
          </li>
        ))}
      </ul>
    </Modal>
  );
}
