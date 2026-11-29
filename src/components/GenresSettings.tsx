import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Check, Pencil, Plus, Trash2, X } from "lucide-react";
import { genreAdd, genreDelete, genreRename, genresList, type GenreInfo } from "../core/genres";
import { onEvent } from "../core/library";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

/** Réglages › Genres : le catalogue proposé à la saisie (évite les doublons). */
export function GenresSettings({ onToast }: { onToast: Toast }) {
  const { t, i18n } = useTranslation();
  const [list, setList] = useState<GenreInfo[]>([]);
  const [name, setName] = useState("");
  const [editing, setEditing] = useState<{ old: string; value: string; apply: boolean } | null>(null);
  const [filter, setFilter] = useState("");
  const refresh = () => {
    void genresList().then(setList).catch(() => {});
    window.dispatchEvent(new Event("genres:changed"));
  };
  useEffect(refresh, []);
  useEffect(() => onEvent("library:changed", refresh), []);
  const add = async () => {
    if (!name.trim()) return;
    const kept = await genreAdd(name);
    onToast(t("genres.added", { name: kept }));
    setName("");
    refresh();
  };
  const save = async () => {
    if (!editing || !editing.value.trim()) return;
    const n = await genreRename(editing.old, editing.value, editing.apply);
    onToast(editing.apply ? t("genres.renamedApplied", { count: n }) : t("genres.renamed"));
    setEditing(null);
    refresh();
  };
  const fold = (s: string) => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
  const shown = list.filter((g) => !filter || fold(g.name).includes(fold(filter)));
  return (
    <section>
      <h2>{t("genres.title")}</h2>
      <p className="hint">{t("genres.hint")}</p>
      <div className="folder-actions">
        <input
          className="text-input"
          value={name}
          placeholder={t("genres.newPlaceholder")}
          onChange={(e) => setName(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void add()}
          aria-label={t("genres.newPlaceholder")}
        />
        <button className="btn" onClick={() => void add()} disabled={!name.trim()}>
          <Plus size={14} aria-hidden /> {t("genres.add")}
        </button>
        <span className="spacer" />
        <input className="text-input" value={filter} placeholder={t("genres.filter")} onChange={(e) => setFilter(e.target.value)} aria-label={t("genres.filter")} />
      </div>
      <ul className="genre-list">
        {shown.map((g) =>
          editing?.old === g.name ? (
            <li key={g.name} className="editing">
              <input className="text-input" autoFocus value={editing.value} onChange={(e) => setEditing({ ...editing, value: e.target.value })} onKeyDown={(e) => e.key === "Enter" && void save()} aria-label={t("genres.rename")} />
              {g.count > 0 && (
                <label className="small">
                  <input type="checkbox" checked={editing.apply} onChange={(e) => setEditing({ ...editing, apply: e.target.checked })} /> {t("genres.applyTracks", { count: g.count })}
                </label>
              )}
              <button className="icon-btn" onClick={() => void save()} aria-label={t("common.ok")} title={t("common.ok")}><Check size={16} aria-hidden /></button>
              <button className="icon-btn" onClick={() => setEditing(null)} aria-label={t("common.cancel")} title={t("common.cancel")}><X size={16} aria-hidden /></button>
            </li>
          ) : (
            <li key={g.name}>
              <span className="genre-name">{g.name}</span>
              <span className="small muted tabular">{t("genres.count", { count: g.count, n: g.count.toLocaleString(i18n.language) })}</span>
              <span className="spacer" />
              <button className="icon-btn" onClick={() => setEditing({ old: g.name, value: g.name, apply: true })} aria-label={t("genres.rename")} title={t("genres.rename")}><Pencil size={14} aria-hidden /></button>
              <button
                className="icon-btn"
                onClick={() => {
                  void genreDelete(g.name).then(refresh);
                  onToast(t("genres.deleted", { name: g.name }), { label: t("common.undo"), run: () => void genreAdd(g.name).then(refresh) });
                }}
                aria-label={t("genres.delete")}
                title={t("genres.deleteHint")}
              >
                <Trash2 size={14} aria-hidden />
              </button>
            </li>
          ),
        )}
      </ul>
      {list.length === 0 && <p className="muted small">{t("genres.empty")}</p>}
    </section>
  );
}
