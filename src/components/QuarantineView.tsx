import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { FolderSearch, Info, RotateCcw, ShieldAlert, Trash2, Unlink } from "lucide-react";
import { onEvent, pickFolder } from "../core/library";
import type { EditReport } from "../core/edit";
import {
  missingForget,
  missingList,
  quarantineEmpty,
  quarantineList,
  quarantineRestore,
  quarantineSummary,
  relocateApply,
  relocatePreview,
  type MissingItem,
  type QuarantineItem,
  type QuarantineSummary,
  type Relocation,
} from "../core/quality";
import { formatSize } from "../core/format";
import { Modal } from "./Modal";

interface Props {
  onDone: (r: EditReport, key: string) => void;
  onToast: (text: string, action?: { label: string; run: () => void }, kind?: "error") => void;
}

/**
 * Fichiers introuvables (supprimés ou déplacés hors de l'application) : ils ne sont plus montrés
 * dans la bibliothèque. Ici : les retrouver dans un dossier, ou retirer leur fiche.
 */
function MissingSection({ onToast }: { onToast: Props["onToast"] }) {
  const { t } = useTranslation();
  const [items, setItems] = useState<MissingItem[]>([]);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [forget, setForget] = useState<number[] | null>(null);
  const [relocate, setRelocate] = useState<Relocation[] | null>(null);
  const load = useCallback(async () => {
    const list = await missingList();
    setItems(list);
    setSelected((s) => new Set([...s].filter((id) => list.some((i) => i.id === id))));
  }, []);
  useEffect(() => {
    void load();
    return onEvent("library:changed", () => void load());
  }, [load]);
  if (!items.length) return null;
  const ids = [...selected];
  const find = async () => {
    const dir = await pickFolder(t("health.relocatePick"));
    if (!dir) return;
    const found = await relocatePreview(dir);
    if (found.length === 0) return onToast(t("health.relocateNone"));
    setRelocate(found);
  };
  return (
    <section className="missing-section">
      <h2>{t("missing.title", { count: items.length })}</h2>
      <p className="hint small">{t("missing.intro")}</p>
      <div className="folder-actions">
        <button className="btn" onClick={() => void find()}>
          <FolderSearch size={16} aria-hidden /> {t("health.fix.relocate")}
        </button>
        <span className="spacer" />
        <button className="btn btn-danger" onClick={() => setForget(ids.length ? ids : items.map((i) => i.id))}>
          <Unlink size={16} aria-hidden /> {ids.length ? t("missing.forgetSelected", { count: ids.length }) : t("missing.forgetAll")}
        </button>
      </div>
      <table className="plain-table">
        <thead>
          <tr>
            <th>
              <input
                type="checkbox"
                aria-label={t("common.selectAll")}
                checked={selected.size === items.length}
                onChange={(e) => setSelected(new Set(e.target.checked ? items.map((i) => i.id) : []))}
              />
            </th>
            <th>{t("quarantine.file")}</th>
            <th>{t("missing.lastPlace")}</th>
          </tr>
        </thead>
        <tbody>
          {items.map((it) => (
            <tr key={it.id}>
              <td>
                <input
                  type="checkbox"
                  aria-label={it.fileName}
                  checked={selected.has(it.id)}
                  onChange={(e) => {
                    const s = new Set(selected);
                    if (e.target.checked) s.add(it.id);
                    else s.delete(it.id);
                    setSelected(s);
                  }}
                />
              </td>
              <td>
                <div>{it.title ? `${it.artists ?? ""} – ${it.title}` : it.fileName}</div>
                <div className="muted small">{it.fileName}</div>
              </td>
              <td className="dup-path" title={it.relPath}>{it.volumeLabel} · {it.relPath}</td>
            </tr>
          ))}
        </tbody>
      </table>
      {forget && (
        <Modal
          title={t("missing.forgetTitle", { count: forget.length })}
          onClose={() => setForget(null)}
          footer={
            <>
              <button className="btn" onClick={() => setForget(null)}>{t("common.cancel")}</button>
              <button
                className="btn btn-danger"
                onClick={async () => {
                  const n = await missingForget(forget);
                  setForget(null);
                  onToast(t("missing.forgotten", { count: n }));
                  await load();
                }}
              >
                <Unlink size={16} aria-hidden /> {t("missing.forgetButton", { count: forget.length })}
              </button>
            </>
          }
        >
          <p>{t("missing.forgetText")}</p>
        </Modal>
      )}
      {relocate && (
        <Modal
          title={t("health.relocateTitle", { count: relocate.length })}
          onClose={() => setRelocate(null)}
          footer={
            <>
              <button className="btn" onClick={() => setRelocate(null)}>{t("common.cancel")}</button>
              <button
                className="btn btn-primary"
                onClick={async () => {
                  const n = await relocateApply(relocate);
                  setRelocate(null);
                  onToast(t("health.relocated", { count: n }));
                  await load();
                }}
              >
                {t("health.relocateConfirm", { count: relocate.length })}
              </button>
            </>
          }
        >
          <p className="hint small">{t("health.relocateHint")}</p>
          <ul className="small">
            {relocate.slice(0, 50).map((r) => (
              <li key={r.trackId}>{r.newPath}</li>
            ))}
          </ul>
        </Modal>
      )}
    </section>
  );
}

/** Écran Quarantaine : fichiers écartés, restauration en un clic, envoi à la corbeille après confirmation. */
export function QuarantineView({ onDone, onToast }: Props) {
  const { t, i18n } = useTranslation();
  const [items, setItems] = useState<QuarantineItem[] | null>(null);
  const [selected, setSelected] = useState<Set<number>>(new Set());
  const [confirm, setConfirm] = useState<{ ids: number[] | null; summary: QuarantineSummary } | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    const list = await quarantineList();
    setItems(list);
    setSelected((s) => new Set([...s].filter((id) => list.some((i) => i.id === id))));
  }, []);
  useEffect(() => {
    void load();
    return onEvent("library:changed", () => void load());
  }, [load]);

  const date = new Intl.DateTimeFormat(i18n.language, { dateStyle: "medium", timeStyle: "short" });
  const ids = [...selected];

  const restore = async (list: number[]) => {
    onDone(await quarantineRestore(list), "quarantine.restored");
    await load();
  };

  const askEmpty = async (list: number[] | null) => setConfirm({ ids: list, summary: await quarantineSummary(list) });

  const empty = async () => {
    if (!confirm) return;
    setBusy(true);
    try {
      // Pas d'annulation possible ici : les fichiers sont dans la corbeille du système.
      const r = await quarantineEmpty(confirm.ids);
      onDone({ ...r, batchId: null }, "quarantine.emptied");
      setConfirm(null);
      await load();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="settings quarantine">
      <h1>{t("nav.quarantine")}</h1>
      <p className="note-info"><Info size={14} aria-hidden /> {t("quarantine.intro")}</p>
      <div className="folder-actions">
        <button className="btn" disabled={ids.length === 0} onClick={() => void restore(ids)}>
          <RotateCcw size={16} aria-hidden /> {t("quarantine.restore", { count: ids.length })}
        </button>
        <span className="spacer" />
        <button className="btn btn-danger" disabled={!items?.length} onClick={() => void askEmpty(ids.length ? ids : null)}>
          <Trash2 size={16} aria-hidden /> {ids.length ? t("quarantine.trashSelected", { count: ids.length }) : t("quarantine.empty")}
        </button>
      </div>

      {items && items.length === 0 ? (
        <div className="empty small-empty">
          <ShieldAlert size={36} strokeWidth={1.5} className="empty-icon" aria-hidden />
          <p>{t("quarantine.none")}</p>
        </div>
      ) : (
        <table className="plain-table">
          <thead>
            <tr>
              <th>
                <input
                  type="checkbox"
                  aria-label={t("common.selectAll")}
                  checked={!!items?.length && selected.size === items.length}
                  onChange={(e) => setSelected(new Set(e.target.checked ? items?.map((i) => i.id) : []))}
                />
              </th>
              <th>{t("quarantine.file")}</th>
              <th>{t("quarantine.origin")}</th>
              <th>{t("quarantine.reason")}</th>
              <th>{t("quarantine.date")}</th>
              <th className="num">{t("duplicates.size")}</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {items?.map((it) => (
              <tr key={it.id} className={!it.online ? "offline" : ""}>
                <td>
                  <input
                    type="checkbox"
                    aria-label={it.fileName}
                    checked={selected.has(it.id)}
                    onChange={(e) => {
                      const s = new Set(selected);
                      if (e.target.checked) s.add(it.id);
                      else s.delete(it.id);
                      setSelected(s);
                    }}
                  />
                </td>
                <td>
                  <div>{it.title ? `${it.artists ?? ""} – ${it.title}` : it.fileName}</div>
                  <div className="muted small">{it.fileName}</div>
                </td>
                <td className="dup-path" title={it.origRel}>
                  {it.volumeLabel} · {it.origRel}
                  {!it.online && <div className="muted small">{t("quarantine.offline")}</div>}
                  {it.online && !it.exists && <div className="muted small">{t("quarantine.gone")}</div>}
                </td>
                <td>{t(`quarantine.reasons.${it.reason ?? "manual"}`, { defaultValue: it.reason ?? "" })}</td>
                <td className="tabular">{date.format(new Date(it.addedAt * 1000))}</td>
                <td className="num tabular">{formatSize(it.size, i18n.language)}</td>
                <td>
                  <button className="btn btn-small" disabled={!it.online || !it.exists} onClick={() => void restore([it.id])}>
                    <RotateCcw size={14} aria-hidden /> {t("quarantine.restoreOne")}
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}

      <MissingSection onToast={onToast} />

      {confirm && (
        <Modal
          title={t("quarantine.confirmTitle")}
          onClose={() => setConfirm(null)}
          footer={
            <>
              <button className="btn" onClick={() => setConfirm(null)}>{t("common.cancel")}</button>
              <button className="btn btn-danger" disabled={busy || confirm.summary.count === 0} onClick={() => void empty()}>
                <Trash2 size={16} aria-hidden /> {t("quarantine.confirmButton", { count: confirm.summary.count })}
              </button>
            </>
          }
        >
          <p>
            {t("quarantine.confirmText", {
              count: confirm.summary.count,
              size: formatSize(confirm.summary.size, i18n.language),
            })}
          </p>
          <p className="hint small">{t("quarantine.confirmHint")}</p>
          {confirm.summary.offline > 0 && <p className="hint small">{t("quarantine.confirmOffline", { count: confirm.summary.offline })}</p>}
        </Modal>
      )}
    </div>
  );
}
