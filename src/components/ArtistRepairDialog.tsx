import { useState } from "react";
import { useTranslation } from "react-i18next";
import { tracksEditEach, type ArtistFix, type EditReport } from "../core/edit";
import { Modal } from "./Modal";

/** Artistes ayant perdu un « s » : aperçu avant / après, l'utilisateur choisit et confirme. */
export function ArtistRepairDialog({ items, onClose, onDone }: { items: ArtistFix[]; onClose: () => void; onDone: (r: EditReport) => void }) {
  const { t } = useTranslation();
  const [off, setOff] = useState<Set<number>>(new Set());
  const [busy, setBusy] = useState(false);
  const chosen = items.filter((i) => !off.has(i.id));
  const apply = async () => {
    setBusy(true);
    try {
      onDone(await tracksEditEach(chosen.map((i) => [i.id, { artists: i.proposed }]), "history.editTags"));
      onClose();
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal
      wide
      title={t("artistRepair.title")}
      onClose={onClose}
      footer={
        <>
          <button className="btn" onClick={onClose}>{t("common.cancel")}</button>
          <button className="btn btn-primary" disabled={busy || chosen.length === 0} onClick={() => void apply()}>{t("artistRepair.apply", { count: chosen.length })}</button>
        </>
      }
    >
      <p className="hint">{t("artistRepair.hint")}</p>
      <table className="plain-table">
        <thead>
          <tr>
            <th />
            <th>{t("columns.fileName")}</th>
            <th>{t("artistRepair.now")}</th>
            <th>{t("artistRepair.fixed")}</th>
          </tr>
        </thead>
        <tbody>
          {items.map((i) => (
            <tr key={i.id}>
              <td>
                <input
                  type="checkbox"
                  checked={!off.has(i.id)}
                  aria-label={i.fileName}
                  onChange={() => setOff((s) => { const n = new Set(s); if (!n.delete(i.id)) n.add(i.id); return n; })}
                />
              </td>
              <td className="dup-path">{i.fileName}</td>
              <td>{i.current.join(", ")}</td>
              <td><strong>{i.proposed.join(", ")}</strong></td>
            </tr>
          ))}
        </tbody>
      </table>
    </Modal>
  );
}
