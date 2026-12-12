// Own instance cover pictures, cached so the library doesn't read them from disk on every refresh.
import { getInstanceCover } from "$lib/api";

const cache = new Map<string, Promise<string | null>>();

/** Data URL of the instance's own cover, or null (then the block island is shown). */
export function loadCover(id: string): Promise<string | null> {
  let p = cache.get(id);
  if (!p) {
    p = getInstanceCover(id).catch(() => null);
    cache.set(id, p);
  }
  return p;
}

/** Call after the cover was changed or removed. */
export function forgetCover(id: string) {
  cache.delete(id);
}
