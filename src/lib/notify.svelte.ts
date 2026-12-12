// The bell: a short history of what happened (installs, errors, milestones). Every toast lands
// here too, so a notice you missed while looking away can still be read. Kept in localStorage
// (text only, no buttons), newest first, at most 40.
export interface Note {
  id: number;
  text: string;
  tone: "ok" | "bad";
  /** ms since 1970 */
  time: number;
}

const KEY = "kubiq.notes";
const SEEN = "kubiq.notesSeen";

function load(): Note[] {
  try {
    const l = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(l) ? l.filter((n) => typeof n?.text === "string").slice(0, 40) : [];
  } catch {
    return [];
  }
}

export const notes = $state<{ list: Note[]; seen: number }>({ list: load(), seen: Number(localStorage.getItem(SEEN) ?? 0) });

export function addNote(text: string, tone: Note["tone"]) {
  notes.list.unshift({ id: Date.now() + Math.random(), text, tone, time: Date.now() });
  notes.list.length = Math.min(notes.list.length, 40);
  localStorage.setItem(KEY, JSON.stringify(notes.list));
}

/** Bell opened: everything up to now counts as read. */
export function markSeen() {
  notes.seen = Date.now();
  localStorage.setItem(SEEN, String(notes.seen));
}

export function clearNotes() {
  notes.list.length = 0;
  localStorage.setItem(KEY, "[]");
}

export const unread = () => notes.list.filter((n) => n.time > notes.seen).length;
