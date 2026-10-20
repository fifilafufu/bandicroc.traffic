import { useTranslation } from "react-i18next";
import { setLanguage } from "./i18n";
import { SUPPORTED_LANGUAGES } from "./i18n/language";

export function LanguageSwitch() {
  const { t, i18n } = useTranslation();
  return (
    <div className="lang-switch" role="group" aria-label={t("language.switchLabel")}>
      {SUPPORTED_LANGUAGES.map((lang) => (
        <button
          key={lang}
          type="button"
          className={lang === i18n.language ? "active" : undefined}
          aria-pressed={lang === i18n.language}
          title={t(`languageNames.${lang}`)}
          onClick={() => setLanguage(lang)}
        >
          {lang.toUpperCase()}
        </button>
      ))}
    </div>
  );
}
