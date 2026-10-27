// Lane limits per road class (from the country profile, PL: Dz.U. 2022 poz. 1518 § 15). The
// Sandbox never blocks more lanes; it explains the rule and suggests a class that allows them.

import type { Profile, RoadClass } from "../profile";
import type { RoadProps } from "./model";

export interface LaneWarning {
  /** The class's limit for this kind of road (two-way or one-way). */
  max: number;
  oneWay: boolean;
  /** The lowest class in the hierarchy that allows these lanes, if any. */
  suggest: RoadClass | null;
}

function allows(c: RoadClass, most: number, oneWay: boolean): boolean {
  return most <= (oneWay ? c.display.maxLanesOneWay : c.display.maxLanesPerDirection);
}

/** A warning when the road has more lanes in a direction than its class allows, else null. */
export function laneWarning(profile: Profile, props: RoadProps): LaneWarning | null {
  const cls = profile.roadClasses.find((c) => c.key === props.class);
  if (!cls) return null;
  const oneWay = props.lanesForward === 0 || props.lanesBackward === 0;
  const most = Math.max(props.lanesForward, props.lanesBackward);
  if (allows(cls, most, oneWay)) return null;
  // Rank 1 is the top of the hierarchy: suggest the least important class that fits.
  const suggest = [...profile.roadClasses].sort((a, b) => b.rank - a.rank).find((c) => allows(c, most, oneWay)) ?? null;
  return { max: oneWay ? cls.display.maxLanesOneWay : cls.display.maxLanesPerDirection, oneWay, suggest };
}
