import { useEffect, useId, useRef } from "react";
import { useTranslation } from "react-i18next";
import { isLanguage } from "../i18n/language";
import { formatLosRange, losRanges } from "../los";
import { LosLine } from "../LosLine";
import { useProfile } from "../profile";
import { closeGlossary, getTerm, openGlossary, useOpenGlossaryId } from ".";

/** Shows one glossary entry; opened by clicking a term or a LOS letter. */
export function GlossaryDialog() {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const id = useOpenGlossaryId();
  const profile = useProfile();
  const term = id ? getTerm(id) : undefined;
  const titleId = useId();
  const closeButton = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (!term) return;
    // Return keyboard focus to whatever opened the entry (a letter, a term) when it closes.
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    closeButton.current?.focus();
    // Capture phase + stopImmediatePropagation: Escape closes only this dialog, not Settings below it.
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopImmediatePropagation();
        closeGlossary();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      opener?.focus();
    };
  }, [term]);

  if (!term) return null;

  const abbr = term.abbr?.[lang];
  const range = term.losLevel && profile
    ? losRanges(profile.los.upperBounds).find((r) => r.level === term.losLevel)
    : undefined;

  return (
    <div className="glossary-backdrop" onClick={closeGlossary}>
      <article
        className="glossary-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        onClick={(e) => e.stopPropagation()}
      >
        <header className="glossary-header">
          <div>
            <p className="glossary-kicker">{t("glossary.title")}</p>
            <h1 id={titleId}>
              {term.term[lang]}
              {abbr && <span className="glossary-abbr">{abbr}</span>}
            </h1>
          </div>
          <button ref={closeButton} type="button" className="settings-close" onClick={closeGlossary}>
            {t("glossary.close")}
          </button>
        </header>

        <p className="glossary-level">
          {t("glossary.levelLabel", { level: term.level, name: t(`glossary.levels.${term.level}`) })}
        </p>
        <p className="glossary-short">{term.short[lang]}</p>

        {term.losLevel && range && profile && (
          <div className="glossary-model">
            <LosLine level={term.losLevel} />
            <span>
              {t("glossary.inThisModel", {
                range: formatLosRange(range, lang),
                profile: profile.name[lang],
              })}
            </span>
          </div>
        )}

        <p className="glossary-long">{term.long[lang]}</p>
        {term.formula && <code className="glossary-formula">{term.formula[lang]}</code>}

        {term.related.length > 0 && (
          <>
            <h2>{t("glossary.related")}</h2>
            <ul className="glossary-related">
              {term.related.map((rid) => {
                const r = getTerm(rid);
                if (!r) return null;
                return (
                  <li key={rid}>
                    <button type="button" onClick={() => openGlossary(rid)}>
                      {r.abbr?.[lang] ?? r.term[lang]}
                    </button>
                  </li>
                );
              })}
            </ul>
          </>
        )}
      </article>
    </div>
  );
}
