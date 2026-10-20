// Congestion is never shown by colour alone: each LOS level also has a line width and dash
// pattern. Lighter traffic = thinner, gapped line; heavier traffic = thicker, solid line.
// Map layers (step 2.3) and the previews in the UI use the same table.

import type { LosLevel } from "./presets";

export interface LineEncoding {
  /** Multiplier on the road's base line width. */
  widthFactor: number;
  /** Dash and gap lengths in line widths, or null for a solid line. */
  dash: readonly [number, number] | null;
}

export const LOS_ENCODING: Record<LosLevel, LineEncoding> = {
  A: { widthFactor: 1.0, dash: [1, 2.5] },
  B: { widthFactor: 1.25, dash: [3, 2] },
  C: { widthFactor: 1.55, dash: [7, 1.5] },
  D: { widthFactor: 1.95, dash: null },
  E: { widthFactor: 2.45, dash: null },
  F: { widthFactor: 3.1, dash: null },
};
