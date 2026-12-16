import i18n from "i18next";
import { initReactI18next } from "react-i18next";
import fr from "./locales/fr.json";
import en from "./locales/en.json";
import { IS_MAC } from "./core/keys";
import { macDict } from "./core/platformText";
import { installPlurals, pluralDict } from "./core/plurals";

export const LANGUAGES = ["fr", "en"] as const;
export type Language = (typeof LANGUAGES)[number];

void i18n.use(initReactI18next).init({
  // Sur Mac, « Ctrl+… » s'affiche « ⌘… » dans tous les textes.
  resources: { fr: { translation: pluralDict(IS_MAC ? macDict(fr) : fr) }, en: { translation: pluralDict(IS_MAC ? macDict(en) : en) } },
  lng: "fr",
  fallbackLng: "fr",
  interpolation: { escapeValue: false },
  returnNull: false,
});
installPlurals(i18n);

export function setLanguage(lang: Language) {
  void i18n.changeLanguage(lang);
  document.documentElement.lang = lang;
}

export default i18n;
