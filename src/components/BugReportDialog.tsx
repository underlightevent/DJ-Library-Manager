import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { Bug, Copy, Mail } from "lucide-react";
import { Modal } from "./Modal";
import { diagnosticReport, inTauri, logMessage } from "../core/api";
import { invoke } from "../core/invoke";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

const FALLBACK_EMAIL = "contact@underlightevent.com";

/** Ouvre la fenêtre « Signaler un bug » (depuis la Notice, le menu ou ailleurs). */
export function openBugReport() {
  window.dispatchEvent(new CustomEvent("noise:bug-report"));
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const area = document.createElement("textarea");
    area.value = text;
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand("copy");
    area.remove();
    if (!ok) throw new Error("copie refusée");
  }
}

/** Dernières lignes du rapport (assez court pour tenir dans un lien « mailto: »). */
function shortDiagnostic(full: string): string {
  const lines = full.split("\n");
  const head = lines.filter((l) => /^(Version|Système|Version de la base|Erreur de base)/.test(l));
  const log = lines.filter((l) => l.trim() && !l.startsWith("===") && !l.startsWith("---") && !head.includes(l) && !/^(Base|Journal) :/.test(l));
  return [...head, ...log.slice(-12)].join("\n");
}

/**
 * Signaler un bug (0.9.39, D-925) : l'utilisateur décrit le problème, puis sa messagerie
 * s'ouvre avec un message prérempli vers l'adresse du créateur. Rien n'est envoyé par
 * l'application elle-même : c'est l'utilisateur qui relit et clique sur « Envoyer ».
 */
export function BugReportDialog({ onClose, onToast }: { onClose: () => void; onToast: Toast }) {
  const { t } = useTranslation();
  const [what, setWhat] = useState("");
  const [steps, setSteps] = useState("");
  const [withDiag, setWithDiag] = useState(true);
  const [diag, setDiag] = useState("");
  const [email, setEmail] = useState(FALLBACK_EMAIL);

  useEffect(() => {
    void diagnosticReport().then(setDiag).catch(() => setDiag(""));
    if (inTauri) void invoke<string>("bug_report_email").then(setEmail).catch(() => undefined);
  }, []);

  const subject = `[Noise] ${what.trim().split("\n")[0].slice(0, 80) || t("bug.defaultSubject")}`;
  const message = (diagText: string) =>
    [
      `${t("bug.whatLabel")}\n${what.trim() || "—"}`,
      `${t("bug.stepsLabel")}\n${steps.trim() || "—"}`,
      withDiag && diagText ? `${t("bug.diagLabel")}\n${diagText}` : "",
    ]
      .filter(Boolean)
      .join("\n\n");

  const copyAll = async () => {
    try {
      await copyText(`${t("bug.to", { email })}\n${t("bug.subject")} ${subject}\n\n${message(diag)}`);
      onToast(t("bug.copied"));
    } catch {
      onToast(t("settings.diagnosticFailed"), undefined, "error");
    }
  };
  const openMail = async () => {
    try {
      if (inTauri) await invoke<string>("bug_report_open", { subject, body: message(shortDiagnostic(diag)) });
      else window.location.href = `mailto:${email}?subject=${encodeURIComponent(subject)}`;
      onToast(t("bug.opened"));
    } catch (e) {
      logMessage("warn", `Signalement de bug : ${String(e)}`);
      onToast(t("bug.noMailApp"), undefined, "error");
    }
  };

  return (
    <Modal title={t("bug.title")} onClose={onClose}>
      <div className="bug-report">
        <p className="hint">{t("bug.intro", { email })}</p>
        <label className="form-label" htmlFor="bug-what">{t("bug.whatLabel")}</label>
        <textarea id="bug-what" className="text-input" rows={4} autoFocus value={what} placeholder={t("bug.whatPlaceholder")} onChange={(e) => setWhat(e.target.value)} />
        <label className="form-label" htmlFor="bug-steps">{t("bug.stepsLabel")}</label>
        <textarea id="bug-steps" className="text-input" rows={3} value={steps} placeholder={t("bug.stepsPlaceholder")} onChange={(e) => setSteps(e.target.value)} />
        <label className="check-row">
          <input type="checkbox" checked={withDiag} onChange={(e) => setWithDiag(e.target.checked)} /> {t("bug.withDiag")}
        </label>
        <p className="hint small">{t("bug.privacy")}</p>
        <div className="dialog-actions">
          <button className="btn" onClick={() => void copyAll()}>
            <Copy size={14} aria-hidden /> {t("bug.copy")}
          </button>
          <button className="btn btn-primary" disabled={!what.trim()} onClick={() => void openMail()}>
            <Mail size={14} aria-hidden /> {t("bug.send")}
          </button>
        </div>
        <p className="hint small">
          <Bug size={12} aria-hidden /> {t("bug.webmail", { email })}
        </p>
      </div>
    </Modal>
  );
}
