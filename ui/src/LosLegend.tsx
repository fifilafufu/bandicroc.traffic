import { useTranslation } from "react-i18next";
import { Term } from "./glossary/Term";
import { getTerm, losTermId, openGlossary } from "./glossary";
import { isLanguage } from "./i18n/language";
import { formatLosRange, losRanges } from "./los";
import { LosLine } from "./LosLine";
import { ACTIVE_PROFILE } from "./profile";

/** Congestion legend: each LOS level with its line style, a one-line description and V/C range. */
export function LosLegend() {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const ranges = losRanges(ACTIVE_PROFILE.los.upperBounds);

  return (
    <div className="los-legend">
      <table>
        <thead>
          <tr>
            <th scope="col">
              <span className="visually-hidden">{t("legend.columns.line")}</span>
            </th>
            <th scope="col">
              <Term id="los" />
            </th>
            <th scope="col">{t("legend.columns.description")}</th>
            <th scope="col" className="numeric">
              <Term id="vc-ratio" />
            </th>
          </tr>
        </thead>
        <tbody>
          {ranges.map((range) => {
            const entry = getTerm(losTermId(range.level));
            return (
              <tr key={range.level}>
                <td>
                  <LosLine level={range.level} />
                </td>
                <th scope="row">
                  <button
                    type="button"
                    className="los-letter-button"
                    aria-label={t("legend.openEntry", { name: t("los.level", { level: range.level }) })}
                    title={t("legend.openEntry", { name: t("los.level", { level: range.level }) })}
                    onClick={() => openGlossary(losTermId(range.level))}
                  >
                    {range.level}
                  </button>
                </th>
                <td>{entry?.short[lang]}</td>
                <td className="numeric">{formatLosRange(range, lang)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
      <p className="caption">
        {t("legend.hint")}{" "}
        {ACTIVE_PROFILE.los.status === "draft"
          ? t("legend.sourceDraft", { profile: ACTIVE_PROFILE.name[lang] })
          : t("legend.source", { profile: ACTIVE_PROFILE.name[lang] })}
      </p>
    </div>
  );
}
