import { useTranslation } from "react-i18next";
import { RotateCcw, TriangleAlert } from "lucide-react";
import { ACCENTS, READABLE, TEXT_SCALES, contrast, contrastProblems, effective, parseColors, type Colors, type Surfaces } from "../core/appearance";
import type { ResolvedTheme } from "../core/theme";

/** Réglages › Apparence : taille du texte, couleur d'accent, couleurs du thème affiché. */
export function AppearanceSettings({ values, theme, onSettingChange }: { values: Record<string, string>; theme: ResolvedTheme; onSettingChange: (key: string, value: string) => void }) {
  const { t, i18n } = useTranslation();
  const colors = parseColors(values.colors);
  const shown = effective(colors, theme);
  const problems = contrastProblems(colors, theme);
  const save = (c: Colors) => onSettingChange("colors", JSON.stringify(c));
  const setSurface = (k: keyof Surfaces, v: string) => save({ ...colors, [theme]: { ...colors[theme], [k]: v } });
  const custom = !!(colors.accent || [colors.light, colors.dark].some((s) => s && (s.bg || s.surface || s.text)));
  const ratio = (a: string, b: string) => new Intl.NumberFormat(i18n.language, { maximumFractionDigits: 1 }).format(contrast(a, b));
  const preset = ACCENTS.some((a) => a.color === colors.accent);

  return (
    <>
      <h3 className="form-label">{t("settings.textSize")}</h3>
      <div className="segmented" role="group" aria-label={t("settings.textSize")}>
        {TEXT_SCALES.map((s) => (
          <button key={s} aria-pressed={(values.text_scale ?? "100") === s} onClick={() => onSettingChange("text_scale", s)}>{s} %</button>
        ))}
      </div>
      <p className="hint small">{t("settings.textSizeHint")}</p>

      <h3 className="form-label">{t("settings.accent")}</h3>
      <div className="swatches" role="group" aria-label={t("settings.accent")}>
        {ACCENTS.map((a) => {
          const on = colors.accent ? colors.accent === a.color : a.id === "indigo";
          return (
            <button
              key={a.id}
              className={`swatch ${on ? "on" : ""}`}
              style={{ background: a.color }}
              aria-pressed={on}
              aria-label={t(`settings.accents.${a.id}`)}
              title={t(`settings.accents.${a.id}`)}
              onClick={() => save({ ...colors, accent: a.id === "indigo" ? undefined : a.color })}
            />
          );
        })}
        <label className="color-field">
          <input type="color" value={colors.accent ?? shown.accent} onChange={(e) => save({ ...colors, accent: e.target.value })} />
          <span>{t("settings.accentFree")}{colors.accent && !preset ? ` (${colors.accent})` : ""}</span>
        </label>
      </div>

      <h3 className="form-label">{t(theme === "dark" ? "settings.colorsDark" : "settings.colorsLight")}</h3>
      <div className="swatches">
        {(["bg", "surface", "text"] as const).map((k) => (
          <label key={k} className="color-field">
            <input type="color" value={shown[k]} onChange={(e) => setSurface(k, e.target.value)} />
            <span>{t(`settings.color.${k}`)}</span>
          </label>
        ))}
      </div>
      <p className={problems.length ? "contrast-note bad" : "contrast-note"} role="status">
        {problems.length > 0 && <TriangleAlert size={16} aria-hidden />}
        {problems.length
          ? t("settings.contrastBad", { where: problems.map((k) => t(`settings.color.${k}`).toLowerCase()).join(", "), ratio: ratio(shown.text, shown[problems[0]]), min: READABLE.toLocaleString(i18n.language) })
          : t("settings.contrastOk", { ratio: ratio(shown.text, shown.surface) })}
      </p>
      <button className="btn btn-small" disabled={!custom} onClick={() => save({})}>
        <RotateCcw size={14} aria-hidden /> {t("settings.colorsReset")}
      </button>
    </>
  );
}
