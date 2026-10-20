import { useEffect, useId, useRef } from "react";
import { useTranslation } from "react-i18next";
import { Term } from "../glossary/Term";
import { LosLine } from "../LosLine";
import { useResolvedTheme } from "../theme";
import { resolveColors } from "../theme/colorSettings";
import {
  resetAllColors,
  resetColor,
  setColorOverride,
  setColorPreset,
  useColorSettings,
} from "../theme/colorStore";
import { LANDSCAPE_KEYS, LOS_LEVELS, PRESET_IDS, ROAD_SURFACE_KEYS } from "../theme/presets";
import { ColorRow } from "./ColorRow";
import { useProfile } from "../profile";
import { isLanguage } from "../i18n/language";
import { roadClassColor } from "../theme/roadColors";

export function SettingsPanel({ onClose }: { onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const profile = useProfile();
  const theme = useResolvedTheme();
  const settings = useColorSettings();
  const colors = resolveColors(settings, theme);
  const custom = settings.overrides[theme];
  const hasCustom = Object.keys(custom).length > 0;
  const titleId = useId();
  const closeButton = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    closeButton.current?.focus();
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="settings-backdrop" onClick={onClose}>
      <aside
        className="settings-panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        onClick={(e) => e.stopPropagation()}
      >
        <header className="settings-header">
          <h1 id={titleId}>{t("settings.title")}</h1>
          <button ref={closeButton} type="button" className="settings-close" onClick={onClose}>
            {t("settings.close")}
          </button>
        </header>

        <section className="settings-section">
          <h2>{t("settings.colors.heading")}</h2>
          <p className="settings-hint">{t("settings.colors.themeHint", { theme: t(`theme.${theme}`) })}</p>

          <fieldset className="preset-list">
            <legend>{t("settings.colors.preset")}</legend>
            {PRESET_IDS.map((id) => (
              <label key={id} className={settings.preset === id ? "preset active" : "preset"}>
                <input
                  type="radio"
                  name="color-preset"
                  value={id}
                  checked={settings.preset === id}
                  onChange={() => setColorPreset(id)}
                />
                <span className="preset-name">{t(`settings.colors.presets.${id}.name`)}</span>
                <span className="preset-description">{t(`settings.colors.presets.${id}.description`)}</span>
              </label>
            ))}
          </fieldset>
          {hasCustom && <p className="settings-hint">{t("settings.colors.customHint")}</p>}

          <h3>
            <Term id="los">{t("settings.colors.categories.los")}</Term>
          </h3>
          <p className="settings-hint">{t("settings.colors.encodingNote")}</p>
          <div className="color-list">
            {LOS_LEVELS.map((level) => {
              const name = t("los.level", { level });
              return (
                <ColorRow
                  key={level}
                  name={name}
                  preview={<LosLine level={level} color={colors.los[level]} />}
                  value={colors.los[level]}
                  isCustom={custom.los?.[level] !== undefined}
                  onChange={(hex) => setColorOverride(theme, "los", level, hex)}
                  onReset={() => resetColor(theme, "los", level)}
                />
              );
            })}
          </div>

          {profile && (
            <>
              <h3>
                <Term id="road-class">{t("settings.colors.categories.roadClass")}</Term>
              </h3>
              <p className="settings-hint">{t("settings.colors.roadClassHint")}</p>
              <div className="color-list">
                {profile.roadClasses.map((c) => {
                  const color = roadClassColor(profile, settings, theme, c.key);
                  return (
                    <ColorRow
                      key={c.key}
                      name={`${c.key} · ${c.name[lang]}`}
                      preview={
                        <svg className="los-line" width={64} height={14} aria-hidden="true">
                          <line x1={4} x2={60} y1={7} y2={7} stroke={color} strokeWidth={c.display.widthPx * 1.4} strokeLinecap="round" />
                        </svg>
                      }
                      value={color}
                      isCustom={custom.roadClass?.[c.key] !== undefined}
                      onChange={(hex) => setColorOverride(theme, "roadClass", c.key, hex)}
                      onReset={() => resetColor(theme, "roadClass", c.key)}
                    />
                  );
                })}
              </div>
            </>
          )}

          <h3>{t("settings.colors.categories.landscape")}</h3>
          <p className="settings-hint">{t("settings.colors.landscapeHint")}</p>
          <div className="color-list">
            {LANDSCAPE_KEYS.map((key) => {
              const color = colors.landscape[key];
              return (
                <ColorRow
                  key={key}
                  name={t(`landscape.${key}`)}
                  preview={<span className="land-swatch" style={{ background: color }} aria-hidden="true" />}
                  value={color}
                  isCustom={custom.landscape?.[key] !== undefined}
                  onChange={(hex) => setColorOverride(theme, "landscape", key, hex)}
                  onReset={() => resetColor(theme, "landscape", key)}
                />
              );
            })}
          </div>

          <h3>{t("settings.colors.categories.roadSurface")}</h3>
          <p className="settings-hint">{t("settings.colors.roadSurfaceHint")}</p>
          <div className="color-list">
            {ROAD_SURFACE_KEYS.map((key) => {
              const color = colors.roadSurface[key];
              return (
                <ColorRow
                  key={key}
                  name={t(`roadSurface.${key}`)}
                  preview={<span className="land-swatch" style={{ background: color }} aria-hidden="true" />}
                  value={color}
                  isCustom={custom.roadSurface?.[key] !== undefined}
                  onChange={(hex) => setColorOverride(theme, "roadSurface", key, hex)}
                  onReset={() => resetColor(theme, "roadSurface", key)}
                />
              );
            })}
          </div>

          <button type="button" className="settings-reset-all" disabled={!hasCustom} onClick={() => resetAllColors(theme)}>
            {t("settings.colors.resetAll")}
          </button>
        </section>
      </aside>
    </div>
  );
}
