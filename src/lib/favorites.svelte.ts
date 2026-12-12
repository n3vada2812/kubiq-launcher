// Favorites shared by Entdecken (the star on each card) and the Manager page.
// Loaded once; every toggle goes through Rust (favorites.json) and updates this list.
import { listFavorites, toggleFavorite, type Favorite, type FavoriteKind } from "$lib/api";
import { toast } from "$lib/toast.svelte";

export const favorites = $state<{ list: Favorite[]; loaded: boolean }>({ list: [], loaded: false });

export function loadFavorites() {
  if (favorites.loaded) return;
  favorites.loaded = true;
  listFavorites()
    .then((l) => (favorites.list = l))
    .catch(() => (favorites.loaded = false));
}

export function isFavorite(kind: FavoriteKind, id: string) {
  return favorites.list.some((f) => f.kind === kind && f.id === id);
}

export async function toggle(fav: Favorite) {
  try {
    const now = await toggleFavorite(fav);
    favorites.list = now ? [fav, ...favorites.list] : favorites.list.filter((f) => !(f.kind === fav.kind && f.id === fav.id));
  } catch (e) {
    toast(String(e), "bad");
  }
}

// ───── Own packs ("Meine Packs"): named lists of favorite mods / resource packs / shaders ─────
import { deleteCollection, listCollections, saveCollection, type Collection } from "$lib/api";

export const packs = $state<{ list: Collection[]; loaded: boolean }>({ list: [], loaded: false });

export function loadPacks() {
  if (packs.loaded) return;
  packs.loaded = true;
  listCollections()
    .then((l) => (packs.list = l))
    .catch(() => (packs.loaded = false));
}

/** Creates (id "") or updates a pack; keeps the local list in step. */
export async function storePack(p: Collection): Promise<Collection | null> {
  try {
    const saved = await saveCollection(p);
    const i = packs.list.findIndex((x) => x.id === saved.id);
    if (i >= 0) packs.list[i] = saved;
    else packs.list = [saved, ...packs.list];
    return saved;
  } catch (e) {
    toast(String(e), "bad");
    return null;
  }
}

export async function removePack(id: string) {
  try {
    await deleteCollection(id);
    packs.list = packs.list.filter((p) => p.id !== id);
  } catch (e) {
    toast(String(e), "bad");
  }
}
