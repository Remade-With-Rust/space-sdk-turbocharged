// SPDX-FileCopyrightText: Cloud Imperium Games
//
// SPDX-License-Identifier: LicenseRef-StarCitizen-Developer-Terms

import { setText } from "../text";
import { colors } from "../../theme";

const NUM_SEGMENTS = 20;

/**
 * The colour that the CSS filter brightness(1.1) makes of `hex`. Worked out once: as a filter, each of the hundreds
 * of segments is a drawing pass of its own on every redraw.
 */
function brighter(hex: string): string {
  const channel = (at: number) =>
    Math.min(255, Math.round(parseInt(hex.slice(at, at + 2), 16) * 1.1)).toString(16).padStart(2, "0");
  return `#${channel(1)}${channel(3)}${channel(5)}`;
}

const NOMINAL = brighter(colors.nominal);
const CAUTION = brighter(colors.caution);
const WARNING = brighter(colors.warning);

/**
 * How the fill colour reads the value:
 * - level: a reserve where full is good, such as hull, shields or fuel. Red when low.
 * - load: a strain where full is bad. Red when high.
 * - progress: a process that completes. Amber while it runs, green when done.
 */
export type SegGaugeScale = "level" | "load" | "progress";

function fillColor(scale: SegGaugeScale, v: number): string {
  switch (scale) {
    case "level":
      return v > 0.6 ? NOMINAL : v > 0.3 ? CAUTION : WARNING;
    case "load":
      return v < 0.6 ? NOMINAL : v < 0.85 ? CAUTION : WARNING;
    case "progress":
      return v >= 0.999 ? NOMINAL : CAUTION;
  }
}

export interface SegGauge {
  element: HTMLElement;
  /** `value` (0..1) fills the bar. `text` is the catalog text shown at the right. */
  update(value: number, text: string): void;
}

/** Segmented notched gauge — military/tactical style discrete block bar. */
export function createSegGauge(label: string, scale: SegGaugeScale = "level"): SegGauge {
  const row = document.createElement("div");
  row.className = "seg-gauge";

  const lbl = document.createElement("span");
  lbl.className = "seg-gauge-label";
  setText(lbl, label);

  const trackWrap = document.createElement("div");
  trackWrap.className = "seg-gauge-track-wrap";

  const track = document.createElement("div");
  track.className = "seg-gauge-track";

  // Build individual segments
  const segments: HTMLElement[] = [];
  for (let i = 0; i < NUM_SEGMENTS; i++) {
    const seg = document.createElement("span");
    seg.className = "seg-gauge-seg";
    track.appendChild(seg);
    segments.push(seg);
  }

  // Tick marks row beneath the bar
  const ticks = document.createElement("div");
  ticks.className = "seg-gauge-ticks";
  for (let i = 0; i <= NUM_SEGMENTS; i++) {
    const tick = document.createElement("span");
    tick.className = i % 5 === 0 ? "seg-gauge-tick seg-gauge-tick--major" : "seg-gauge-tick";
    ticks.appendChild(tick);
  }

  trackWrap.appendChild(track);
  trackWrap.appendChild(ticks);

  const val = document.createElement("span");
  val.className = "seg-gauge-value";
  setText(val, "\u2014");

  row.appendChild(lbl);
  row.appendChild(trackWrap);
  row.appendChild(val);

  // What the segments show now. Only those that change are written.
  let shownFilled = 0;
  let shownColor = "";

  function update(value: number, text: string): void {
    const clamped = Math.min(Math.max(value, 0), 1);
    const filled = Math.round(clamped * NUM_SEGMENTS);

    const color = fillColor(scale, clamped);

    const from = color === shownColor ? Math.min(filled, shownFilled) : 0;
    const to = Math.max(filled, shownFilled);
    for (let i = from; i < to; i++) {
      if (i < filled) {
        segments[i].style.background = color;
        segments[i].style.boxShadow = `0 0 3px ${color}40`;
      } else {
        segments[i].style.background = "";
        segments[i].style.boxShadow = "";
      }
    }
    shownFilled = filled;
    shownColor = color;

    if (val.textContent !== text) val.textContent = text;
  }

  return { element: row, update };
}
