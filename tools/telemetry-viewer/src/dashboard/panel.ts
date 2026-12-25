// SPDX-FileCopyrightText: Cloud Imperium Games
//
// SPDX-License-Identifier: LicenseRef-StarCitizen-Developer-Terms

import { telemetryStore } from "../stores/telemetry";
import type { TelemetryFrame } from "../types";
import type { FrameSource } from "../stores/frame-source";

export interface PanelCallbacks {
  onRemove?: (id: string) => void;
}

export interface PanelOptions {
  /** Set by modules that keep a history or a memory in onUpdate, or that hide themselves. */
  alwaysUpdate?: boolean;
  id: string;
  title: string;
  size?: "sm" | "md" | "lg";
  disabledOverlay?: string;
}

export interface PanelHandle {
  element: HTMLElement;
  content: HTMLElement;
  header: HTMLElement;
  setDisabled(disabled: boolean): void;
  setEditMode(editing: boolean): void;
  destroy(): void;
}

// One observer for all panels. A panel outside the scroll area keeps its picture and refreshes it once a second.
const ASLEEP_MS = 1000;
const onSight = new Map<Element, (visible: boolean) => void>();
let watcher: IntersectionObserver | null = null;
function watch(el: HTMLElement, fn: (visible: boolean) => void): void {
  watcher ??= new IntersectionObserver((entries) => {
    for (const e of entries) onSight.get(e.target)?.(e.isIntersecting);
  }, { root: document.getElementById("content"), rootMargin: "80px" });
  onSight.set(el, fn);
  watcher.observe(el);
}

export function createPanel(
  titleOrOpts: string | PanelOptions,
  onUpdate: (container: HTMLElement, frame: TelemetryFrame) => void,
  frameSource?: FrameSource,
  callbacks?: PanelCallbacks,
): PanelHandle {
  const source = frameSource ?? telemetryStore;
  const opts: PanelOptions =
    typeof titleOrOpts === "string"
      ? { id: titleOrOpts.toLowerCase().replace(/\s+/g, "-"), title: titleOrOpts }
      : titleOrOpts;

  const section = document.createElement("section");
  section.className = "panel";
  if (opts.size) {
    section.classList.add(`panel--${opts.size}`);
  }
  section.dataset.moduleId = opts.id;

  // Header
  const header = document.createElement("div");
  header.className = "panel-header";

  // Drag grip (hidden by default, shown in edit mode)
  const dragGrip = document.createElement("span");
  dragGrip.className = "panel-drag-handle";
  dragGrip.innerHTML = "&#x2807;"; // ⠇ 6-dot braille pattern
  dragGrip.style.display = "none";

  const titleSpan = document.createElement("span");
  titleSpan.className = "panel-title";
  titleSpan.textContent = opts.title;

  const headerActions = document.createElement("span");
  headerActions.className = "panel-header-actions";

  // Remove button (hidden by default, shown in edit mode)
  const removeBtn = document.createElement("button");
  removeBtn.className = "panel-remove-btn";
  removeBtn.textContent = "\u2715"; // ✕
  removeBtn.title = "Remove module";
  removeBtn.style.display = "none";
  removeBtn.addEventListener("click", (e) => {
    e.stopPropagation();
    if (callbacks?.onRemove) {
      callbacks.onRemove(opts.id);
    }
  });

  const toggleBtn = document.createElement("button");
  toggleBtn.className = "panel-toggle";
  toggleBtn.textContent = "\u25BC"; // ▼

  headerActions.appendChild(removeBtn);
  headerActions.appendChild(toggleBtn);

  header.appendChild(dragGrip);
  header.appendChild(titleSpan);
  header.appendChild(headerActions);

  // Content
  const content = document.createElement("div");
  content.className = "panel-content";

  section.appendChild(header);
  section.appendChild(content);

  // Disabled overlay
  let overlayEl: HTMLElement | null = null;
  if (opts.disabledOverlay) {
    overlayEl = document.createElement("div");
    overlayEl.className = "panel-disabled-overlay panel-overlay--hidden";
    const overlayLabel = document.createElement("span");
    overlayLabel.className = "panel-disabled-label";
    overlayLabel.textContent = opts.disabledOverlay;
    overlayEl.appendChild(overlayLabel);
    section.appendChild(overlayEl);
  }

  // Collapse toggle
  let collapsed = false;
  toggleBtn.addEventListener("click", () => {
    collapsed = !collapsed;
    toggleBtn.textContent = collapsed ? "\u25B6" : "\u25BC"; // ▶ or ▼
    content.classList.toggle("panel-content--collapsed", collapsed);
  });

  // Throttled frame subscription via requestAnimationFrame
  let destroyed = false;
  let latestFrame: TelemetryFrame | null = null;
  let rafScheduled = false;
  let staleTimer: ReturnType<typeof setTimeout> | null = null;
  const STALE_MS = 2000;

  function resetStaleTimer(): void {
    if (staleTimer) clearTimeout(staleTimer);
    staleTimer = setTimeout(() => {
      waiting = false;
      // No frame received for STALE_MS — show disabled overlay
      setDisabled(true);
    }, STALE_MS);
  }

  let awake = true;
  let drawnAt = -Infinity;
  let waiting = false; // a frame arrived that this panel has not drawn yet
  watch(section, (visible) => {
    // Fades nobody can see are switched off. They would run on every screen refresh.
    section.classList.toggle("panel--away", !visible);
    if (opts.alwaysUpdate) return;
    awake = visible;
    if (visible && waiting) schedule();
  });

  const unsubFrame = source.onFrame((frame: TelemetryFrame) => {
    latestFrame = frame;
    waiting = true;
    resetStaleTimer();
    if (awake || performance.now() - drawnAt >= ASLEEP_MS) schedule();
  });

  function schedule(): void {
    if (!rafScheduled) {
      rafScheduled = true;
      requestAnimationFrame(() => {
        rafScheduled = false;
        if (destroyed) return;
        waiting = false;
        drawnAt = performance.now();
        if (latestFrame) {
          try {
            onUpdate(content, latestFrame);
          } catch (err) {
            console.error(`[panel:${opts.title}] onUpdate error:`, err);
          }
        }
      });
    }
  }

  // Show disabled overlay immediately on disconnect
  let unsubStatus: (() => void) | undefined;
  if (opts.disabledOverlay) {
    unsubStatus = source.onStatus((status) => {
      if (status.state === "disconnected") {
        waiting = false;
        if (staleTimer) clearTimeout(staleTimer);
        setDisabled(true);
      }
    });
  }

  function setDisabled(disabled: boolean): void {
    if (!overlayEl) return;
    overlayEl.classList.toggle("panel-overlay--hidden", !disabled);
  }

  function setEditMode(editing: boolean): void {
    section.classList.toggle("panel--editing", editing);
    dragGrip.style.display = editing ? "" : "none";
    removeBtn.style.display = editing ? "" : "none";
    toggleBtn.style.display = editing ? "none" : "";
  }

  function destroy(): void {
    destroyed = true;
    watcher?.unobserve(section);
    onSight.delete(section);
    unsubFrame();
    if (unsubStatus) unsubStatus();
    if (staleTimer) clearTimeout(staleTimer);
    latestFrame = null;
    rafScheduled = false;
    section.remove();
  }

  return { element: section, content, header, setDisabled, setEditMode, destroy };
}
