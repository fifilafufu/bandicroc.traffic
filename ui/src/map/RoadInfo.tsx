import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { Term } from "../glossary/Term";
import { getTerm } from "../glossary";
import { logError } from "../errors/log";
import { formatNumber } from "../i18n/format";
import { isLanguage } from "../i18n/language";
import { selectEdge, useNetwork } from "../network/store";
import { useProfile } from "../profile";
import { classTermId } from "../profile/ProfilePanel";

interface DirectionInfo {
  lanes: number;
  maxspeedKmh: number | null;
  freeFlowSpeedKmh: number;
  speedSource: "maxspeedTag" | "zoneCode" | "classDefault";
  capacityPcuH: number;
}

interface EdgeInfo {
  index: number;
  name: string | null;
  roadRef: string | null;
  classKey: string;
  classSource: "officialTag" | "roadNumber" | "category" | "osmType" | "ramp";
  upgrade: "none" | "lanes" | "routeContinuity";
  ramp: boolean;
  area: "urban" | "rural";
  lengthM: number;
  osmWay: number;
  forward: DirectionInfo | null;
  backward: DirectionInfo | null;
}

/** Details of the clicked road: class, lanes, speeds and capacity in each direction. */
export function RoadInfo() {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const { selected } = useNetwork();
  const profile = useProfile();
  const [info, setInfo] = useState<EdgeInfo | null>(null);

  useEffect(() => {
    setInfo(null);
    if (selected === null || !isTauri()) return;
    let current = true;
    invoke<EdgeInfo>("edge_info", { index: selected })
      .then((i) => current && setInfo(i))
      .catch((e) => logError("edge_info failed", e));
    return () => {
      current = false;
    };
  }, [selected]);

  if (selected === null || !info) return null;
  const n = (v: number, d = 0) => formatNumber(v, lang, d);
  const cls = profile?.roadClasses.find((c) => c.key === info.classKey);
  const termId = profile ? classTermId(profile.id, info.classKey) : "";
  const title = info.name ?? info.roadRef ?? t("roadInfo.unnamed");
  const oneWay = !info.forward || !info.backward;

  const direction = (label: string, d: DirectionInfo) => (
    <div className="road-direction">
      <h3>{label}</h3>
      <dl>
        <dt>{t("roadInfo.lanes")}</dt>
        <dd>{d.lanes}</dd>
        <dt>
          <Term id="free-flow-speed">{t("roadInfo.freeFlowSpeed")}</Term>
        </dt>
        <dd>
          {n(d.freeFlowSpeedKmh)} {t("units.kmPerHour")}
          <span className="sub"> {t(`roadInfo.speedSource.${d.speedSource}`, { limit: d.maxspeedKmh ? n(d.maxspeedKmh) : "" })}</span>
        </dd>
        <dt>
          <Term id="capacity">{t("roadInfo.capacity")}</Term>
        </dt>
        <dd>
          {n(d.capacityPcuH)} <Term id="pcu">{t("units.pcuPerHour")}</Term>
        </dd>
      </dl>
    </div>
  );

  return (
    <aside className="road-info" aria-label={t("roadInfo.label")}>
      <header>
        <div>
          <h2>{title}</h2>
          {info.name && info.roadRef && <p className="sub">{info.roadRef}</p>}
        </div>
        <button type="button" className="settings-close" onClick={() => selectEdge(null)}>
          {t("roadInfo.close")}
        </button>
      </header>
      <p className="road-class">
        {getTerm(termId) ? <Term id={termId}>{info.classKey}</Term> : info.classKey}
        {cls && ` · ${cls.name[lang]}`}
        {info.ramp && (
          <>
            {" · "}
            <Term id="ramp">{t("roadInfo.ramp")}</Term>
          </>
        )}
      </p>
      <p className="road-class-reason">
        <span className="sub">{t("roadInfo.classReason")} </span>
        {t(`roadInfo.classSource.${info.classSource}`, { ref: info.roadRef ?? "" })}
        {info.upgrade !== "none" && `; ${t(`roadInfo.upgrade.${info.upgrade}`)}`}
      </p>
      <dl className="road-facts">
        <dt>
          <Term id="built-up-area">{t("roadInfo.area")}</Term>
        </dt>
        <dd>{t(`roadInfo.areas.${info.area}`)}</dd>
        <dt>{t("roadInfo.length")}</dt>
        <dd>
          {n(info.lengthM)} {t("units.metres")}
        </dd>
        <dt>{t("roadInfo.traffic")}</dt>
        <dd>{oneWay ? t("roadInfo.oneWay") : t("roadInfo.twoWay")}</dd>
      </dl>
      {info.forward && direction(oneWay ? t("roadInfo.direction") : t("roadInfo.forward"), info.forward)}
      {info.backward && direction(oneWay ? t("roadInfo.direction") : t("roadInfo.backward"), info.backward)}
      <p className="sub osm-id">{t("roadInfo.osmWay", { id: String(info.osmWay) })}</p>
    </aside>
  );
}
