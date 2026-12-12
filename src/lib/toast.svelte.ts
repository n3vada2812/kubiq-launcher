// Small notices in the bottom-right corner ("Installiert", "Gespeichert", errors).
// One place for all of them, instead of every page showing its own box somewhere else.

export interface Toast {
  id: number;
  text: string;
  tone: "ok" | "bad";
  /** Optional button, e.g. "Öffnen" after a modpack was installed. */
  action?: { label: string; run: () => void };
}

import { addNote } from "./notify.svelte";

export const toasts = $state<Toast[]>([]);
let nextId = 1;
// Running close timers, so hovering a notice can stop its timer (you're about to click it).
const timers = new Map<number, ReturnType<typeof setTimeout>>();

/** How long a notice stays: good news 5 s, errors and notices with a button 10 s. */
function lifetime(t: Toast) {
  return t.tone === "bad" || t.action ? 10_000 : 5_000;
}

/** Shows a notice. It closes by itself (see `lifetime`), or with its × button. */
export function toast(text: string, tone: Toast["tone"] = "ok", action?: Toast["action"]) {
  const t: Toast = { id: nextId++, text, tone, action };
  toasts.push(t);
  addNote(text, tone); // the bell keeps it after the notice is gone
  if (toasts.length > 4) dismiss(toasts[0].id); // never a wall of notices
  resume(t.id);
}

export function dismiss(id: number) {
  clearTimeout(timers.get(id));
  timers.delete(id);
  const i = toasts.findIndex((t) => t.id === id);
  if (i >= 0) toasts.splice(i, 1);
}

/** Mouse is on the notice: keep it open. */
export function hold(id: number) {
  clearTimeout(timers.get(id));
  timers.delete(id);
}

/** Mouse left (or new notice): start the close timer again. */
export function resume(id: number) {
  const t = toasts.find((x) => x.id === id);
  if (!t) return;
  clearTimeout(timers.get(id));
  timers.set(id, setTimeout(() => dismiss(id), lifetime(t)));
}
