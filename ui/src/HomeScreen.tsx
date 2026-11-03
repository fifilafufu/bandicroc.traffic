import { useTranslation } from "react-i18next";

interface HomeScreenProps {
  onOpen: (mode: "city" | "sandbox") => void;
}

/** The main screen: the first thing the app shows, a choice of City, Sandbox or Glossary. */
export function HomeScreen({ onOpen }: HomeScreenProps) {
  const { t } = useTranslation();
  return (
    // Covers the whole map area: the main screen is static, the map underneath takes no clicks.
    <div className="home-screen">
      <section className="card home-card">
        <h1>{t("welcome.title")}</h1>
        <p>{t("home.body")}</p>
        <div className="home-modes">
          <button type="button" className="home-mode" onClick={() => onOpen("city")}>
            <span className="home-mode-title">{t("mode.city")}</span>
            <span className="home-mode-text">{t("home.cityText")}</span>
          </button>
          <button type="button" className="home-mode" onClick={() => onOpen("sandbox")}>
            <span className="home-mode-title">{t("mode.sandbox")}</span>
            <span className="home-mode-text">{t("home.sandboxText")}</span>
          </button>
          <button type="button" className="home-mode" disabled title={t("home.soonTitle")}>
            <span className="home-mode-title">
              {t("glossary.title")} <span className="home-soon">{t("home.soon")}</span>
            </span>
            <span className="home-mode-text">{t("home.glossaryText")}</span>
          </button>
        </div>
      </section>
    </div>
  );
}
