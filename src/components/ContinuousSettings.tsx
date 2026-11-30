import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { audioOutputs, audioSetHeadphone, continuousOptions } from "../core/continuous";
import { HelpTip } from "./HelpUi";

/** Réglages › Lecture continue (lot C2) : fondu, protections, sorties audio. */
export function ContinuousSettings({ values, onSettingChange }: { values: Record<string, string>; onSettingChange: (k: string, v: string) => void }) {
  const { t } = useTranslation();
  const [outs, setOuts] = useState<string[]>([]);
  useEffect(() => {
    void audioOutputs().then(setOuts).catch(() => {});
  }, []);
  const v = (k: string, d: string) => values[k] ?? d;
  const check = (k: string, d: string) => (
    <label className="check-row">
      <input type="checkbox" checked={v(k, d) === "true"} onChange={(e) => onSettingChange(k, e.target.checked ? "true" : "false")} /> {t(`continuous.settings.${k}`)}
    </label>
  );
  return (
    <section>
      <h2>{t("continuous.title")}</h2>
      <p className="hint">{t("continuous.settings.hint")}</p>
      <label className="field-row">
        {t("continuous.fade")}
        <select className="text-input" value={v("continuous_fade", "6")} onChange={(e) => onSettingChange("continuous_fade", e.target.value)}>
          {Array.from({ length: 13 }, (_, i) => (
            <option key={i} value={String(i)}>{i} s</option>
          ))}
        </select>
      </label>
      <label className="field-row">
        {t("continuous.settings.target")}
        <select className="text-input" value={v("continuous_target", "-9")} onChange={(e) => onSettingChange("continuous_target", e.target.value)}>
          {["-6", "-7", "-8", "-9", "-10", "-11", "-12", "-14"].map((x) => (
            <option key={x} value={x}>{x} LUFS</option>
          ))}
        </select>
      </label>
      <label className="field-row">
        {t("continuous.transition")}
        <select
          className="text-input"
          value={v("continuous_transition", "fade")}
          onChange={(e) => {
            onSettingChange("continuous_transition", e.target.value);
            void continuousOptions(e.target.value, v("continuous_match_bpm", "true") === "true").catch(() => {});
          }}
        >
          {["fade", "filter", "echo", "cut"].map((k) => (
            <option key={k} value={k}>{t(`continuous.kinds.${k}`)}</option>
          ))}
        </select>
      </label>
      <p className="hint">{t(`continuous.kindsHint.${v("continuous_transition", "fade")}`)}</p>
      <label className="check-row">
        <input
          type="checkbox"
          checked={v("continuous_match_bpm", "true") === "true"}
          onChange={(e) => {
            onSettingChange("continuous_match_bpm", e.target.checked ? "true" : "false");
            void continuousOptions(v("continuous_transition", "fade"), e.target.checked).catch(() => {});
          }}
        />{" "}
        {t("continuous.matchBpmHint")}
      </label>
      {check("continuous_locked", "true")}
      {check("continuous_space_lock", "true")}
      {check("continuous_fallback", "true")}
      <label className="field-row">
        {t("continuous.settings.main")}
        <select className="text-input" value={v("audio_main_output", "")} onChange={(e) => onSettingChange("audio_main_output", e.target.value)}>
          <option value="">{t("continuous.settings.default")}</option>
          {outs.map((o) => (
            <option key={o} value={o}>{o}</option>
          ))}
        </select>
      </label>
      <label className="field-row">
        {t("continuous.settings.phones")}
        <select
          className="text-input"
          value={v("audio_headphone_output", "")}
          onChange={(e) => {
            onSettingChange("audio_headphone_output", e.target.value);
            void audioSetHeadphone(e.target.value || null);
          }}
        >
          <option value="">{t("continuous.settings.none")}</option>
          {outs.map((o) => (
            <option key={o} value={o}>{o}</option>
          ))}
        </select>
      </label>
      <p className="hint small">{t("continuous.settings.phonesHint")} <HelpTip id="phones" /></p>
    </section>
  );
}
