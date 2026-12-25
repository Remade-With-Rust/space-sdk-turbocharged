// SPDX-FileCopyrightText: Cloud Imperium Games
//
// SPDX-License-Identifier: LicenseRef-StarCitizen-Developer-Terms

import { setText } from "../text";
/** Backlit status chip: a small tag and a label. The style is one of off, nominal, caution, or warning. */
export interface Chip {
  element: HTMLElement;
  set(style: string, text: string): void;
}

export function createChip(tag: string): Chip {
  const chip = document.createElement("div");
  chip.className = "boost-chip boost-chip--off";
  const tagEl = document.createElement("span");
  tagEl.className = "boost-chip-tag";
  setText(tagEl, tag);
  const label = document.createElement("span");
  label.className = "boost-chip-label";
  setText(label, "—");
  chip.appendChild(tagEl);
  chip.appendChild(label);
  return {
    element: chip,
    set(style: string, text: string): void {
      chip.className = `boost-chip boost-chip--${style}`;
      setText(label, text);
    },
  };
}
