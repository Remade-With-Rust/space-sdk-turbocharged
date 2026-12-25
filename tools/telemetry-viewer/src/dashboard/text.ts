// SPDX-FileCopyrightText: Remade With Rust
//
// SPDX-License-Identifier: LicenseRef-StarCitizen-Developer-Terms

/** Like `el.textContent = text`, but keeps the text node, and does nothing when the text is already there. */
export function setText(el: Element, text: string): void {
  const node = el.firstChild;
  if (node !== null && node === el.lastChild && node.nodeType === Node.TEXT_NODE && text !== "") {
    if ((node as Text).data !== text) (node as Text).data = text;
  } else if (node !== null || text !== "") {
    el.textContent = text;
  }
}
