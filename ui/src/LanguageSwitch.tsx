import { useTranslation } from "react-i18next";
import { SegmentedControl } from "./SegmentedControl";
import { setLanguage } from "./i18n";
import { SUPPORTED_LANGUAGES, isLanguage } from "./i18n/language";

export function LanguageSwitch() {
  const { t, i18n } = useTranslation();
  return (
    <SegmentedControl
      label={t("language.switchLabel")}
      value={isLanguage(i18n.language) ? i18n.language : "en"}
      onChange={setLanguage}
      options={SUPPORTED_LANGUAGES.map((lang) => ({
        value: lang,
        label: lang.toUpperCase(),
        title: t(`languageNames.${lang}`),
      }))}
    />
  );
}
