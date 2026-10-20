import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { LanguageSwitch } from "./LanguageSwitch";
import { PRODUCT_NAME } from "./product";
import { formatDate, formatNumber } from "./i18n/format";
import { isLanguage } from "./i18n/language";
import { msg, translateMessage, type Message } from "./i18n/message";

export function App() {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const [coreInfo, setCoreInfo] = useState<Message | null>(null);

  useEffect(() => {
    invoke<Message>("core_info")
      .then(setCoreInfo)
      .catch(() => setCoreInfo(msg("core.unavailable")));
  }, []);

  return (
    <div className="app">
      <header className="topbar">
        <span className="wordmark">{PRODUCT_NAME}</span>
        <LanguageSwitch />
      </header>

      <main className="content">
        <section className="card">
          <h1>{t("welcome.title")}</h1>
          <p>{t("welcome.body")}</p>

          <h2>{t("formatDemo.heading")}</h2>
          <dl className="demo">
            <dt>{t("formatDemo.flow")}</dt>
            <dd>
              {formatNumber(12345.6, lang, 1)} {t("units.pcuPerHour")}
            </dd>
            <dt>{t("formatDemo.length")}</dt>
            <dd>
              {formatNumber(1234.56, lang, 2)} {t("units.kilometres")}
            </dd>
            <dt>{t("formatDemo.date")}</dt>
            <dd>{formatDate(new Date(), lang)}</dd>
          </dl>
        </section>
      </main>

      <footer className="statusbar">{coreInfo && translateMessage(t, lang, coreInfo)}</footer>
    </div>
  );
}
