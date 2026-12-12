<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // "Code einfügen": a share code from a friend (crosshair, own pack or skin) → preview → keep it.
  import { applyCrosshair, importSkinData, projectsInfo, type Favorite } from "$lib/api";
  import { decode, LETTER_KIND, type Shared } from "$lib/share";
  import { storePack, toggle } from "$lib/favorites.svelte";
  import { toast } from "$lib/toast.svelte";
  import CrosshairPreview from "./CrosshairPreview.svelte";
  import Icon from "./Icon.svelte";
  import ModIcon from "./ModIcon.svelte";
  import SkinPreview from "./SkinPreview.svelte";

  let { onClose, onDone }: { onClose: () => void; /** Which Manager tab shows the new thing. */ onDone: (tab: "packs" | "crosshair" | "skins") => void } = $props();

  let text = $state("");
  // autofocus doesn't fire in the webview for elements added later: focus by hand.
  let field = $state<HTMLTextAreaElement | null>(null);
  $effect(() => field?.focus());
  let item = $state<Shared | null>(null);
  let error = $state("");
  let items = $state<Favorite[]>([]); // pack contents with names + icons
  let busy = $state(false);

  // Read the code shortly after typing/pasting stops.
  $effect(() => {
    const t = text;
    item = null;
    error = "";
    items = [];
    if (!t.trim()) return;
    const timer = setTimeout(async () => {
      try {
        const it = await decode(t);
        if (it.t === "p") {
          const ids = it.i.map((x) => x.slice(2));
          const info = await projectsInfo(ids);
          items = it.i
            .map((x) => {
              const p = info.find((q) => q.id === x.slice(2));
              return p ? { kind: LETTER_KIND[x[0]], id: p.id, title: p.title, iconUrl: p.icon_url } : null;
            })
            .filter((f): f is NonNullable<typeof f> => !!f);
        }
        item = it;
      } catch (e) {
        error = e instanceof Error ? e.message : String(e);
      }
    }, 250);
    return () => clearTimeout(timer);
  });

  async function keep(use = false) {
    if (!item) return;
    busy = true;
    try {
      if (item.t === "x") {
        await toggle({ kind: "crosshair", id: "own-" + Date.now().toString(36), title: item.n, design: item.d });
        if (use) await applyCrosshair(item.d);
        toast(use ? t("„{n}“ gespeichert und im Kubiq Client aktiv.", { n: item.n }) : t("„{n}“ ist jetzt bei deinen Fadenkreuzen.", { n: item.n }));
        onDone("crosshair");
      } else if (item.t === "p") {
        const saved = await storePack({ id: "", name: item.n, items });
        if (!saved) return;
        toast(t("Pack „{name}“ gespeichert. Mit „Verwenden“ kommt es in eine Instanz.", { name: saved.name }));
        onDone("packs");
      } else {
        await importSkinData(item.d, item.n, item.v);
        toast(t("Skin „{n}“ ist jetzt in deiner Sammlung.", { n: item.n }));
        onDone("skins");
      }
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      busy = false;
    }
  }
  const KIND_SHORT: Record<string, string> = { mod: "Mod", resourcepack: "Ressourcenpaket", shader: "Shader" };
</script>

<div class="backdrop" role="presentation" onclick={(e) => { if (e.target === e.currentTarget) onClose(); }}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={t("Code einfügen")}>
    <div class="top">
      <div>
        <h2>{t("Code einfügen")}</h2>
        <span class="dim">{t("Fadenkreuz, Pack oder Skin von Freunden: Code hier rein, fertig.")}</span>
      </div>
      <button class="icon-btn" aria-label={t("Schließen")} onclick={onClose}><Icon name="close" size={18} /></button>
    </div>
    <textarea rows="3" spellcheck="false" placeholder={t("KUBIQ:…")} bind:value={text} bind:this={field}></textarea>
    {#if error}<p class="err">{error}</p>{/if}

    {#if item?.t === "x"}
      <div class="show">
        <CrosshairPreview design={item.d} size={120} />
        <div><span class="eyebrow">{t("Fadenkreuz")}</span><b>{item.n}</b></div>
      </div>
    {:else if item?.t === "s"}
      <div class="show">
        <SkinPreview image={"data:image/png;base64," + item.d} variant={item.v} size={130} />
        <div><span class="eyebrow">{t("Skin")}</span><b>{item.n}</b><span class="dim">{item.v === "slim" ? t("Schmale Arme") : t("Breite Arme")}</span></div>
      </div>
    {:else if item?.t === "p"}
      <div class="packshow">
        <div><span class="eyebrow">{t("Pack")}</span> <b>{item.n}</b> <span class="dim">{t("· {length} Einträge", { length: items.length })}</span></div>
        {#if item.g || item.l}<span class="dim">{t("Gemacht für {what}", { what: [item.l ? item.l[0].toUpperCase() + item.l.slice(1).replace("forge", "Forge") : "", item.g ?? ""].filter(Boolean).join(" ") })}</span>{/if}
        {#if items.length < item.i.length}<span class="dim">{t("{v} gibt es auf Modrinth nicht mehr.", { v: item.i.length - items.length })}</span>{/if}
        <ul>
          {#each items as f (f.kind + f.id)}
            <li><ModIcon url={f.iconUrl ?? null} title={f.title} size={24} /><span>{f.title}</span><i>{t(KIND_SHORT[f.kind])}</i></li>
          {/each}
        </ul>
      </div>
    {/if}

    <div class="actions">
      <button class="btn" onclick={onClose}>{t("Abbrechen")}</button>
      {#if item?.t === "x"}<button class="btn" disabled={busy} onclick={() => keep(true)}>{t("Speichern & verwenden")}</button>{/if}
      <button class="btn primary" disabled={!item || busy || (item.t === "p" && !items.length)} onclick={() => keep()}>
        <Icon name="check" size={16} /> {item?.t === "p" ? t("Als Pack speichern") : item?.t === "s" ? t("Zur Sammlung") : t("Speichern")}
      </button>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; background: oklch(0.1 0.01 295 / 0.55); }
  .dialog { width: min(560px, calc(100vw - 32px)); max-height: calc(100dvh - 48px); overflow-y: auto; display: flex; flex-direction: column; gap: var(--s4); padding: var(--s5); background: var(--bg-raised); border: 1px solid var(--border); border-radius: var(--radius-lg); box-shadow: var(--depth-pop); }
  .top { display: flex; justify-content: space-between; align-items: flex-start; }
  h2 { margin: 0 0 2px; font-size: 20px; }
  .dim { color: var(--text-dim); font-size: 13px; }
  textarea { resize: vertical; font-family: ui-monospace, monospace; font-size: 12px; word-break: break-all; }
  .err { margin: 0; font-size: 13px; color: var(--text-dim); }
  .show { display: flex; align-items: center; gap: var(--s4); padding: var(--s3); background: var(--bg-hover); border-radius: var(--radius); }
  .show > div { display: flex; flex-direction: column; gap: 2px; }
  .eyebrow { font-size: 12px; font-weight: 600; color: var(--text-faint); }
  .show b { font-size: 17px; }
  .packshow { display: flex; flex-direction: column; gap: var(--s2); padding: var(--s3); background: var(--bg-hover); border-radius: var(--radius); }
  ul { list-style: none; margin: 0; padding: 0; max-height: 240px; overflow-y: auto; display: flex; flex-direction: column; gap: 4px; }
  li { display: flex; align-items: center; gap: var(--s2); font-size: 13px; }
  li span { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  li i { font-style: normal; font-size: 11px; color: var(--text-faint); }
  .actions { display: flex; justify-content: flex-end; gap: var(--s2); }
</style>
