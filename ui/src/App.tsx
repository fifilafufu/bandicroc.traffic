import { useCallback, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke } from "@tauri-apps/api/core";
import { LanguageSwitch } from "./LanguageSwitch";
import { ThemeSwitch } from "./ThemeSwitch";
import { PRODUCT_NAME } from "./product";
import { isLanguage } from "./i18n/language";
import { msg, translateMessage, type Message } from "./i18n/message";
import { LosLegend } from "./LosLegend";
import { GlossaryDialog } from "./glossary/GlossaryDialog";
import { SettingsPanel } from "./settings/SettingsPanel";
import { useProfileState } from "./profile";
import { ProfilePanel } from "./profile/ProfilePanel";
import { ErrorDialog } from "./errors/ErrorDialog";
import { JobDemo } from "./jobs/JobDemo";
import { JobStatus } from "./jobs/JobStatus";
import { MapView } from "./map/MapView";
import { RoadInfo } from "./map/RoadInfo";
import { chooseAndImport, useNetwork } from "./network/store";
import { SandboxPanel } from "./sandbox/SandboxPanel";
import { setSandboxActive, useSandbox } from "./sandbox/store";
import { SegmentedControl } from "./SegmentedControl";

export function App() {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const [coreInfo, setCoreInfo] = useState<Message | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const closeSettings = useCallback(() => setSettingsOpen(false), []);
  const [profileOpen, setProfileOpen] = useState(false);
  const closeProfile = useCallback(() => setProfileOpen(false), []);
  const profileState = useProfileState();
  const network = useNetwork();
  const sandbox = useSandbox();

  useEffect(() => {
    invoke<Message>("core_info")
      .then(setCoreInfo)
      .catch(() => setCoreInfo(msg("core.unavailable")));
  }, []);

  return (
    <div className="app">
      <header className="topbar">
        <div className="topbar-left">
          <span className="wordmark">{PRODUCT_NAME}</span>
          <SegmentedControl
            label={t("mode.label")}
            options={[
              { value: "city", label: t("mode.city"), title: t("mode.cityTitle") },
              { value: "sandbox", label: t("mode.sandbox"), title: t("mode.sandboxTitle") },
            ]}
            value={sandbox.active ? "sandbox" : "city"}
            onChange={(v) => setSandboxActive(v === "sandbox")}
          />
        </div>
        <div className="topbar-controls">
          {!sandbox.active && network.info && (
            <button type="button" className="text-button" title={t("import.openTitle")} onClick={() => void chooseAndImport()}>
              {t("import.openShort", { file: network.info.fileName })}
            </button>
          )}
          <button
            type="button"
            className={profileState.error ? "text-button warning" : "text-button"}
            title={t("profile.open")}
            aria-expanded={profileOpen}
            onClick={() => setProfileOpen(true)}
          >
            {profileState.error && <span aria-hidden="true">⚠ </span>}
            {t("profile.button", { name: profileState.profile ? profileState.profile.name[lang] : "—" })}
          </button>
          <ThemeSwitch />
          <LanguageSwitch />
          <button
            type="button"
            className="icon-button"
            aria-label={t("settings.open")}
            title={t("settings.open")}
            aria-expanded={settingsOpen}
            onClick={() => setSettingsOpen(true)}
          >
            <GearIcon />
          </button>
        </div>
      </header>

      <main className="content">
        <MapView />
        {sandbox.active && <SandboxPanel />}
        {!sandbox.active && !network.info && (
          <section className="card welcome-card">
            <h1>{t("welcome.title")}</h1>
            <p>{t("welcome.body")}</p>
            <div className="welcome-actions">
              <button type="button" className="primary-button" onClick={() => void chooseAndImport()}>
                {t("import.open")}
              </button>
            </div>
            <p className="caption">{t("import.hint")}</p>

            <h2>{t("legend.title")}</h2>
            <LosLegend />

            {import.meta.env.DEV && <JobDemo />}
          </section>
        )}
        {!sandbox.active && <RoadInfo />}
      </main>

      <footer className="statusbar">
        <span className="statusbar-core">{coreInfo && translateMessage(t, lang, coreInfo)}</span>
        <JobStatus />
      </footer>

      {settingsOpen && <SettingsPanel onClose={closeSettings} />}
      {profileOpen && <ProfilePanel onClose={closeProfile} />}
      <GlossaryDialog />
      <ErrorDialog />
    </div>
  );
}

function GearIcon() {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" aria-hidden="true">
      <circle cx="12" cy="12" r="3.2" />
      <path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" />
    </svg>
  );
}
