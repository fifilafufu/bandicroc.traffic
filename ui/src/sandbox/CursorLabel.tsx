import { useTranslation } from "react-i18next";
import { formatNumber } from "../i18n/format";
import { isLanguage } from "../i18n/language";
import { translateMessage } from "../i18n/message";
import { measure } from "./snapping";
import { useSandbox } from "./store";

/** Pixels between the pointer and its label. */
const OFFSET_PX = 16;
/** Closer than this to the right edge, the label goes to the pointer's left. */
const FLIP_PX = 340;

/** Next to the pointer while drawing: the length and direction of the piece being drawn, what it
 *  snapped to, the road-end lanes it would take, and why the placement is not possible. */
export function CursorLabel() {
  const { t, i18n } = useTranslation();
  const lang = isLanguage(i18n.language) ? i18n.language : "en";
  const { pointer, draft, tool, preview, snapOff } = useSandbox();
  if (!pointer || tool === "select" || tool === "split") return null;
  const { snap } = pointer;
  const lines: { text: string; problem?: boolean }[] = [];
  const last = draft[draft.length - 1];
  if (last && (tool === "road" || tool === "curve")) {
    const piece = measure(last, snap.at);
    lines.push({
      text: t("sandbox.cursor.piece", { length: formatNumber(piece.lengthM, lang, 1), bearing: formatNumber(piece.bearingDeg, lang, 0) }),
    });
    if (draft.length > 1) {
      const total = [...draft, snap.at].reduce((acc, p, k, all) => (k ? acc + measure(all[k - 1]!, p).lengthM : 0), 0);
      lines.push({ text: t("sandbox.cursor.total", { length: formatNumber(total, lang, 1) }) });
    }
  }
  if (snapOff) lines.push({ text: t("sandbox.snap.off") });
  else if (snap.kind) lines.push({ text: t(`sandbox.snap.kind.${snap.kind}`) });
  if (snap.join && snap.join.options.length > 1) {
    lines.push({ text: t(`sandbox.align.${snap.join.drawSide}`) });
    lines.push({ text: t("sandbox.align.tab") });
  }
  if (snap.slot && !(snap.join && snap.join.options.length > 1)) {
    const { slot, port, valid } = snap.slot;
    lines.push({
      text: t("sandbox.cursor.lanes", { first: slot.first + 1, last: slot.first + slot.count, of: port.lanes.length }),
    });
    if (!valid) lines.push({ text: t("sandbox.error.laneTaken"), problem: true });
  } else if (snap.slot && !snap.slot.valid) {
    lines.push({ text: t("sandbox.error.laneTaken"), problem: true });
  }
  if (preview?.problem && !(snap.slot && !snap.slot.valid)) lines.push({ text: translateMessage(t, lang, preview.problem), problem: true });
  if (lines.length === 0) return null;
  return (
    <div
      className={pointer.screen[0] > window.innerWidth - FLIP_PX ? "cursor-label flip" : "cursor-label"}
      style={{ left: pointer.screen[0] + OFFSET_PX, top: pointer.screen[1] + OFFSET_PX }}
      aria-live="polite"
    >
      {lines.map((l, k) => (
        <div key={k} className={l.problem ? "problem" : undefined}>
          {l.text}
        </div>
      ))}
    </div>
  );
}
