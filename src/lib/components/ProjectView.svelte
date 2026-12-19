<script lang="ts">
  import { t, locale } from "$lib/i18n.svelte";
  // Detail page for one mod or modpack, like on Modrinth/CurseForge: pictures, long description,
  // versions, links and team. Opened by clicking a card in "Entdecken".
  // The install button is passed in by the parent (mods go into an instance, modpacks become one).
  import type { Snippet } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { formatCount, projectPage, projectVersions, type ProjectPage, type VersionInfo } from "$lib/api";
  import { renderMarkdown } from "$lib/markdown";
  import Icon from "./Icon.svelte";
  import ModIcon from "./ModIcon.svelte";

  let { id, onBack, action, versionAction }: {
    id: string;
    onBack: () => void;
    /** Main button(s) in the header (install …). */
    action?: Snippet<[ProjectPage]>;
    /** Optional button per row in the version list (modpacks: install this exact version). */
    versionAction?: Snippet<[VersionInfo]>;
  } = $props();

  let p = $state<ProjectPage | null>(null);
  let versions = $state<VersionInfo[] | null>(null);
  let error = $state("");
  type Tab = "about" | "gallery" | "versions";
  let tab = $state<Tab>("about");
  let lightbox = $state<number | null>(null); // index into p.gallery

  $effect(() => {
    const pid = id;
    p = null;
    versions = null;
    tab = "about";
    projectPage(pid).then((x) => (p = x)).catch((e) => (error = String(e)));
    projectVersions(pid).then((v) => (versions = v)).catch(() => (versions = []));
  });

  const html = $derived(p ? renderMarkdown(p.body) : "");
  const date = (s: string) => new Date(s).toLocaleDateString(locale(), { day: "numeric", month: "short", year: "numeric" });
  const SIDE: Record<string, string> = { required: "Nötig", optional: "Optional", unsupported: "Nicht nötig", unknown: "Unbekannt" };
  const TYPE: Record<string, string> = { release: "Release", beta: "Beta", alpha: "Alpha" };
  const LOADER_TAGS = new Set(["fabric", "forge", "neoforge", "quilt", "liteloader", "modloader", "rift"]);

  /** "1.20.1, 1.20.2, …, 1.21.4" – long lists shortened to first + last few. */
  function shortList(list: string[]) {
    const releases = list.filter((v) => /^\d+\.\d+(\.\d+)?$/.test(v));
    const l = releases.length ? releases : list;
    return l.length > 6 ? `${l.slice(0, 2).join(", ")} … ${l.slice(-3).join(", ")}` : l.join(", ");
  }

  // Links in the description open in the normal browser, never inside Kubiq.
  function clickDescription(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute("href") ?? "";
    if (/^https?:\/\//.test(href)) openUrl(href);
  }

  function key(e: KeyboardEvent) {
    const i = lightbox;
    if (i === null || !p) return;
    const n = p.gallery.length;
    if (e.key === "Escape") lightbox = null;
    else if (e.key === "ArrowRight") lightbox = (i + 1) % n;
    else if (e.key === "ArrowLeft") lightbox = (i - 1 + n) % n;
  }

  const links = $derived(
    p
      ? [
          { label: t("Auf Modrinth"), url: `https://modrinth.com/${p.project_type}/${p.slug}` },
          { label: "Quellcode", url: p.source_url },
          { label: t("Fehler melden"), url: p.issues_url },
          { label: "Wiki", url: p.wiki_url },
          { label: "Discord", url: p.discord_url },
          ...p.donation_urls.map((d) => ({ label: t("Spenden ({platform})", { platform: d.platform }), url: d.url })),
        ].filter((l): l is { label: string; url: string } => !!l.url && /^https?:\/\//.test(l.url))
      : [],
  );
</script>

<svelte:window onkeydown={key} />

<button class="back" onclick={onBack}><Icon name="back" size={16} /> {t("Zurück zur Suche")}</button>

{#if error}
  <div class="err">{error}</div>
{:else if !p}
  <p class="dim">{t("Lade …")}</p>
{:else}
  <!-- Banner: featured screenshot if there is one, otherwise a flat tint of the project color. -->
  {@const cover = p.gallery.find((g) => g.featured) ?? p.gallery[0]}
  <div class="pbanner" style="background-color: {p.color == null ? 'var(--bg-card)' : `color-mix(in srgb, #${p.color.toString(16).padStart(6, '0')} 55%, var(--mix-base))`}">
    {#if cover}<img src={cover.raw_url ?? cover.url} alt="" />{/if}
  </div>
  <header>
    <span class="picon"><ModIcon url={p.icon_url} title={p.title} size={96} /></span>
    <div class="titles">
      <h1>{p.title}</h1>
      <p class="desc">{p.description}</p>
      <div class="stats">
        <span><Icon name="download" size={14} /> {t("{v} Downloads", { v: formatCount(p.downloads) })}</span>
        <span>{t("{v} Follower", { v: formatCount(p.followers) })}</span>
        <span>{t("Aktualisiert {v}", { v: date(p.updated) })}</span>
        {#if p.team.length}<span>{t("von {v}", { v: p.team.slice(0, 3).join(", ") })}</span>{/if}
      </div>
      <div class="tags">
        {#each p.categories.filter((c) => !LOADER_TAGS.has(c)) as c (c)}<span class="tag">{c}</span>{/each}
      </div>
    </div>
    <div class="action">{@render action?.(p)}</div>
  </header>

  <!-- First pictures right away, like on the website. Click = big view. -->
  {#if p.gallery.length}
    <div class="strip">
      {#each p.gallery.slice(0, 4) as g, i (g.url)}
        <button class="shot" onclick={() => (lightbox = i)} title={g.title ?? ""}><img src={g.url} alt={g.title ?? ""} loading="lazy" /></button>
      {/each}
      {#if p.gallery.length > 4}
        <button class="shot more" onclick={() => (tab = "gallery")}>{t("+{v} Bilder", { v: p.gallery.length - 4 })}</button>
      {/if}
    </div>
  {/if}

  <nav class="tabs">
    <button class="tab" class:on={tab === "about"} onclick={() => (tab = "about")}>{t("Beschreibung")}</button>
    {#if p.gallery.length}<button class="tab" class:on={tab === "gallery"} onclick={() => (tab = "gallery")}>{t("Galerie")} <span>{p.gallery.length}</span></button>{/if}
    <button class="tab" class:on={tab === "versions"} onclick={() => (tab = "versions")}>{t("Versionen")} {#if versions}<span>{versions.length}{versions.length === 60 ? "+" : ""}</span>{/if}</button>
  </nav>

  <div class="layout">
    <div class="main">
      {#if tab === "about"}
        <!-- Sanitized HTML from renderMarkdown (no scripts, no iframes). -->
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <article class="md" onclick={clickDescription}>{@html html}</article>
      {:else if tab === "gallery"}
        <div class="gallery">
          {#each p.gallery as g, i (g.url)}
            <button class="gal" onclick={() => (lightbox = i)}>
              <img src={g.url} alt={g.title ?? ""} loading="lazy" />
              {#if g.title}<span class="cap">{g.title}</span>{/if}
            </button>
          {/each}
        </div>
      {:else}
        {#if !versions}
          <p class="dim">{t("Lade Versionen …")}</p>
        {:else}
          <div class="versions">
            {#each versions as v (v.id)}
              <div class="ver">
                <div class="vinfo">
                  <b>{v.name || v.version_number}</b>
                  <span class="dim small">{t("{version_number} · {v} · Minecraft {v2}", { version_number: v.version_number, v: v.loaders.join(", "), v2: shortList(v.game_versions) })}</span>
                </div>
                <span class="pill {v.version_type}">{t(TYPE[v.version_type] ?? v.version_type)}</span>
                <span class="dim small nowrap">{date(v.date_published)}</span>
                <span class="dim small nowrap"><Icon name="download" size={12} /> {formatCount(v.downloads)}</span>
                {@render versionAction?.(v)}
              </div>
            {/each}
          </div>
        {/if}
      {/if}
    </div>

    <aside class="side">
      <section>
        <h3>{t("Infos")}</h3>
        <dl>
          {#if p.loaders.length}<dt>{t("Loader")}</dt><dd>{p.loaders.join(", ")}</dd>{/if}
          {#if p.game_versions.length}<dt>{t("Minecraft")}</dt><dd>{shortList(p.game_versions)}</dd>{/if}
          {#if p.client_side}<dt>{t("Im Spiel")}</dt><dd>{t(SIDE[p.client_side] ?? p.client_side)}</dd>{/if}
          {#if p.server_side}<dt>{t("Auf Server")}</dt><dd>{t(SIDE[p.server_side] ?? p.server_side)}</dd>{/if}
          {#if p.license}<dt>{t("Lizenz")}</dt><dd>{p.license.name || p.license.id}</dd>{/if}
          <dt>{t("Seit")}</dt><dd>{date(p.published)}</dd>
        </dl>
      </section>
      {#if links.length}
        <section>
          <h3>{t("Links")}</h3>
          {#each links as l (l.url)}
            <button class="link" onclick={() => openUrl(l.url)}><Icon name="share" size={14} /> {l.label}</button>
          {/each}
        </section>
      {/if}
      {#if p.team.length}
        <section>
          <h3>{t("Team")}</h3>
          <div class="team">{#each p.team as member (member)}<span class="tag">{member}</span>{/each}</div>
        </section>
      {/if}
    </aside>
  </div>

  {#if lightbox !== null && p.gallery[lightbox]}
    {@const g = p.gallery[lightbox]}
    <div class="lightbox">
      <button class="lb-bg" aria-label={t("Schließen")} onclick={() => (lightbox = null)}></button>
      <figure>
        <img src={g.raw_url ?? g.url} alt={g.title ?? ""} />
        {#if g.title || g.description}<figcaption><b>{g.title ?? ""}</b> {g.description ?? ""}</figcaption>{/if}
      </figure>
      {#if p.gallery.length > 1}
        <button class="nav prev" aria-label={t("Vorheriges Bild")} onclick={() => p && lightbox !== null && (lightbox = (lightbox - 1 + p.gallery.length) % p.gallery.length)}><Icon name="back" size={22} /></button>
        <button class="nav next" aria-label={t("Nächstes Bild")} onclick={() => p && lightbox !== null && (lightbox = (lightbox + 1) % p.gallery.length)}><Icon name="back" size={22} /></button>
      {/if}
      <button class="close icon-btn" aria-label={t("Schließen")} onclick={() => (lightbox = null)}><Icon name="close" /></button>
      <span class="count">{lightbox + 1} / {p.gallery.length}</span>
    </div>
  {/if}
{/if}

<style>
  .back { display: inline-flex; align-items: center; gap: var(--s1); color: var(--text-dim); font-weight: 600; padding: 0; margin-bottom: var(--s4); }
  .back:hover { color: var(--text); }
  .err { background: var(--danger-tint); color: var(--danger-text); padding: var(--s3) var(--s4); border-radius: var(--radius); }
  .dim { color: var(--text-dim); }
  .small { font-size: 12px; }
  .nowrap { white-space: nowrap; display: inline-flex; align-items: center; gap: 3px; }

  .pbanner { height: 180px; border-radius: var(--radius); overflow: hidden; border: 1px solid var(--border); }
  .pbanner img { width: 100%; height: 100%; object-fit: cover; display: block; }
  /* Icon overlaps the banner edge, with a ring in the page color. */
  .picon { margin-top: -48px; margin-left: var(--s5); border-radius: 22px; background: var(--bg); box-shadow: 0 0 0 5px var(--bg); line-height: 0; flex-shrink: 0; }
  header { display: flex; gap: var(--s5); align-items: flex-start; margin-bottom: var(--s5); }
  header .titles { padding-top: var(--s3); }
  .titles { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: var(--s2); }
  h1 { margin: 0; font-size: 30px; line-height: 1.15; font-weight: 800; letter-spacing: -0.03em; }
  .desc { margin: 0; color: var(--text-dim); font-size: 15px; }
  .stats { display: flex; flex-wrap: wrap; gap: var(--s4); color: var(--text-faint); font-size: 13px; }
  .stats span { display: inline-flex; align-items: center; gap: var(--s1); }
  .tags, .team { display: flex; gap: 6px; flex-wrap: wrap; }
  .tag { background: var(--bg-hover); padding: 2px var(--s2); border-radius: var(--radius-sm); color: var(--text-dim); font-size: 12px; }
  .action { flex-shrink: 0; display: flex; flex-direction: column; gap: var(--s2); align-items: flex-end; }

  .strip { display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: var(--s3); margin-bottom: var(--s5); }
  .shot { padding: 0; border-radius: var(--radius); overflow: hidden; aspect-ratio: 16 / 9; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); cursor: zoom-in; }
  .shot img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .shot:hover { border-color: var(--accent); }
  .shot.more { cursor: pointer; color: var(--text-dim); font-weight: 600; }

  .tabs { display: flex; gap: var(--s1); margin-bottom: var(--s5); border-bottom: 1px solid var(--border); }
  .tab { padding: var(--s2) var(--s3) var(--s3); color: var(--text-dim); font-weight: 600; border-bottom: 2px solid transparent; margin-bottom: -1px; }
  .tab:hover { color: var(--text); }
  .tab.on { color: var(--text); border-bottom-color: var(--accent); }
  .tab span { color: var(--text-faint); font-weight: 500; margin-left: 2px; }

  .layout { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: var(--s5); align-items: start; }
  @media (max-width: 1000px) { .layout { grid-template-columns: 1fr; } }

  .side { display: flex; flex-direction: column; gap: var(--s4); position: sticky; top: var(--s4); }
  .side section { background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s4); display: flex; flex-direction: column; gap: var(--s2); }
  h3 { margin: 0 0 var(--s1); font-size: 13px; color: var(--text-dim); }
  dl { display: grid; grid-template-columns: auto 1fr; gap: var(--s1) var(--s3); margin: 0; font-size: 13px; }
  dt { color: var(--text-faint); }
  dd { margin: 0; overflow-wrap: anywhere; }
  .link { display: flex; align-items: center; gap: var(--s2); padding: var(--s1) var(--s2); border-radius: var(--radius-sm); color: var(--text-dim); text-align: left; font-size: 13px; }
  .link:hover { background: var(--bg-hover); color: var(--text); }

  /* Description from Modrinth: readable width, images fit, calm headings. */
  .md { line-height: 1.65; color: var(--text); overflow-wrap: anywhere; }
  .md :global(h1), .md :global(h2), .md :global(h3) { font-size: 17px; margin: var(--s5) 0 var(--s2); }
  .md :global(h1:first-child), .md :global(h2:first-child), .md :global(h3:first-child) { margin-top: 0; }
  .md :global(p) { margin: 0 0 var(--s3); color: var(--text-dim); }
  .md :global(img) { max-width: 100%; height: auto; border-radius: var(--radius-sm); }
  .md :global(a) { color: var(--accent-soft); }
  .md :global(ul), .md :global(ol) { color: var(--text-dim); padding-left: 22px; }
  .md :global(code) { background: var(--bg-hover); padding: 1px 5px; border-radius: 4px; font-size: 13px; }
  .md :global(pre) { background: var(--bg-card); box-shadow: var(--depth); padding: var(--s3); border-radius: var(--radius-sm); overflow-x: auto; }
  .md :global(blockquote) { border-left: 3px solid var(--accent); margin: 0 0 var(--s3); padding-left: var(--s3); color: var(--text-dim); }
  .md :global(table) { border-collapse: collapse; margin-bottom: var(--s3); }
  .md :global(td), .md :global(th) { border: 1px solid var(--border); padding: var(--s1) var(--s2); }
  .md :global(hr) { border: none; border-top: 1px solid var(--border); margin: var(--s4) 0; }

  .gallery { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: var(--s3); }
  .gal { position: relative; padding: 0; border-radius: var(--radius); overflow: hidden; aspect-ratio: 16 / 9; border: 1px solid var(--border); cursor: zoom-in; background: var(--bg-card); box-shadow: var(--depth); }
  .gal img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .gal:hover { border-color: var(--accent); }
  .cap { position: absolute; left: 0; right: 0; bottom: 0; padding: var(--s2) var(--s3); background: rgb(0 0 0 / 0.65); font-size: 12px; text-align: left; }

  .versions { display: flex; flex-direction: column; gap: var(--s1); }
  .ver { display: flex; align-items: center; gap: var(--s3); background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s2) var(--s3); }
  .vinfo { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .vinfo span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pill { font-size: 11px; font-weight: 700; padding: 1px var(--s2); border-radius: 999px; background: var(--bg-hover); color: var(--text-dim); }
  .pill.release { background: var(--accent-tint); color: var(--accent-soft); }

  /* Big picture view: dark backdrop, arrows, Esc/arrow keys. */
  .lightbox { position: fixed; inset: 36px 0 0 0; z-index: 70; display: grid; place-items: center; }
  .lb-bg { position: absolute; inset: 0; background: rgb(0 0 0 / 0.88); cursor: zoom-out; }
  figure { position: relative; margin: 0; max-width: 88vw; max-height: 82dvh; display: flex; flex-direction: column; gap: var(--s2); pointer-events: none; }
  figure img { max-width: 88vw; max-height: 76dvh; object-fit: contain; border-radius: var(--radius-sm); }
  figcaption { color: var(--text-dim); font-size: 13px; text-align: center; }
  figcaption b { color: var(--text); }
  .nav { position: absolute; top: 50%; translate: 0 -50%; width: 48px; height: 48px; border-radius: 50%; background: rgb(255 255 255 / 0.1); color: #fff; display: grid; place-items: center; }
  .nav:hover { background: rgb(255 255 255 / 0.2); }
  .prev { left: var(--s5); }
  .next { right: var(--s5); }
  .next :global(svg) { rotate: 180deg; }
  .close { position: absolute; top: var(--s4); right: var(--s4); color: #fff; }
  .count { position: absolute; bottom: var(--s4); color: var(--text-dim); font-size: 13px; }
</style>
