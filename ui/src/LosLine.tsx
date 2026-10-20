import { LOS_ENCODING } from "./theme/encoding";
import { colorVar } from "./theme";
import type { LosLevel } from "./theme/presets";

const BASE_WIDTH_PX = 3;
const LENGTH_PX = 64;

/** A short road-like line showing how one LOS level is drawn: colour + width + dash pattern. */
export function LosLine({ level, color }: { level: LosLevel; color?: string }) {
  const { widthFactor, dash } = LOS_ENCODING[level];
  const width = BASE_WIDTH_PX * widthFactor;
  const height = BASE_WIDTH_PX * 3.2;
  return (
    <svg className="los-line" width={LENGTH_PX} height={height} viewBox={`0 0 ${LENGTH_PX} ${height}`} aria-hidden="true">
      <line
        x1={width / 2}
        x2={LENGTH_PX - width / 2}
        y1={height / 2}
        y2={height / 2}
        stroke={color ?? `var(${colorVar("los", level)})`}
        strokeWidth={width}
        strokeLinecap="round"
        strokeDasharray={dash ? `${dash[0] * width} ${dash[1] * width}` : undefined}
      />
    </svg>
  );
}
