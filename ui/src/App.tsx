import { useEffect, useState } from "react";
import { Trans, useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { LanguageSwitch } from "./LanguageSwitch";
import { ThemeSwitch } from "./ThemeSwitch";
import { PRODUCT_NAME } from "./product";
import { Term } from "./glossary/Term";
import { formatDate, formatNumber } from "./i18n/format";
import { isLanguage } from "./i18n/language";
import { msg, translateMessage, type Message } from "./i18n/message";
import { LOS_LEVELS } from "./theme/palette";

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
        <div className="topbar-controls">
          <ThemeSwitch />
          <LanguageSwitch />
        </div>
      </header>

      <main className="content">
        <section className="card">
          <h1>{t("welcome.title")}</h1>
          <p>{t("welcome.body")}</p>

          <h2>{t("formatDemo.heading")}</h2>
          <dl className="demo">
            <dt>
              <Term id="traffic-volume">{t("formatDemo.flow")}</Term>
            </dt>
            <dd>
              {formatNumber(12345.6, lang, 1)} <Term id="pcu">{t("units.pcuPerHour")}</Term>
            </dd>
            <dt>{t("formatDemo.length")}</dt>
            <dd>
              {formatNumber(1234.56, lang, 2)} {t("units.kilometres")}
            </dd>
            <dt>{t("formatDemo.date")}</dt>
            <dd>{formatDate(new Date(), lang)}</dd>
          </dl>

          <h2>{t("palette.heading")}</h2>
          <div className="los-scale">
            {LOS_LEVELS.map((level) => (
              <div key={level} className="los-step">
                <span className="los-swatch" style={{ background: `var(--los-${level.toLowerCase()})` }} />
                <span className="los-letter">{level}</span>
              </div>
            ))}
          </div>
          <p className="caption">
            <Trans i18nKey="palette.caption" components={{ los: <Term id="los" />, vc: <Term id="vc-ratio" /> }} />
          </p>
        </section>
      </main>

      <footer className="statusbar">{coreInfo && translateMessage(t, lang, coreInfo)}</footer>
    </div>
  );
}
