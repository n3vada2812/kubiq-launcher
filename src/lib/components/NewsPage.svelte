<script lang="ts">
  // News page: posts from the Kubiq team (written on the website's admin page) with comments.
  // List → click a card → the post with its comments. Commenting uses the friends sign-in,
  // which happens on its own with a Microsoft account. Text is rendered from parseBody blocks
  // as normal text nodes, never as HTML.
  import { t, locale } from "$lib/i18n.svelte";
  import Icon from "./Icon.svelte";
  import SkinHead from "./SkinHead.svelte";
  import { news, loadNews, markNewsSeen, loadPost, addComment, deleteComment, reportComment, parseBody, excerpt, type Post, type Comment } from "$lib/news.svelte";
  import { social, linkCode } from "$lib/social.svelte";
  import { toast } from "$lib/toast.svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";

  const TAGS: Record<string, string> = { news: "News", update: "Update", event: "Event" };

  let open = $state<Post | null>(null);
  let comments = $state<Comment[]>([]);
  let loadingPost = $state(false);
  let draft = $state("");
  let sending = $state(false);
  let sure = $state<number | null>(null); // comment whose "Löschen" was clicked once
  let reporting = $state<Comment | null>(null);
  let reason = $state("");

  // Opening the page = everything listed counts as seen (clears the sidebar count).
  $effect(() => {
    if (news.loaded) markNewsSeen();
  });
  loadNews();

  function ago(ms: number) {
    const min = Math.round((Date.now() - ms) / 60_000);
    if (min < 60) return t("vor {n} Min.", { n: Math.max(1, min) });
    const h = Math.round(min / 60);
    if (h < 24) return t("vor {n} Std.", { n: h });
    const d = Math.round(h / 24);
    if (d < 14) return t("vor {d} Tagen", { d });
    return date(ms);
  }
  const date = (ms: number) => new Date(ms).toLocaleDateString(locale(), { day: "numeric", month: "long", year: "numeric" });

  async function show(p: Post) {
    open = p;
    comments = [];
    loadingPost = true;
    try {
      const data = await loadPost(p.id);
      open = data.post;
      comments = data.comments;
    } catch (e) {
      toast(String(e instanceof Error ? e.message : e), "bad");
    }
    loadingPost = false;
  }

  async function send(e: SubmitEvent) {
    e.preventDefault();
    if (!open || !draft.trim()) return;
    sending = true;
    try {
      const { comment } = await addComment(open.id, draft);
      comments = [...comments, comment];
      draft = "";
    } catch (x) {
      toast(String(x instanceof Error ? x.message : x), "bad");
    }
    sending = false;
  }

  async function remove(c: Comment) {
    if (sure !== c.id) {
      sure = c.id;
      return;
    }
    try {
      await deleteComment(c.id);
      comments = comments.filter((x) => x.id !== c.id);
    } catch (x) {
      toast(String(x instanceof Error ? x.message : x), "bad");
    }
    sure = null;
  }

  async function sendReport() {
    if (!reporting || !reason.trim()) return;
    try {
      await reportComment(reporting, reason);
      toast(t("Danke, wir schauen es uns an."));
    } catch (x) {
      toast(String(x instanceof Error ? x.message : x), "bad");
    }
    reporting = null;
    reason = "";
  }

  /** Admins write posts on the website: a one-time code signs the browser in, then /admin opens. */
  async function writePost() {
    try {
      const { code } = await linkCode();
      openUrl(`https://kubiq-launcher.pages.dev/admin#code=${code}`);
    } catch (x) {
      toast(String(x instanceof Error ? x.message : x), "bad");
    }
  }
</script>

{#snippet body(text: string)}
  {#each parseBody(text) as b, i (i)}
    {#if b.kind === "ul"}
      <ul>{#each b.lines as line, j (j)}<li>{@render parts(line)}</li>{/each}</ul>
    {:else if b.kind === "h"}
      <h3>{@render parts(b.lines[0])}</h3>
    {:else}
      <p>{#each b.lines as line, j (j)}{#if j}<br />{/if}{@render parts(line)}{/each}</p>
    {/if}
  {/each}
{/snippet}

{#snippet parts(line: import("$lib/news.svelte").Part[])}
  {#each line as part, k (k)}{#if part.href}<button class="inlink" onclick={() => openUrl(part.href!)}>{part.text}</button>{:else if part.bold}<strong>{part.text}</strong>{:else}{part.text}{/if}{/each}
{/snippet}

{#if open}
  <div class="post">
    <button class="back" onclick={() => (open = null)}><Icon name="back" size={16} /> {t("Alle News")}</button>
    <div class="meta"><span class="tag">{t(TAGS[open.tag] ?? "News")}</span><span>{date(open.created)}</span><span>{t("von {name}", { name: open.author.name })}</span>{#if open.edited}<span>{t("bearbeitet")}</span>{/if}</div>
    <h1>{open.title}</h1>
    <div class="body">{@render body(open.body)}</div>

    <section class="comments">
      <h2>{comments.length === 1 ? t("1 Kommentar") : t("{n} Kommentare", { n: comments.length })}</h2>
      {#if loadingPost}<p class="dim">{t("Lädt …")}</p>{/if}
      {#each comments as c (c.id)}
        <div class="c">
          <SkinHead uuid={c.author.uuid} name={c.author.name} size={32} />
          <div>
            <div class="top">
              <b>{c.author.name}</b>
              {#if c.author.admin}<span class="team">{t("Kubiq-Team")}</span>{/if}
              <span class="when">{ago(c.created)}</span>
              <span class="tools">
                {#if social.me && (social.me.uuid === c.author.uuid || social.me.role === "admin")}
                  <button class="link" onclick={() => remove(c)}>{sure === c.id ? t("Wirklich löschen?") : t("Löschen")}</button>
                {/if}
                {#if social.me && social.me.uuid !== c.author.uuid}
                  <button class="link" onclick={() => { reporting = c; reason = ""; }}>{t("Melden")}</button>
                {/if}
              </span>
            </div>
            <p class="text">{c.text}</p>
          </div>
        </div>
      {/each}
      {#if social.phase === "ready"}
        <form class="write" onsubmit={send}>
          <textarea bind:value={draft} maxlength="1000" placeholder={t("Kommentar als {name} schreiben …", { name: social.me?.name ?? "" })} aria-label={t("Dein Kommentar")}></textarea>
          <div class="row"><button class="btn primary" disabled={sending || !draft.trim()}>{t("Kommentieren")}</button></div>
        </form>
      {:else}
        <p class="hint">{t("Zum Kommentieren brauchst du ein Microsoft-Konto, dann bist du automatisch angemeldet.")}</p>
      {/if}
    </section>
  </div>
{:else}
  <header>
    <div>
      <h1>{t("News")}</h1>
      <p class="sub">{t("Updates und Pläne für Kubiq, direkt von uns. Schreib gern was in die Kommentare.")}</p>
    </div>
    {#if social.me?.role === "admin"}
      <button class="btn primary" onclick={writePost}><Icon name="plus" size={16} /> {t("Beitrag schreiben")}</button>
    {/if}
  </header>
  {#if !news.loaded}
    <p class="dim">{t("Lädt …")}</p>
  {:else if news.error && !news.posts.length}
    <p class="dim">{t("News gerade nicht erreichbar.")} <button class="link" onclick={loadNews}>{t("Nochmal versuchen")}</button></p>
  {:else if !news.posts.length}
    <p class="empty">{t("Noch nichts gepostet. Schau bald wieder rein.")}</p>
  {:else}
    <div class="cards stagger">
      {#each news.posts as p (p.id)}
        <button class="card" onclick={() => show(p)}>
          <div class="meta">
            {#if p.pinned}<b>{t("Angepinnt")}</b>{/if}
            <span class="tag">{t(TAGS[p.tag] ?? "News")}</span>
            <span>{ago(p.created)}</span>
          </div>
          <h2>{p.title}</h2>
          <p class="excerpt">{excerpt(p)}</p>
          <span class="count">{p.comments === 1 ? t("1 Kommentar") : t("{n} Kommentare", { n: p.comments })}</span>
        </button>
      {/each}
    </div>
  {/if}
{/if}

{#if reporting}
  <div class="backdrop" role="presentation" onclick={(e) => { if (e.target === e.currentTarget) reporting = null; }}>
    <div class="dialog" role="dialog" aria-modal="true" aria-label={t("Kommentar melden")}>
      <h2>{t("Kommentar melden")}</h2>
      <p class="dim">{t("Was ist das Problem? Die Meldung geht ans Kubiq-Team.")}</p>
      <textarea bind:value={reason} maxlength="500" rows="4" placeholder={t("z. B. Beleidigungen, Spam, Betrug …")}></textarea>
      <div class="row">
        <button class="btn" onclick={() => (reporting = null)}>{t("Abbrechen")}</button>
        <button class="btn primary" disabled={!reason.trim()} onclick={sendReport}>{t("Melden")}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  header { display: flex; justify-content: space-between; align-items: flex-end; gap: var(--s4); flex-wrap: wrap; margin-bottom: var(--s5); }
  h1 { margin: 0; font-size: 24px; }
  .sub { margin: var(--s1) 0 0; color: var(--text-dim); max-width: 560px; }
  .dim { color: var(--text-dim); }
  .empty { color: var(--text-faint); padding: var(--s6) 0; text-align: center; }
  .cards { display: flex; flex-direction: column; gap: var(--s3); max-width: 760px; }
  .card { display: flex; flex-direction: column; align-items: flex-start; gap: var(--s1); text-align: left; padding: var(--s4) var(--s5); background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--depth); transition: background 0.15s var(--ease-out, ease-out); }
  .card:hover { background: var(--bg-hover); }
  .card h2 { margin: 0; font-size: 18px; line-height: 1.3; }
  .excerpt { margin: 0; color: var(--text-dim); display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .count { margin-top: var(--s1); font-size: 12px; color: var(--text-faint); }
  .meta { display: flex; flex-wrap: wrap; gap: var(--s3); font-size: 12px; color: var(--text-faint); align-items: baseline; }
  .meta b { color: var(--text-dim); }
  .tag { color: var(--accent-soft); font-weight: 700; }

  .post { max-width: 760px; }
  .back { display: inline-flex; align-items: center; gap: var(--s1); color: var(--text-dim); font-size: 13px; padding: 0; margin-bottom: var(--s4); }
  .back:hover { color: var(--text); }
  .post h1 { font-size: 28px; line-height: 1.2; margin: var(--s2) 0 var(--s4); }
  .body { font-size: 15px; line-height: 1.6; }
  .body :global(p), .body :global(ul) { margin: 0 0 var(--s3); }
  .body :global(ul) { padding-left: 22px; }
  .body :global(h3) { font-size: 17px; margin: var(--s4) 0 var(--s2); }
  .inlink { padding: 0; color: var(--accent-soft); text-decoration: underline; font: inherit; }
  .inlink:hover { color: var(--text); }

  .comments { margin-top: var(--s6); padding-top: var(--s5); border-top: 1px solid var(--border); }
  .comments h2 { font-size: 17px; margin: 0 0 var(--s3); }
  .c { display: flex; gap: var(--s3); padding: var(--s2) 0; }
  .c > div { flex: 1; min-width: 0; }
  .top { display: flex; gap: var(--s2); align-items: baseline; font-size: 14px; }
  .team { font-size: 11px; font-weight: 700; color: var(--accent-soft); }
  .when { font-size: 12px; color: var(--text-faint); }
  .tools { margin-left: auto; display: flex; gap: var(--s3); }
  .link { padding: 0; color: var(--text-faint); font-size: 12px; }
  .link:hover { color: var(--text); text-decoration: underline; }
  .text { margin: 2px 0 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .write { display: flex; flex-direction: column; gap: var(--s2); margin-top: var(--s4); }
  .write textarea, .dialog textarea { min-height: 80px; resize: vertical; padding: var(--s2) var(--s3); border-radius: 10px; background: var(--bg-field); border: 1px solid var(--border-strong); color: var(--text); font: inherit; }
  .row { display: flex; gap: var(--s2); justify-content: flex-end; }
  .hint { margin-top: var(--s4); color: var(--text-faint); font-size: 13px; }

  .backdrop { position: fixed; inset: 0; background: rgb(0 0 0 / 0.5); display: grid; place-items: center; z-index: 50; }
  .dialog { width: min(440px, 92vw); padding: var(--s5); border-radius: var(--radius); background: var(--bg-opaque); border: 1px solid var(--border-strong); box-shadow: var(--depth-pop); display: flex; flex-direction: column; gap: var(--s3); animation: pop 180ms var(--ease-out, ease-out); }
  .dialog h2 { margin: 0; font-size: 18px; }
  .dialog p { margin: 0; }
</style>
