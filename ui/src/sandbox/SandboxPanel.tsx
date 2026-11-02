import { useEffect } from "react";
import { useTranslation } from "react-i18next";
import { Term } from "../glossary/Term";
import { getTerm } from "../glossary";
import { classTermId } from "../profile/ProfilePanel";
import { laneWarning } from "./laneLimits";
import { formatNumber } from "../i18n/format";
import { isLanguage } from "../i18n/language";
import { useProfile } from "../profile";
import { SegmentedControl } from "../SegmentedControl";
import { propsOf, roadPoints, type RoadProps } from "./model";
import type { SnapSettings } from "./snapping";
import {
  applyEdit,
  cancelDraft,
  cycleAlignment,
  getSandbox,
  redo,
  selectRoad,
  setNewRoadProps,
  setRampTaper,
  setRingRadius,
  setSnap,
  setSnapOff,
  setTool,
  undo,
  useSandbox,
  MAX_RAMP_TAPER_M,
  MIN_RAMP_TAPER_M,
  type Tool,
} from "./store";

const TOOLS: readonly Tool[] = ["select", "road", "curve", "roundabout", "split"];
const LEVELS = ["-1", "0", "1"] as const;
const MAX_LANES = 6;
const SNAP_KINDS: readonly (keyof SnapSettings)[] = ["ends", "lanes", "angle", "parallel", "grid"];

/** Snapping switches (each on or off), and a reminder that Alt turns snapping off for a moment. */
function SnapToggles() {
  const { t } = useTranslation();
  const { snap, snapOff } = useSandbox();
  return (
    <>
      <h3>
        <Term id="snapping">{t("sandbox.snap.title")}</Term>
      </h3>
      <div className="snap-toggles" role="group" aria-label={t("sandbox.snap.title")}>
        {SNAP_KINDS.map((kind) => (
          <button
            key={kind}
            type="button"
            className={snap[kind] && !snapOff ? "active" : undefined}
            aria-pressed={snap[kind]}
            title={t(`sandbox.snap.help.${kind}`)}
            onClick={() => setSnap({ [kind]: !snap[kind] })}
          >
            {t(`sandbox.snap.${kind}`)}
          </button>
        ))}
      </div>
      <p className="sandbox-hint">{t(snapOff ? "sandbox.snap.off" : "sandbox.snap.altHint")}</p>
    </>
  );
}

/** A gentle note when the road has more lanes than its class allows (never blocks it). */
function LaneLimit({ props }: { props: RoadProps }) {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const profile = useProfile();
  const warning = profile ? laneWarning(profile, props) : null;
  if (!profile || !warning) return null;
  const termId = classTermId(profile.id, props.class);
  return (
    <p className="sandbox-note" role="note">
      {t(warning.oneWay ? "sandbox.laneLimit.oneWay" : "sandbox.laneLimit.twoWay", { class: props.class, max: warning.max })}{" "}
      {getTerm(termId) && <Term id={termId}>{t("sandbox.laneLimit.aboutClass", { class: props.class })}</Term>}
      {warning.suggest && (
        <>
          {" "}
          {t("sandbox.laneLimit.suggest")}{" "}
          <Term id={classTermId(profile.id, warning.suggest.key)}>
            {warning.suggest.key} · {warning.suggest.name[lang]}
          </Term>
        </>
      )}
    </p>
  );
}

/** Road settings: class, lanes per direction and level. */
function RoadFields({ props, onChange }: { props: RoadProps; onChange: (p: Partial<RoadProps>) => void }) {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const profile = useProfile();
  const lanes = (key: "lanesForward" | "lanesBackward", label: string) => (
    <label className="sandbox-field">
      <span>{label}</span>
      <span className="stepper">
        <button
          type="button"
          aria-label={t("sandbox.fewerLanes")}
          disabled={props[key] <= 0 || props.lanesForward + props.lanesBackward <= 1}
          onClick={() => onChange({ [key]: props[key] - 1 })}
        >
          −
        </button>
        <output>{props[key]}</output>
        <button type="button" aria-label={t("sandbox.moreLanes")} disabled={props[key] >= MAX_LANES} onClick={() => onChange({ [key]: props[key] + 1 })}>
          +
        </button>
      </span>
    </label>
  );
  return (
    <div className="sandbox-fields">
      <label className="sandbox-field">
        <span>
          <Term id="road-class">{t("sandbox.class")}</Term>
        </span>
        <select value={props.class} onChange={(e) => onChange({ class: e.target.value })}>
          {profile?.roadClasses.map((c) => (
            <option key={c.key} value={c.key}>
              {c.key} · {c.name[lang]}
            </option>
          ))}
        </select>
      </label>
      {lanes("lanesForward", t("sandbox.lanesForward"))}
      {lanes("lanesBackward", t("sandbox.lanesBackward"))}
      <LaneLimit props={props} />
      <div className="sandbox-field">
        <span>
          <Term id="grade-separation">{t("sandbox.level")}</Term>
        </span>
        <SegmentedControl
          label={t("sandbox.level")}
          options={LEVELS.map((l) => ({ value: l, label: t(`sandbox.levels.${l}`) }))}
          value={String(props.level) as (typeof LEVELS)[number]}
          onChange={(v) => onChange({ level: Number(v) })}
        />
      </div>
    </div>
  );
}

/** The Sandbox tools (left of the map): drawing tools, new-road settings, undo/redo, and the
 *  selected road's settings. */
export function SandboxPanel() {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const sb = useSandbox();
  const selected = sb.selected !== null ? sb.model.roads.find((r) => r.id === sb.selected) : undefined;

  // Keyboard: Escape cancels drawing (or the selection), Ctrl+Z / Ctrl+Y undo and redo, Delete
  // removes the selected road.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLSelectElement) return;
      const s = getSandbox();
      if (e.key === "Tab" && !e.ctrlKey && !e.altKey && cycleAlignment()) {
        // At a road end of another width: the next alignment (left edge, centred, right edge).
        e.preventDefault();
      } else if (e.key === "Escape") {
        if (s.draft.length) cancelDraft();
        else selectRoad(null);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "z") {
        e.preventDefault();
        if (e.shiftKey) redo();
        else undo();
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "y") {
        e.preventDefault();
        redo();
      } else if (e.key === "Delete" && s.selected !== null) {
        void applyEdit({ type: "deleteRoad", id: s.selected });
      }
    };
    // Holding Alt turns snapping off; it comes back when Alt is released or the window loses focus.
    const onAlt = (e: KeyboardEvent) => {
      if (e.key !== "Alt") return;
      // Alt alone would move the focus to the window menu.
      e.preventDefault();
      setSnapOff(e.type === "keydown");
    };
    const onBlur = () => setSnapOff(false);
    window.addEventListener("keydown", onKey);
    window.addEventListener("keydown", onAlt);
    window.addEventListener("keyup", onAlt);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keydown", onAlt);
      window.removeEventListener("keyup", onAlt);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  const length = selected
    ? roadPoints(sb.model, selected).reduce((acc, p, k, all) => (k ? acc + Math.hypot(p.x - all[k - 1]!.x, p.y - all[k - 1]!.y) : 0), 0)
    : 0;

  return (
    <aside className="sandbox-panel" aria-label={t("sandbox.title")}>
      <h2>{t("sandbox.title")}</h2>
      <div className="sandbox-tools" role="group" aria-label={t("sandbox.tools")}>
        {TOOLS.map((tool) => (
          <button key={tool} type="button" className={sb.tool === tool ? "active" : undefined} aria-pressed={sb.tool === tool} onClick={() => setTool(tool)}>
            {t(`sandbox.tool.${tool}`)}
          </button>
        ))}
      </div>
      <p className="sandbox-hint">
        {t(`sandbox.hint.${sb.tool}`)}
        {sb.draft.length > 0 && ` ${t("sandbox.hint.cancel")}`}
      </p>

      {sb.tool !== "select" && sb.tool !== "split" && (
        <>
          <h3>{sb.tool === "roundabout" ? <Term id="roundabout">{t("sandbox.newRoundabout")}</Term> : t("sandbox.newRoad")}</h3>
          <RoadFields props={sb.props} onChange={setNewRoadProps} />
          {sb.tool === "roundabout" && (
            <label className="sandbox-field">
              <span>{t("sandbox.ringRadius")}</span>
              <input
                type="number"
                min={8}
                max={60}
                step={1}
                value={sb.ringRadiusM}
                onChange={(e) => {
                  const v = Number(e.target.value);
                  if (Number.isFinite(v)) setRingRadius(Math.min(60, Math.max(8, v)));
                }}
              />
            </label>
          )}
          {(sb.tool === "road" || sb.tool === "curve") && sb.props.lanesBackward === 0 && (
            <>
              <label className="sandbox-field">
                <span>
                  <Term id="lane-taper">{t("sandbox.rampTaper")}</Term>
                </span>
                <input
                  type="number"
                  min={MIN_RAMP_TAPER_M}
                  max={MAX_RAMP_TAPER_M}
                  step={5}
                  value={sb.rampTaperM}
                  onChange={(e) => {
                    const v = Number(e.target.value);
                    if (Number.isFinite(v)) setRampTaper(v);
                  }}
                />
              </label>
              <p className="sandbox-note" role="note">
                {t("sandbox.rampTaperNote")} <Term id="on-ramp">{t("sandbox.rampAbout")}</Term>
              </p>
            </>
          )}
          <SnapToggles />
        </>
      )}

      <div className="sandbox-actions">
        <button type="button" className="text-button" disabled={sb.past.length === 0} onClick={undo} title={t("sandbox.undoKey")}>
          {t("sandbox.undo")}
        </button>
        <button type="button" className="text-button" disabled={sb.future.length === 0} onClick={redo} title={t("sandbox.redoKey")}>
          {t("sandbox.redo")}
        </button>
        <button type="button" className="text-button" disabled={sb.model.roads.length === 0} onClick={() => void applyEdit({ type: "clear" })}>
          {t("sandbox.clear")}
        </button>
      </div>

      {selected && (
        <section className="sandbox-selected" aria-label={t("sandbox.selectedRoad")}>
          <header>
            <h3>{t("sandbox.selectedRoad")}</h3>
            <button type="button" className="settings-close" onClick={() => selectRoad(null)}>
              {t("roadInfo.close")}
            </button>
          </header>
          <p className="sub">
            {t("sandbox.length", { length: formatNumber(length, lang, 0) })} ·{" "}
            {selected.lanesForward > 0 && selected.lanesBackward > 0 ? t("roadInfo.twoWay") : <Term id="one-way-road">{t("roadInfo.oneWay")}</Term>}
          </p>
          <RoadFields props={propsOf(selected)} onChange={(p) => void applyEdit({ type: "setRoad", id: selected.id, props: { ...propsOf(selected), ...p } })} />
          <div className="sandbox-actions">
            <button type="button" className="text-button" onClick={() => setTool("split")}>
              {t("sandbox.tool.split")}
            </button>
            <button type="button" className="text-button" onClick={() => void applyEdit({ type: "deleteRoad", id: selected.id })}>
              {t("sandbox.delete")}
            </button>
          </div>
        </section>
      )}
    </aside>
  );
}
