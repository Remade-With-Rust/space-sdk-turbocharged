// SPDX-FileCopyrightText: Cloud Imperium Games
//
// SPDX-License-Identifier: LicenseRef-StarCitizen-Developer-Terms

import type { FrameSource } from "../stores/frame-source";
import type { TelemetryFrame } from "../types";
import { setText } from "../dashboard/text";

const STORAGE_KEY = "telemetry-viewer-pinned";

type PinChangeCallback = (pinned: string[]) => void;

export interface TreeViewHandle {
  element: HTMLElement;
  getPinnedFields(): string[];
  onPinChange(fn: (pinned: string[]) => void): void;
  removePinned(path: string): void;
  destroy(): void;
}

export function getValueByPath(obj: unknown, path: string | readonly string[]): unknown {
  const parts = typeof path === "string" ? path.split(".") : path;
  let current: unknown = obj;
  for (const part of parts) {
    if (current == null || typeof current !== "object") {
      return undefined;
    }
    current = (current as Record<string, unknown>)[part];
  }
  return current;
}

export function createTreeView(frameSource: FrameSource): TreeViewHandle {
  const container = document.createElement("div");
  container.className = "tree-root";

  // Pinned fields set
  let pinnedFields: Set<string> = new Set();
  const pinChangeCallbacks: PinChangeCallback[] = [];

  // Restore pinned fields from localStorage
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored) {
      const arr = JSON.parse(stored);
      if (Array.isArray(arr)) {
        pinnedFields = new Set(arr);
      }
    }
  } catch {
    // ignore parse errors
  }

  function savePinned(): void {
    const arr = Array.from(pinnedFields);
    localStorage.setItem(STORAGE_KEY, JSON.stringify(arr));
    for (const cb of pinChangeCallbacks) {
      cb(arr);
    }
  }

  function togglePin(path: string): void {
    if (pinnedFields.has(path)) {
      pinnedFields.delete(path);
    } else {
      pinnedFields.add(path);
    }
    savePinned();
    // Update pin icon for this path
    updatePinIcon(path);
  }

  function removePinned(path: string): void {
    if (pinnedFields.has(path)) {
      pinnedFields.delete(path);
      savePinned();
      updatePinIcon(path);
    }
  }

  // Map from dot-path to the leaf element's icon span (for toggling icon)
  const pinIconMap = new Map<string, HTMLSpanElement>();
  // Map from dot-path to value span (for updating values in place)
  const valueSpanMap = new Map<string, HTMLSpanElement>();
  // Track previous values for change detection
  const previousValues = new Map<string, string>();

  function updatePinIcon(path: string): void {
    const icon = pinIconMap.get(path);
    if (icon) {
      icon.textContent = pinnedFields.has(path) ? "\u{1F4CA}" : "";
    }
  }

  let treeBuilt = false;
  let lastStructureSignature = "";

  function getStructureSignature(obj: unknown, prefix: string): string {
    if (obj == null || typeof obj !== "object") {
      return prefix;
    }
    const keys = Object.keys(obj as Record<string, unknown>).sort();
    const parts: string[] = [];
    for (const key of keys) {
      const fullPath = prefix ? prefix + "." + key : key;
      const val = (obj as Record<string, unknown>)[key];
      if (val != null && typeof val === "object" && !Array.isArray(val)) {
        parts.push(getStructureSignature(val, fullPath));
      } else {
        parts.push(fullPath);
      }
    }
    return parts.join("|");
  }

  function buildTree(obj: unknown, parentEl: HTMLElement, pathPrefix: string): void {
    if (obj == null || typeof obj !== "object") {
      return;
    }

    const keys = Object.keys(obj as Record<string, unknown>);
    for (const key of keys) {
      const fullPath = pathPrefix ? pathPrefix + "." + key : key;
      const val = (obj as Record<string, unknown>)[key];

      if (val != null && typeof val === "object" && !Array.isArray(val)) {
        // Object node - collapsible
        const details = document.createElement("details");
        details.className = "tree-node";
        details.open = true;

        const summary = document.createElement("summary");
        summary.textContent = key;
        details.appendChild(summary);

        const childContainer = document.createElement("div");
        childContainer.className = "pl-4";
        details.appendChild(childContainer);

        parentEl.appendChild(details);

        buildTree(val, childContainer, fullPath);
      } else if (Array.isArray(val)) {
        // Array node - collapsible, show items
        const details = document.createElement("details");
        details.className = "tree-node";
        details.open = false;

        const summary = document.createElement("summary");
        summary.textContent = `${key} [${val.length}]`;
        details.appendChild(summary);

        const childContainer = document.createElement("div");
        childContainer.className = "pl-4";
        details.appendChild(childContainer);

        for (let i = 0; i < val.length; i++) {
          const item = (val as unknown[])[i];
          if (item === undefined) continue;  // skip sparse slots
          const itemPath = fullPath + "." + i;
          if (item != null && typeof item === "object") {
            const itemDetails = document.createElement("details");
            itemDetails.className = "tree-node";

            const itemSummary = document.createElement("summary");
            itemSummary.textContent = `[${i}]`;
            itemDetails.appendChild(itemSummary);

            const itemContainer = document.createElement("div");
            itemContainer.className = "pl-4";
            itemDetails.appendChild(itemContainer);

            childContainer.appendChild(itemDetails);
            buildTree(item, itemContainer, itemPath);
          } else {
            createLeaf(childContainer, `[${i}]`, item, itemPath);
          }
        }

        parentEl.appendChild(details);
      } else {
        // Leaf value
        createLeaf(parentEl, key, val, fullPath);
      }
    }
  }

  function createLeaf(
    parentEl: HTMLElement,
    key: string,
    value: unknown,
    fullPath: string,
  ): void {
    const isNumeric = typeof value === "number";

    const leaf = document.createElement("div");
    leaf.className = "tree-leaf" + (isNumeric ? " pinnable" : "");

    const pinIcon = document.createElement("span");
    pinIcon.className = "tree-pin-icon";
    pinIcon.textContent = pinnedFields.has(fullPath) ? "\u{1F4CA}" : "";
    pinIconMap.set(fullPath, pinIcon);

    const keySpan = document.createElement("span");
    keySpan.className = "tree-key";
    keySpan.textContent = key + ": ";

    const valueSpan = document.createElement("span");
    valueSpan.className = "tree-value";
    valueSpan.textContent = formatValue(value);
    valueSpanMap.set(fullPath, valueSpan);
    previousValues.set(fullPath, formatValue(value));

    leaf.appendChild(pinIcon);
    leaf.appendChild(keySpan);
    leaf.appendChild(valueSpan);

    if (isNumeric) {
      leaf.addEventListener("click", () => {
        togglePin(fullPath);
      });
    }

    parentEl.appendChild(leaf);
  }

  function formatValue(val: unknown): string {
    if (val === null || val === undefined) {
      return "null";
    }
    if (typeof val === "number") {
      // Show up to 4 decimal places, trim trailing zeros
      return Number.isInteger(val) ? val.toString() : val.toFixed(4).replace(/0+$/, "").replace(/\.$/, "");
    }
    if (typeof val === "boolean") {
      return val ? "true" : "false";
    }
    return String(val);
  }

  function updateValues(obj: unknown, pathPrefix: string): void {
    if (obj == null || typeof obj !== "object") {
      return;
    }

    const keys = Object.keys(obj as Record<string, unknown>);
    for (const key of keys) {
      const fullPath = pathPrefix ? pathPrefix + "." + key : key;
      const val = (obj as Record<string, unknown>)[key];

      if (val != null && typeof val === "object" && !Array.isArray(val)) {
        updateValues(val, fullPath);
      } else if (Array.isArray(val)) {
        for (let i = 0; i < val.length; i++) {
          const item = val[i];
          const itemPath = fullPath + "." + i;
          if (item != null && typeof item === "object") {
            updateValues(item, itemPath);
          } else {
            updateLeafValue(itemPath, item);
          }
        }
      } else {
        updateLeafValue(fullPath, val);
      }
    }
  }

  const changed: HTMLSpanElement[] = [];

  function updateLeafValue(fullPath: string, val: unknown): void {
    const valueSpan = valueSpanMap.get(fullPath);
    if (!valueSpan) return;

    const formatted = formatValue(val);
    const prev = previousValues.get(fullPath);

    if (prev !== formatted) {
      setText(valueSpan, formatted);
      previousValues.set(fullPath, formatted);

      changed.push(valueSpan);
    }
  }

  /** Restarts the highlight of every changed value. One forced reflow is enough for all of them. */
  function highlightChanged(): void {
    if (changed.length === 0) return;
    for (const span of changed) span.classList.remove("changed");
    void container.offsetWidth; // force reflow for WebView2 animation retrigger
    for (const span of changed) span.classList.add("changed");
    changed.length = 0;
  }

  let lastUpdateTime = 0;

  // While the Raw Data tab is hidden the tree rests. When it is shown again it takes over the newest frame at once.
  let shown = false;
  let missed: TelemetryFrame | null = null;
  const visible = new IntersectionObserver((entries) => {
    shown = entries[entries.length - 1].isIntersecting;
    if (shown && missed) {
      lastUpdateTime = 0;
      show(missed);
    }
  });
  visible.observe(container);

  const unsubFrame = frameSource.onFrame((frame) => {
    if (shown) show(frame);
    else missed = frame;
  });

  function show(frame: TelemetryFrame): void {
    const now = performance.now();
    if (now - lastUpdateTime < 200) return; // 5Hz throttle
    lastUpdateTime = now;

    const caughtUp = missed !== null;
    missed = null;

    const sig = getStructureSignature(frame, "");

    if (!treeBuilt) {
      container.innerHTML = "";
      pinIconMap.clear();
      valueSpanMap.clear();
      previousValues.clear();
      buildTree(frame, container, "");
      treeBuilt = true;
      lastStructureSignature = sig;
    } else if (sig !== lastStructureSignature) {
      container.innerHTML = "";
      pinIconMap.clear();
      valueSpanMap.clear();
      previousValues.clear();
      buildTree(frame, container, "");
      lastStructureSignature = sig;
    } else {
      updateValues(frame, "");
      // Nobody saw the values from before, so those are not highlighted.
      if (caughtUp) changed.length = 0;
      else highlightChanged();
    }
  }

  return {
    element: container,
    getPinnedFields(): string[] {
      return Array.from(pinnedFields);
    },
    onPinChange(fn: (pinned: string[]) => void): void {
      pinChangeCallbacks.push(fn);
      // Immediately call with current state
      fn(Array.from(pinnedFields));
    },
    removePinned,
    destroy(): void {
      unsubFrame();
      visible.disconnect();
      pinIconMap.clear();
      valueSpanMap.clear();
      previousValues.clear();
    },
  };
}
