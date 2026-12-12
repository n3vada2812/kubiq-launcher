// How many mod updates each instance has, for the hint on the library tiles.
// Asked quietly in the background, one instance after another (Modrinth doesn't like floods),
// at most once every 6 hours per instance. No internet = simply no hints.
import { checkUpdates, type Instance } from "$lib/api";

export const updateCounts = $state<Record<string, number>>({});
const checkedAt = new Map<string, number>();
const SIX_HOURS = 6 * 60 * 60 * 1000;
let running = false;

export async function refreshUpdateCounts(instances: Instance[]) {
  if (running) return;
  running = true;
  try {
    for (const i of instances) {
      if (i.loader === "vanilla" || i.managed) continue;
      if (Date.now() - (checkedAt.get(i.id) ?? 0) < SIX_HOURS) continue;
      checkedAt.set(i.id, Date.now());
      try {
        updateCounts[i.id] = (await checkUpdates(i.id)).length;
      } catch {
        // offline or Modrinth down: no hint
      }
    }
  } finally {
    running = false;
  }
}

/** The instance page found (or installed) updates itself: keep the tile in step. */
export function setUpdateCount(id: string, n: number) {
  updateCounts[id] = n;
  checkedAt.set(id, Date.now());
}
