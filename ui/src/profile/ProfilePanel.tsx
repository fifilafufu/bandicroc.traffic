import { useEffect, useId, useRef } from "react";
import type { TFunction } from "i18next";
import { useTranslation } from "react-i18next";
import { Term } from "../glossary/Term";
import { getTerm } from "../glossary";
import { formatNumber } from "../i18n/format";
import { isLanguage, type Language } from "../i18n/language";
import { translateMessage } from "../i18n/message";
import { reloadProfile, useProfileState, type OsmRule, type Profile, type SpeedRule } from ".";

/** Glossary entry of a road class in a profile, e.g. "class-pl-gp". */
export function classTermId(profileId: string, classKey: string): string {
  return `class-${profileId}-${classKey.toLowerCase()}`;
}

export function ProfilePanel({ onClose }: { onClose: () => void }) {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const { profile, error, loading } = useProfileState();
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
        className="settings-panel profile-panel"
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        onClick={(e) => e.stopPropagation()}
      >
        <header className="settings-header">
          <h1 id={titleId}>{t("profile.title", { name: profile ? profile.name[lang] : "—" })}</h1>
          <div className="profile-actions">
            <button type="button" className="settings-close" disabled={loading} onClick={() => void reloadProfile()}>
              {loading ? t("profile.loading") : t("profile.reload")}
            </button>
            <button ref={closeButton} type="button" className="settings-close" onClick={onClose}>
              {t("profile.close")}
            </button>
          </div>
        </header>

        {error && (
          <div className="profile-error" role="alert">
            <p>
              <span aria-hidden="true">⚠ </span>
              {translateMessage(t, lang, error)}
            </p>
            <p className="settings-hint">{profile ? t("profile.errorHintKeep") : t("profile.errorHintNone")}</p>
          </div>
        )}

        {profile && <ProfileContent profile={profile} lang={lang} t={t} />}
      </aside>
    </div>
  );
}

function StatusBadge({ profile, group, t }: { profile: Profile; group: string; t: TFunction }) {
  const info = profile.parameters[group];
  if (!info) return null;
  return <span className={`status-badge ${info.status}`}>{t(`profile.status.${info.status}`)}</span>;
}

function ProfileContent({ profile, lang, t }: { profile: Profile; lang: Language; t: TFunction }) {
  const n = (v: number) => formatNumber(v, lang);
  const speed = (rule: SpeedRule | null) => {
    if (!rule) return <span className="sub">—</span>;
    const extra = [
      rule.standardOneCarriageway ? t("profile.classes.oneCarriageway", { speed: rule.standardOneCarriageway }) : null,
      rule.allowed.length ? t("profile.classes.allowed", { values: rule.allowed.join(", ") }) : null,
    ].filter(Boolean);
    return (
      <>
        <strong>{rule.standard}</strong>
        {extra.length > 0 && <span className="sub"> ({extra.join("; ")})</span>}
      </>
    );
  };

  return (
    <>
      <section className="settings-section">
        <h2>{t("profile.classes.heading")}</h2>
        <div className="profile-table-wrap">
          <table className="profile-table">
            <thead>
              <tr>
                <th scope="col">{t("profile.classes.class")}</th>
                <th scope="col">{t("profile.classes.name")}</th>
                <th scope="col">
                  <Term id="design-speed">{t("profile.classes.designSpeed")}</Term> <StatusBadge profile={profile} group="designSpeedKmh" t={t} />
                  <div className="sub">{t("profile.classes.ruralSlashStreet")}</div>
                </th>
                <th scope="col" className="numeric">
                  {t("profile.classes.lanes")} <StatusBadge profile={profile} group="lanesPerDirection" t={t} />
                </th>
                <th scope="col" className="numeric">
                  <Term id="free-flow-speed">{t("profile.classes.freeFlow")}</Term> <StatusBadge profile={profile} group="freeFlowSpeedKmh" t={t} />
                  <div className="sub">{t("profile.classes.urbanSlashRural")}</div>
                </th>
                <th scope="col" className="numeric">
                  <Term id="capacity">{t("profile.classes.capacity")}</Term> <StatusBadge profile={profile} group="capacityPcuHLane" t={t} />
                  <div className="sub">{t("profile.classes.urbanSlashRural")}</div>
                </th>
                <th scope="col">
                  {t("profile.classes.modes")} <StatusBadge profile={profile} group="modes" t={t} />
                </th>
              </tr>
            </thead>
            <tbody>
              {profile.roadClasses.map((c) => {
                const termId = classTermId(profile.id, c.key);
                return (
                  <tr key={c.key}>
                    <th scope="row">
                      <span className="class-key">
                        <span className="class-width" style={{ height: c.display.widthPx }} aria-hidden="true" />
                        {getTerm(termId) ? <Term id={termId}>{c.key}</Term> : c.key}
                      </span>
                    </th>
                    <td>
                      <div className="class-name">{c.name[lang]}</div>
                      <div className="sub">{c.function[lang]}</div>
                    </td>
                    <td>
                      <div>{speed(c.designSpeedKmh.rural)}</div>
                      <div className="sub">{speed(c.designSpeedKmh.street)}</div>
                    </td>
                    <td className="numeric">{c.lanesPerDirection}</td>
                    <td className="numeric">
                      {n(c.freeFlowSpeedKmh.urban)} / {n(c.freeFlowSpeedKmh.rural)}
                    </td>
                    <td className="numeric">
                      {n(c.capacityPcuHLane.urban)} / {n(c.capacityPcuHLane.rural)}
                    </td>
                    <td>
                      <span className="mode-chips">
                        {c.modes.map((m) => (
                          <span key={m} className="mode-chip">
                            {t(`modes.${m}`)}
                          </span>
                        ))}
                      </span>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
        <p className="settings-hint">{t("profile.classes.units")}</p>
      </section>

      <section className="settings-section">
        <h2>
          {t("profile.connections.heading")} <StatusBadge profile={profile} group="connections" t={t} />
        </h2>
        <ul className="profile-list">
          {profile.connections.map((c) => (
            <li key={c.from}>
              {t("profile.connections.rule", { from: c.from, allowed: c.allowed.join(", ") })}
              {c.interchangeRequired && ` ${t("profile.connections.interchange")}`}
            </li>
          ))}
        </ul>
      </section>

      <section className="settings-section">
        <h2>
          <Term id="road-category">{t("profile.categories.heading")}</Term>{" "}
          <StatusBadge profile={profile} group="adminCategories" t={t} />
        </h2>
        <ul className="profile-list">
          {profile.adminCategories.map((c) => (
            <li key={c.id}>
              {t("profile.categories.rule", { category: c.name[lang], class: c.standardClass, pattern: c.refPattern })}
            </li>
          ))}
        </ul>
      </section>

      <section className="settings-section">
        <h2>
          {t("profile.osm.heading")} <StatusBadge profile={profile} group="osmClassification" t={t} />
        </h2>
        <p className="settings-hint">{t("profile.osm.intro")}</p>
        <ol className="profile-list">
          {profile.osmClassification.rules.map((rule, i) => (
            <li key={i}>{describeRule(rule, profile, t)}</li>
          ))}
        </ol>
        <p className="settings-hint">{t("profile.osm.unmatched")}</p>
      </section>

      <section className="settings-section">
        <h2>{t("profile.statusHeading")}</h2>
        <dl className="profile-sources">
          {Object.entries(profile.parameters).map(([group, info]) => (
            <div key={group}>
              <dt>
                {t(`profile.parameters.${group}`, { defaultValue: group })}{" "}
                <StatusBadge profile={profile} group={group} t={t} />
              </dt>
              <dd>
                {info.note[lang]}
                <span className="sub">
                  {" "}
                  ({info.sources.map((s) => profile.sources.find((src) => src.id === s)?.title ?? s).join("; ")})
                </span>
              </dd>
            </div>
          ))}
        </dl>
      </section>
    </>
  );
}

function describeRule(rule: OsmRule, profile: Profile, t: TFunction): string {
  const which = rule.highway.includes("*") ? t("profile.osm.anyRoad") : `highway = ${rule.highway.join(", ")}`;
  const ref = rule.refPattern ? `, ${t("profile.osm.ref", { pattern: rule.refPattern })}` : "";
  const result = rule.class
    ? rule.class
    : rule.classFromTag
      ? t("profile.osm.fromTag", { tag: rule.classFromTag })
      : t("profile.osm.fromCategory", { tag: profile.osmClassification.categoryTag });
  return `${which}${ref} → ${result}`;
}
