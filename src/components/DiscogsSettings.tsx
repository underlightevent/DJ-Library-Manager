import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { ExternalLink } from "lucide-react";
import { invoke } from "../core/invoke";
import { inTauri } from "../core/api";
import { watchOpenUrl } from "../core/watch";

type Toast = (msg: string, action?: { label: string; run: () => void }, kind?: "error") => void;

/**
 * Jeton personnel Discogs (0.9.40) : complète les nouveautés par label. Le jeton est rangé
 * dans le trousseau du système ; il n'est jamais réaffiché.
 */
export function DiscogsSettings({ onToast }: { onToast: Toast }) {
  const { t } = useTranslation();
  const [saved, setSaved] = useState(false);
  const [value, setValue] = useState("");
  useEffect(() => {
    if (inTauri) void invoke<boolean>("discogs_key_status").then(setSaved).catch(() => {});
  }, []);
  const save = async (v: string) => {
    if (!inTauri) return;
    try {
      await invoke("discogs_key_set", { value: v });
      setSaved(!!v.trim());
      setValue("");
      onToast(v.trim() ? t("watch.discogs.saved") : t("watch.discogs.removed"));
    } catch {
      onToast(t("watch.discogs.error"), undefined, "error");
    }
  };
  return (
    <div className="discogs-settings">
      <h3 className="form-label">Discogs</h3>
      <p className="hint small">
        {t("watch.discogs.hint")}{" "}
        <button className="link-btn" onClick={() => void watchOpenUrl("https://www.discogs.com/settings/developers")}>
          {t("watch.discogs.getToken")} <ExternalLink size={12} aria-hidden />
        </button>
      </p>
      <div className="folder-actions">
        <input
          className="text-input"
          type="password"
          autoComplete="off"
          value={value}
          placeholder={saved ? t("watch.discogs.placeholderSaved") : t("watch.discogs.placeholder")}
          aria-label={t("watch.discogs.label")}
          onChange={(e) => setValue(e.target.value)}
        />
        <button className="btn btn-small" disabled={!value.trim()} onClick={() => void save(value)}>{t("watch.discogs.save")}</button>
        {saved && <button className="btn btn-small" onClick={() => void save("")}>{t("watch.discogs.remove")}</button>}
      </div>
    </div>
  );
}
