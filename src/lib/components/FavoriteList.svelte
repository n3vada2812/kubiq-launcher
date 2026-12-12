<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // List of favorites with checkboxes: install one or many into an instance, or save the chosen
  // ones as an own pack. Used by the Manager (all kinds, grouped) and by Entdecken's
  // "Meine Mods / Meine Shader …" view (one kind, target instance already chosen there).
  import type { ContentKind, Favorite, FavoriteKind, Instance } from "$lib/api";
  import { canTake, installMany, installOne, KIND_TEXT, summary } from "$lib/content";
  import { favorites, loadFavorites, loadPacks, packs, storePack } from "$lib/favorites.svelte";
  import { toast } from "$lib/toast.svelte";
  import { copyCode, KIND_LETTER } from "$lib/share";
  import AddModDialog from "./AddModDialog.svelte";
  import EmptyState from "./EmptyState.svelte";
  import FavStar from "./FavStar.svelte";
  import Icon from "./Icon.svelte";
  import ModIcon from "./ModIcon.svelte";

  let {
    kinds,
    instances,
    target = null,
    grouped = false,
    emptyText,
    onModpack,
    modpackBusy = null,
  }: {
    kinds: FavoriteKind[];
    instances: Instance[];
    /** Fixed target (Entdecken with a chosen instance); otherwise a select in the toolbar. */
    target?: Instance | null;
    grouped?: boolean;
    emptyText: string;
    /** Modpacks become a new instance: the page that shows the list does that. */
    onModpack?: (f: Favorite) => void;
    modpackBusy?: string | null;
  } = $props();

  loadFavorites();
  loadPacks();

  const TITLES: Partial<Record<FavoriteKind, string>> = { modpack: "Modpacks", mod: "Mods", resourcepack: "Ressourcenpakete", shader: "Shader" };
  const key = (f: Favorite) => `${f.kind}:${f.id}`;
  const items = $derived(favorites.list.filter((f) => kinds.includes(f.kind)));
  const content = $derived(items.filter((f) => f.kind !== "modpack"));

  // ───── Selection ─────
  let chosen = $state(new Set<string>());
  const picked = $derived(content.filter((f) => chosen.has(key(f))));
  function flip(f: Favorite) {
    const next = new Set(chosen);
    if (next.has(key(f))) next.delete(key(f));
    else next.add(key(f));
    chosen = next;
  }
  const allOn = $derived(content.length > 0 && picked.length === content.length);
  function flipAll() {
    chosen = allOn ? new Set() : new Set(content.map(key));
  }

  // ───── Target ─────
  let targetId = $state("");
  const into = $derived(target ?? instances.find((i) => i.id === targetId) ?? null);
  // Remembers what went in during this visit, so the button can say so.
  let done = $state(new Set<string>());
  let busy = $state<string | null>(null); // key of the single item, or "many"
  let progress = $state("");

  async function one(f: Favorite) {
    if (!into) {
      adding = f;
      return;
    }
    busy = key(f);
    try {
      const deps = await installOne(into, f.kind as ContentKind, f.id);
      done = new Set([...done, key(f)]);
      toast(t("{title} ist jetzt in „{name}“.", { title: f.title, name: into.name }) + (deps.length ? t(" Automatisch dazu: {list}.", { list: deps.join(", ") }) : "") + (f.kind !== "mod" ? " " + t(KIND_TEXT[f.kind as ContentKind].enable) : ""));
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      busy = null;
    }
  }

  async function many() {
    if (!into || !picked.length) return;
    busy = "many";
    try {
      const r = await installMany(into, picked, (n, total, title) => (progress = title ? `${n + 1}/${total}: ${title}` : ""));
      done = new Set([...done, ...picked.filter((f) => r.ok.includes(f.title)).map(key)]);
      toast(summary(into.name, r), r.failed.length ? "bad" : "ok");
      chosen = new Set();
    } finally {
      busy = null;
      progress = "";
    }
  }

  // ───── Save as own pack ─────
  let packMenu = $state(false);
  let newName = $state("");
  // autofocus doesn't fire for elements added later in the webview: focus by hand when it opens.
  let nameInput = $state<HTMLInputElement | null>(null);
  $effect(() => {
    if (packMenu && nameInput) nameInput.focus();
  });
  async function toPack(id: string | null) {
    const base = id ? packs.list.find((p) => p.id === id) : null;
    const name = base?.name ?? newName.trim();
    if (!name) return;
    const merged = [...(base?.items ?? [])];
    for (const f of picked) if (!merged.some((m) => key(m) === key(f))) merged.push({ kind: f.kind, id: f.id, title: f.title, iconUrl: f.iconUrl ?? null, author: f.author ?? null });
    const saved = await storePack({ id: base?.id ?? "", name, items: merged });
    if (saved) {
      toast(t("{length} {v} im Pack „{name}“. Zu finden im Manager.", { length: picked.length, v: picked.length === 1 ? t("Eintrag") : t("Einträge"), name: saved.name }));
      packMenu = false;
      newName = "";
      chosen = new Set();
    }
  }

  /** The chosen ones as a pack code, for friends (they get it via Manager → Code einfügen). */
  async function shareChosen() {
    try {
      const code = await copyCode({ t: "p", n: t("Meine Auswahl"), i: picked.map((f) => `${KIND_LETTER[f.kind as ContentKind]}:${f.id}`) });
      toast(t("Code für {length} {v} kopiert ({length2} Zeichen). Freunde fügen ihn im Manager ein.", { length: picked.length, v: picked.length === 1 ? t("Eintrag") : t("Einträge"), length2: code.length }));
    } catch (e) {
      toast(String(e), "bad");
    }
  }

  let adding = $state<Favorite | null>(null);
  const groups = $derived(grouped ? kinds.filter((k) => items.some((f) => f.kind === k)) : [null]);
</script>

{#if items.length === 0}
  <EmptyState kind="search" title={t("Noch nichts gemerkt")} text={emptyText} />
{:else}
  {#if content.length}
    <div class="bar">
      <label class="all">
        <input type="checkbox" checked={allOn} indeterminate={picked.length > 0 && !allOn} onchange={flipAll} />
        {picked.length ? t("{length} ausgewählt", { length: picked.length }) : t("Alle auswählen")}
      </label>
      <div class="grow"></div>
      {#if !target}
        <select bind:value={targetId} aria-label={t("Ziel-Instanz")}>
          <option value="">{t("Instanz wählen …")}</option>
          {#each instances as i (i.id)}<option value={i.id}>{i.name}</option>{/each}
        </select>
      {/if}
      <button class="icon-btn" disabled={!picked.length} title={t("Auswahl als Code teilen")} aria-label={t("Auswahl teilen")} onclick={shareChosen}><Icon name="share" size={16} /></button>
      <div class="packwrap">
        <button class="btn small" disabled={!picked.length} onclick={() => (packMenu = !packMenu)}><Icon name="library" size={14} /> {t("Als Pack speichern")}</button>
        {#if packMenu}
          <button class="menu-backdrop" aria-label={t("Schließen")} onclick={() => (packMenu = false)}></button>
          <div class="packmenu">
            <form class="newpack" onsubmit={(e) => { e.preventDefault(); toPack(null); }}>
              <input placeholder={t("Name für neues Pack")} maxlength="60" bind:value={newName} bind:this={nameInput} />
              <button class="btn small primary" disabled={!newName.trim()}>{t("Anlegen")}</button>
            </form>
            {#if packs.list.length}
              <span class="mhint">{t("Oder zu einem Pack dazu:")}</span>
              {#each packs.list as p (p.id)}
                <button class="m-item" onclick={() => toPack(p.id)}><b>{p.name}</b><span>{p.items.length}</span></button>
              {/each}
            {/if}
          </div>
        {/if}
      </div>
      <button class="btn small primary" disabled={!picked.length || !into || busy !== null} title={into ? "" : t("Erst eine Instanz wählen")} onclick={many}>
        {#if busy === "many"}{progress || t("Installiere …")}{:else}<Icon name="download" size={14} /> {picked.length ? t("{length} installieren", { length: picked.length }) : t("Installieren")}{/if}
      </button>
    </div>
    {#if into && !target}<p class="into">{t("Ziel:")} <b>{into.name}</b> {t("· Mods passend zu {gameVersion}, {loader}", { gameVersion: into.gameVersion, loader: into.loader })}</p>{/if}
  {/if}

  {#each groups as g (g ?? "all")}
    {@const list = g ? items.filter((f) => f.kind === g) : items}
    <section>
      {#if g}<h2>{t(TITLES[g] ?? "")} <span>{list.length}</span></h2>{/if}
      <div class="favs">
        {#each list as f (key(f))}
          {@const isContent = f.kind !== "modpack"}
          {@const no = isContent && into && !canTake(into, f.kind as ContentKind)}
          <div class="fav" class:sel={chosen.has(key(f))}>
            {#if isContent}
              <input type="checkbox" aria-label={t("{title} auswählen", { title: f.title })} checked={chosen.has(key(f))} onchange={() => flip(f)} />
            {/if}
            <ModIcon url={f.iconUrl ?? null} title={f.title} size={40} />
            <div class="ftext">
              <b>{f.title}</b>
              {#if f.author}<span>{t("von {author}", { author: f.author })}</span>{/if}
            </div>
            <FavStar fav={f} />
            {#if !isContent}
              <button class="btn small primary" disabled={modpackBusy !== null} onclick={() => onModpack?.(f)}>
                {modpackBusy === f.id ? t("Installiere …") : t("Als Instanz")}
              </button>
            {:else if done.has(key(f))}
              <span class="ok"><Icon name="check" size={14} /> {t("Drin")}</span>
            {:else}
              <button class="btn small" class:primary={!no} disabled={busy !== null || !!no} title={no ? t("Diese Instanz hat keinen Mod-Loader") : ""} onclick={() => one(f)}>
                {#if busy === key(f)}{t("Installiere …")}{:else if into}<Icon name="download" size={14} /> {t("Installieren")}{:else}<Icon name="plus" size={14} /> {t("Hinzufügen")}{/if}
              </button>
            {/if}
          </div>
        {/each}
      </div>
    </section>
  {/each}
{/if}

{#if adding}
  <AddModDialog
    project={{ id: adding.id, title: adding.title, iconUrl: adding.iconUrl ?? null }}
    kind={adding.kind as ContentKind}
    instances={instances.filter((i) => adding && canTake(i, adding.kind as ContentKind))}
    onClose={() => (adding = null)}
  />
{/if}

<style>
  .bar { display: flex; align-items: center; gap: var(--s2); flex-wrap: wrap; margin-bottom: var(--s3); padding: 8px 8px 8px 14px; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); }
  .all { display: flex; align-items: center; gap: var(--s2); font-size: 13px; font-weight: 600; color: var(--text-dim); cursor: pointer; }
  .grow { flex: 1; }
  .bar select { height: 32px; padding-top: 0; padding-bottom: 0; font-size: 13px; }
  .into { margin: 0 0 var(--s4) 4px; font-size: 12px; color: var(--text-faint); }
  .into b { color: var(--text-dim); }
  .packwrap { position: relative; }
  .menu-backdrop { position: fixed; inset: 0; z-index: 20; cursor: default; }
  .packmenu { position: absolute; right: 0; top: calc(100% + 6px); z-index: 21; width: 300px; padding: 8px; display: flex; flex-direction: column; gap: 2px; background: var(--bg-raised); border: 1px solid var(--border); border-radius: 14px; box-shadow: var(--depth-pop); }
  .newpack { display: flex; gap: 6px; margin-bottom: 4px; }
  .newpack input { flex: 1; min-width: 0; height: 32px; font-size: 13px; }
  .mhint { font-size: 12px; color: var(--text-faint); padding: 6px 6px 2px; }
  .m-item { display: flex; justify-content: space-between; padding: 8px; border-radius: 6px; font-size: 13px; text-align: left; }
  .m-item:hover { background: var(--bg-hover); }
  .m-item span { color: var(--text-faint); }

  section { margin-bottom: var(--s5); }
  h2 { margin: 0 0 var(--s3); font-size: 13px; font-weight: 600; color: var(--text-faint); text-transform: uppercase; letter-spacing: 0.05em; }
  h2 span { font-weight: 500; margin-left: 4px; }
  .favs { display: grid; grid-template-columns: repeat(auto-fill, minmax(320px, 1fr)); gap: var(--s3); }
  .fav { display: flex; align-items: center; gap: var(--s3); padding: 10px 12px; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); }
  .fav.sel { border-color: var(--accent); }
  .ftext { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .ftext b { font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ftext span { font-size: 12px; color: var(--text-dim); }
  .ok { display: inline-flex; align-items: center; gap: 4px; font-size: 12px; font-weight: 600; color: var(--accent-soft); padding: 0 8px; }
  input[type="checkbox"] { accent-color: var(--accent); width: 16px; height: 16px; flex: none; }
</style>
