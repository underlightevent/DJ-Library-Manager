import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

/** Table par défaut (identique à celle du moteur de renommage). */
export const DEFAULT_CHARS: [string, string][] = [
  [":", " - "],
  ["/", "-"],
  ["\\", "-"],
  ['"', "'"],
  ["?", ""],
  ["*", ""],
  ["<", ""],
  [">", ""],
  ["|", "-"],
];
const FORBIDDEN = DEFAULT_CHARS.map(([c]) => c);

/** Un remplacement est permis s'il ne contient ni caractère interdit ni caractère de contrôle. */
// eslint-disable-next-line no-control-regex
export const validReplacement = (v: string) => v.length <= 10 && ![...v].some((c) => FORBIDDEN.includes(c) || /[\u0000-\u001f]/.test(c));

const show = (v: string) => (v === "" ? "∅" : `« ${v} »`);

/**
 * Table de remplacement des caractères interdits dans les noms de fichiers (0.9.40) :
 * chaque caractère interdit sous Windows peut être remplacé par le texte choisi.
 */
export function CharTableSettings({ value, onChange }: { value: string | undefined; onChange: (json: string) => void }) {
  const { t } = useTranslation();
  const parsed = (() => {
    try {
      return JSON.parse(value || "{}") as Record<string, string>;
    } catch {
      return {};
    }
  })();
  const [draft, setDraft] = useState<Record<string, string>>(parsed);
  useEffect(() => setDraft(parsed), [value]); // eslint-disable-line react-hooks/exhaustive-deps

  const commit = (next: Record<string, string>) => {
    const clean = Object.fromEntries(Object.entries(next).filter(([c, v]) => validReplacement(v) && v !== DEFAULT_CHARS.find(([d]) => d === c)?.[1]));
    onChange(JSON.stringify(clean));
  };

  return (
    <div className="char-table">
      <h3 className="form-label">{t("settings.chars.title")}</h3>
      <p className="hint small">{t("settings.chars.hint")}</p>
      <table>
        <thead>
          <tr>
            <th>{t("settings.chars.char")}</th>
            <th>{t("settings.chars.default")}</th>
            <th>{t("settings.chars.replacement")}</th>
          </tr>
        </thead>
        <tbody>
          {DEFAULT_CHARS.map(([c, def]) => {
            const v = draft[c] ?? def;
            const bad = !validReplacement(v);
            return (
              <tr key={c}>
                <td className="mono">{c}</td>
                <td className="muted">{show(def)}</td>
                <td>
                  <input
                    className={`text-input mono${bad ? " invalid" : ""}`}
                    value={v}
                    maxLength={10}
                    aria-label={t("settings.chars.replacementFor", { char: c })}
                    aria-invalid={bad}
                    title={bad ? t("settings.chars.invalid") : undefined}
                    onChange={(e) => setDraft({ ...draft, [c]: e.target.value })}
                    onBlur={() => commit(draft)}
                  />
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <button
        className="btn btn-small"
        onClick={() => {
          setDraft({});
          onChange("{}");
        }}
      >
        {t("settings.chars.reset")}
      </button>
    </div>
  );
}
