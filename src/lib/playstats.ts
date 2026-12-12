// Small helpers for play statistics: day keys in local time, the streak of days in a row,
// and milestones (hours of play) that get a quiet toast once when reached.
import type { Session } from "$lib/api";
import { t } from "$lib/i18n.svelte";

export const dayKey = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;

/** Days in a row with at least one session, counting back from today (or yesterday, so the
 *  streak doesn't drop to 0 in the morning before you played). */
export function streak(sessions: Session[]): number {
  const days = new Set(sessions.map((s) => dayKey(new Date(s.start * 1000))));
  const d = new Date();
  if (!days.has(dayKey(d))) d.setDate(d.getDate() - 1);
  let n = 0;
  while (days.has(dayKey(d))) {
    n++;
    d.setDate(d.getDate() - 1);
  }
  return n;
}

/** Hours that count as a milestone. */
export const MILESTONES = [1, 10, 25, 50, 100, 250, 500, 1000];

/** Highest milestone (in hours) reached by this many seconds, or 0. */
export const milestoneFor = (secs: number) => MILESTONES.filter((h) => secs >= h * 3600).pop() ?? 0;

/** "45 Min.", "3 Std. 20 Min.", "112 Std." (minutes dropped from 10 hours on). */
export function duration(secs: number): string {
  if (secs < 60) return t("{n} Sek.", { n: Math.round(secs) });
  const m = Math.round(secs / 60);
  if (m < 60) return t("{n} Min.", { n: m });
  const h = Math.floor(m / 60);
  return m % 60 && h < 10 ? t("{h} Std. {m} Min.", { h, m: m % 60 }) : t("{h} Std.", { h });
}
