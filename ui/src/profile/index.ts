// The active country profile. For now only Poland exists and the UI reads the JSON directly;
// step 1.1 moves loading and validation into the Rust core (tm-profile) and adds profile choice.

import pl from "../../../data/profiles/pl.json";
import type { LocalizedText } from "../glossary";
import type { LosLevel } from "../theme/presets";

export type LosBoundedLevel = Exclude<LosLevel, "F">;

export interface Profile {
  id: string;
  name: LocalizedText;
  los: {
    metric: "vc";
    upperBounds: Record<LosBoundedLevel, number>;
    status: "draft" | "verified" | "calibrated";
    source: string;
  };
}

export const ACTIVE_PROFILE = pl as Profile;
