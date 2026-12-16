import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { setAskListener, type AskRequest } from "../core/dialogs";
import { Modal } from "./Modal";

/** Affiche les questions de `askConfirm` et `askText`, l'une après l'autre. */
export function DialogHost() {
  const { t } = useTranslation();
  const [queue, setQueue] = useState<AskRequest[]>([]);
  const [value, setValue] = useState("");
  useEffect(() => {
    setAskListener((r) => setQueue((q) => [...q, r]));
    return () => setAskListener(null);
  }, []);
  const ask = queue[0];
  useEffect(() => setValue(ask?.initial ?? ""), [ask]);
  if (!ask) return null;
  const answer = (v: string | null) => {
    ask.resolve(v);
    setQueue((q) => q.slice(1));
  };
  const ok = () => {
    if (ask.kind === "prompt" && !value.trim()) return;
    answer(ask.kind === "prompt" ? value : "");
  };
  return (
    <Modal
      key={queue.length}
      title={ask.title}
      onClose={() => answer(null)}
      footer={
        <>
          {/* Premier bouton : reçoit le focus, donc Entrée ne valide jamais une action risquée par réflexe. */}
          <button className="btn" onClick={() => answer(null)}>{ask.cancelLabel ?? t("common.cancel")}</button>
          <button className={`btn ${ask.danger ? "btn-danger" : "btn-primary"}`} disabled={ask.kind === "prompt" && !value.trim()} onClick={ok}>
            {ask.okLabel ?? t("common.ok")}
          </button>
        </>
      }
    >
      {ask.text && <p className="ask-text">{ask.text}</p>}
      {ask.kind === "prompt" && (
        <input
          className="text-input ask-input"
          value={value}
          aria-label={ask.title}
          onFocus={(e) => e.target.select()}
          onChange={(e) => setValue(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && ok()}
        />
      )}
    </Modal>
  );
}
