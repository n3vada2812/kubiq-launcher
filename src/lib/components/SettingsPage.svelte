<script lang="ts">
  import Select from "./Select.svelte";
  import { t, applyLanguage } from "$lib/i18n.svelte";
  // Einstellungen: grouped like system settings. A small section list on the left, on the right
  // cards with one row per setting (what it does on the left, the control on the right).
  // Everything saves by itself a moment after a change: no "Speichern" button to forget.
  import {
    discordAvailable,
    applyMotion,
    applyTheme,
    dataInfo,
    detectHardware,
    getAccount,
    getSettings,
    logout,
    openDataFolder,
    prewarmClient,
    saveSettings,
    stopPrewarm,
    type AccountInfo,
    type Settings,
  } from "$lib/api";
  import { getVersion } from "@tauri-apps/api/app";
  import MemoryPicker from "./MemoryPicker.svelte";
  import StorageOverview from "./StorageOverview.svelte";
  import { selfUpdate, lookForUpdate, installSelfUpdate } from "$lib/selfupdate.svelte";
  import Icon from "./Icon.svelte";
  import SkinHead from "./SkinHead.svelte";
  import LoginDialog from "./LoginDialog.svelte";
  import { toast } from "$lib/toast.svelte";

  // Lets the main window update the account box and start page right after saving.
  let { onSaved }: { onSaved?: () => void } = $props();

  // The offline test account exists only in development builds (same rule as launch.rs).
  const DEV = import.meta.env.DEV;

  // ---- Account ----
  let account = $state<AccountInfo | null>(null);
  let showLogin = $state(false);
  getAccount().then((a) => (account = a)).catch(() => {});
  async function signOut() {
    await logout();
    account = null;
    onSaved?.();
  }

  // ---- Settings + auto save ----
  let settings = $state<Settings | null>(null);
  let discordOn = $state(false);
  discordAvailable().then((v) => (discordOn = v)).catch(() => {});
  let error = $state("");
  let status = $state<"" | "saving" | "saved">("");
  getSettings().then((s) => (settings = s)).catch((e) => (error = String(e)));
  // Same rule as Rust (settings.rs): Minecraft names are 3–16 letters, digits or _.
  const nameOk = $derived(/^[A-Za-z0-9_]{3,16}$/.test(settings?.playerName ?? ""));

  let timer: ReturnType<typeof setTimeout> | undefined;
  /** Saves a short moment after the last change (sliders and typing don't save every step). */
  function changed(after?: () => Promise<unknown>) {
    clearTimeout(timer);
    status = "saving";
    timer = setTimeout(async () => {
      if (!settings) return;
      if (DEV && !account && !nameOk) {
        status = "";
        return; // invalid name: wait until it's fixed
      }
      error = "";
      try {
        settings = await saveSettings($state.snapshot(settings));
        status = "saved";
        onSaved?.();
        await after?.();
      } catch (e) {
        status = "";
        error = String(e);
      }
    }, 350);
  }

  // ---- This PC (for the memory recommendation) ----
  let pcRamGb = $state<number | null>(null);
  let recMemory = $state<number | null>(null);
  let pcMb = $state<number | null>(null);
  detectHardware()
    .then((r) => {
      pcRamGb = Math.round(r.hardware.ramMb / 1024);
      recMemory = r.recommendation.memoryMb;
      pcMb = r.hardware.ramMb;
    })
    .catch(() => {});

  // ---- Game window size ----
  const SIZES = [
    { id: "0x0", label: "Standard (Minecraft entscheidet)" },
    { id: "1280x720", label: "1280 × 720" },
    { id: "1600x900", label: "1600 × 900" },
    { id: "1920x1080", label: "1920 × 1080 (Full HD)" },
    { id: "2560x1440", label: "2560 × 1440 (WQHD)" },
  ];
  const sizeId = $derived(settings ? `${settings.windowWidth}x${settings.windowHeight}` : "0x0");
  function setSize(id: string) {
    if (!settings) return;
    const [w, h] = id.split("x").map(Number);
    settings.windowWidth = w;
    settings.windowHeight = h;
    changed();
  }

  // ---- Data + about ----
  let data = $state<{ path: string; size: number } | null>(null);
  dataInfo().then((d) => (data = d)).catch(() => {});
  function gb(bytes: number) {
    return bytes >= 1024 ** 3 ? `${(bytes / 1024 ** 3).toFixed(1)} GB` : `${Math.round(bytes / 1024 ** 2)} MB`;
  }
  let version = $state("");
  getVersion().then((v) => (version = v)).catch(() => {});
  let checking = $state(false);
  async function findUpdate() {
    if (DEV) {
      toast(t("Im Entwicklungsmodus gibt es keine Updates."));
      return;
    }
    checking = true;
    try {
      const u = await lookForUpdate();
      if (!u) toast(t("Du hast die neueste Version."));
      // Found one: the button right here turns into "install" (and the sidebar banner shows too).
    } catch (e) {
      toast(String(e), "bad");
    } finally {
      checking = false;
    }
  }

  // Section list on the left: click scrolls to the card.
  const SECTIONS = [
    { id: "konto", label: "Konto", icon: "user" },
    { id: "spiel", label: "Spiel", icon: "play" },
    { id: "darstellung", label: "Darstellung", icon: "sliders" },
    { id: "daten", label: "Speicher & Daten", icon: "folder" },
    { id: "info", label: "Über Kubiq", icon: "cube" },
  ] as const;
  let active = $state<string>("konto");
  // While scrolling, the section list follows: the topmost visible section is marked.
  $effect(() => {
    const seen = new Map<string, boolean>();
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) seen.set(e.target.id.slice(4), e.isIntersecting);
        const first = SECTIONS.find((s) => seen.get(s.id));
        if (first) active = first.id;
      },
      { rootMargin: "0px 0px -60% 0px" },
    );
    for (const s of SECTIONS) {
      const el = document.getElementById(`set-${s.id}`);
      if (el) io.observe(el);
    }
    return () => io.disconnect();
  });
  function jump(id: string) {
    active = id;
    document.getElementById(`set-${id}`)?.scrollIntoView({ behavior: "smooth", block: "start" });
  }
</script>

{#snippet toggle(on: boolean, label: string, set: (v: boolean) => void)}
  <button type="button" class="switch" class:on role="switch" aria-checked={on} aria-label={label} onclick={() => set(!on)}><span></span></button>
{/snippet}

<div class="page">
  <nav class="secnav" aria-label={t("Bereiche")}>
    <h1>{t("Einstellungen")}</h1>
    {#each SECTIONS as s (s.id)}
      <button class:on={active === s.id} onclick={() => jump(s.id)}><Icon name={s.icon} size={16} /> {t(s.label)}</button>
    {/each}
    <span class="status" aria-live="polite">
      {#if status === "saving"}{t("Speichert …")}{:else if status === "saved"}<Icon name="check" size={14} /> {t("Gespeichert")}{/if}
    </span>
  </nav>

  <div class="content">
    {#if error}<div class="error">{error}</div>{/if}

    <!-- ───── Konto ───── -->
    <section id="set-konto">
      <h2>{t("Konto")}</h2>
      <div class="group">
        <div class="row account">
          {#if account}<SkinHead uuid={account.uuid} name={account.name} size={44} />{:else}<span class="avatar">?</span>{/if}
          <div class="label">
            <b>{account ? account.name : t("Nicht angemeldet")}</b>
            <span>{account ? t("Microsoft-Konto · damit startet Kubiq Minecraft, auch für Online-Server") : t("Melde dich mit dem Konto an, mit dem du Minecraft: Java Edition gekauft hast. Dein Passwort gibst du nur bei Microsoft ein.")}</span>
          </div>
          {#if account}
            <button class="btn" type="button" onclick={signOut}>{t("Abmelden")}</button>
          {:else}
            <button class="btn primary" type="button" onclick={() => (showLogin = true)}>{t("Mit Microsoft anmelden")}</button>
          {/if}
        </div>
        {#if DEV && !account && settings}
          <div class="row">
            <div class="label">
              <b>{t("Test-Account (offline)")}</b>
              <span>{t("Nur im Entwicklungsmodus, solange kein Microsoft-Konto angemeldet ist. Nur Einzelspieler.")}</span>
              {#if !nameOk}<small class="field-error">{t("3 bis 16 Zeichen: Buchstaben, Zahlen und _")}</small>{/if}
            </div>
            <input class="name" class:invalid={!nameOk} bind:value={settings.playerName} oninput={() => changed()} maxlength="16" spellcheck="false" autocomplete="off" aria-label={t("Spielername")} />
          </div>
        {/if}
      </div>
    </section>

    {#if settings}
      <!-- ───── Spiel ───── -->
      <section id="set-spiel">
        <h2>{t("Spiel")}</h2>
        <div class="group">
          <div class="row column">
            <div class="row-top">
              <div class="label">
                <b>{t("Arbeitsspeicher")}</b>
                <span>
                  {t("Wie viel RAM Minecraft benutzen darf. Vanilla: 2–4 GB, große Modpacks: 6–10 GB.")}
                  {#if pcRamGb}{t("Dein PC hat {pcRamGb} GB.", { pcRamGb })}{/if}
                </span>
              </div>
            </div>
            <MemoryPicker value={settings.memoryMb} {pcMb} recMb={recMemory} onchange={(mb) => { if (settings) { settings.memoryMb = mb; changed(); } }} />
            <span class="hint-small">{t("Gilt für alle Instanzen ohne eigenen Wert (Instanz → Werkzeuge → Arbeitsspeicher).")}</span>
          </div>

          <div class="row">
            <div class="label">
              <b>{t("Spielfenster")}</b>
              <span>{t("Größe des Fensters beim Start. Steht Minecraft auf Vollbild, gilt das Vollbild.")}</span>
            </div>
            <Select value={sizeId} onchange={setSize} label={t("Spielfenster")} options={[...SIZES.map((s) => ({ value: s.id, label: t(s.label) })), ...(SIZES.some((s) => s.id === sizeId) ? [] : [{ value: sizeId, label: `${settings.windowWidth} × ${settings.windowHeight}` }])]} />
          </div>

          <div class="row">
            <div class="label">
              <b>{t("Nach dem Spielstart")}</b>
              <span>{t("„Minimieren“ legt Kubiq weg, solange du spielst, und holt es zurück, wenn das Spiel endet.")}</span>
            </div>
            <div class="seg" role="radiogroup" aria-label={t("Nach dem Spielstart")}>
              {#each [["stay", t("Offen lassen")], ["minimize", t("Minimieren")]] as [id, label] (id)}
                <button type="button" role="radio" aria-checked={settings.afterLaunch === id} class:on={settings.afterLaunch === id} onclick={() => { if (settings) { settings.afterLaunch = id as Settings["afterLaunch"]; changed(); } }}>{label}</button>
              {/each}
            </div>
          </div>

          <div class="row">
            <div class="label">
              <b>{t("Schnellstart")}</b>
              <span>{t("Lädt den Kubiq Client unsichtbar vor, solange Kubiq offen ist. Spielen öffnet dann in unter einer Sekunde. Braucht 2–4 GB RAM.")}</span>
            </div>
            {@render toggle(settings.fastStart, t("Schnellstart"), (v) => {
              if (!settings) return;
              settings.fastStart = v;
              changed(() => (v ? prewarmClient() : stopPrewarm()));
            })}
          </div>

          <div class="row">
            <div class="label">
              <b>{t("Welten vor dem Spielen sichern")}</b>
              <span>{t("Packt jede Welt vor dem Start in ein Backup, höchstens einmal am Tag. Die neuesten 3 automatischen Backups bleiben, zu finden im Tab Welten.")}</span>
            </div>
            {@render toggle(settings.backupBeforePlay, t("Welten vor dem Spielen sichern"), (v) => {
              if (!settings) return;
              settings.backupBeforePlay = v;
              changed();
            })}
          </div>

          {#if discordOn}
            <div class="row">
              <div class="label">
                <b>{t("Discord-Status")}</b>
                <span>{t("Zeigt deinen Freunden auf Discord, was du gerade spielst. Nur wenn Discord auf diesem PC läuft.")}</span>
              </div>
              {@render toggle(settings.discordStatus, t("Discord-Status"), (v) => {
                if (!settings) return;
                settings.discordStatus = v;
                changed();
              })}
            </div>
          {/if}
        </div>
      </section>

      <!-- ───── Darstellung ───── -->
      <section id="set-darstellung">
        <h2>{t("Darstellung")}</h2>
        <div class="group">
          <div class="row">
            <!-- Always bilingual, so someone who ended up in the wrong language can find it. -->
            <div class="label"><b>Sprache / Language</b><span>{t("Kubiq startet auf Englisch, hier kannst du wechseln.")}</span></div>
            <div class="seg" role="radiogroup" aria-label="Sprache / Language">
              {#each [["en", "English"], ["de", "Deutsch"]] as [id, label] (id)}
                <button type="button" role="radio" aria-checked={settings.language === id} class:on={settings.language === id} onclick={() => { if (settings) { settings.language = id as Settings["language"]; applyLanguage(settings.language); changed(); } }}>{label}</button>
              {/each}
            </div>
          </div>
          <div class="row">
            <div class="label"><b>{t("Design")}</b><span>{t("Glas ist der Standard: durchsichtig wie Milchglas, dunkel oder hell. Dunkel und Hell sind die schlichten Varianten ohne Glas.")}</span></div>
            <div class="seg" role="radiogroup" aria-label={t("Design")}>
              {#each [["dark", t("Dunkel")], ["light", t("Hell")]] as [id, label] (id)}
                <button type="button" role="radio" aria-checked={settings.theme === id} class:on={settings.theme === id} onclick={() => { if (settings) { settings.theme = id as Settings["theme"]; applyTheme(settings.theme); changed(); } }}>{label}</button>
              {/each}
            </div>
          </div>
          <div class="row">
            <div class="label"><b>{t("Animationen")}</b><span>{t("Kurze, entspannte Übergänge. Aus heißt: alles wechselt sofort, nur Ladebalken bewegen sich noch.")}</span></div>
            {@render toggle(settings.motion === "calm", t("Animationen"), (v) => {
              if (!settings) return;
              settings.motion = v ? "calm" : "off";
              applyMotion(settings.motion);
              changed();
            })}
          </div>
          <div class="row">
            <div class="label"><b>{t("Startseite")}</b><span>{t("Womit Kubiq beim Öffnen startet.")}</span></div>
            <div class="seg" role="radiogroup" aria-label={t("Startseite")}>
              {#each [["client", t("Kubiq Client")], ["library", t("Bibliothek")]] as [id, label] (id)}
                <button type="button" role="radio" aria-checked={settings.startPage === id} class:on={settings.startPage === id} onclick={() => { if (settings) { settings.startPage = id as Settings["startPage"]; changed(); } }}>{label}</button>
              {/each}
            </div>
          </div>
        </div>
      </section>
    {/if}

    <!-- ───── Speicher & Daten ───── -->
    <section id="set-daten">
      <h2>{t("Speicher & Daten")}</h2>
      <div class="group">
        <div class="row">
          <div class="label">
            <b>{t("Datenordner")}{#if data} · {gb(data.size)}{/if}</b>
            <span class="path">{data?.path ?? t("…")}</span>
            <span>{t("Instanzen, Welten, Java und Spieldateien. Gelöschte Welten liegen als Sicherung in „world-backups“.")}</span>
          </div>
          <button class="btn" type="button" onclick={() => openDataFolder().catch((e) => toast(String(e), "bad"))}><Icon name="folder" size={16} /> {t("Öffnen")}</button>
        </div>
      </div>
      <div class="group" style="margin-top: var(--s3)">
        <div class="row column">
          <div class="label">
            <b>{t("Speicherplatz")}</b>
            <span>{t("Was wie viel Platz braucht. Klick auf eine Instanz zeigt die Einzelteile.")}</span>
          </div>
          <StorageOverview />
        </div>
      </div>
    </section>

    <!-- ───── Über ───── -->
    <section id="set-info">
      <h2>{t("Über Kubiq")}</h2>
      <div class="group">
        <div class="row">
          <div class="label">
            <b>{t("Kubiq {version}", { version })}{#if DEV} {t("(Entwicklung)")}{/if}</b>
            <span>{t("Updates kommen automatisch; Kubiq fragt beim Start und alle 6 Stunden nach.")}</span>
          </div>
          {#if selfUpdate.info}
            <button class="btn primary" type="button" disabled={selfUpdate.updating} onclick={() => installSelfUpdate().catch((e) => toast(String(e), "bad"))}>
              {selfUpdate.updating ? (selfUpdate.progress?.installing ? t("Installiert, Kubiq startet gleich neu …") : t("Lädt herunter …")) : t("Auf {version} aktualisieren", { version: selfUpdate.info.version })}
            </button>
          {:else}
            <button class="btn" type="button" disabled={checking} onclick={findUpdate}>{checking ? t("Suche …") : t("Nach Updates suchen")}</button>
          {/if}
        </div>
        <div class="row">
          <div class="label">
            <b>{t("Hinweis")}</b>
            <span>{t("Kubiq ist kein offizielles Minecraft-Produkt und nicht von Mojang oder Microsoft. Mods und Modpacks kommen von Modrinth.")}</span>
          </div>
        </div>
      </div>
    </section>
  </div>
</div>

{#if showLogin}
  <LoginDialog onClose={() => (showLogin = false)} onDone={(a) => { account = a; showLogin = false; onSaved?.(); }} />
{/if}

<style>
  .page { display: grid; grid-template-columns: 200px minmax(0, 760px); gap: var(--s6); align-items: start; }
  /* Section list: stays in place while the right side scrolls. */
  .secnav { position: sticky; top: 0; display: flex; flex-direction: column; gap: 2px; }
  .secnav h1 { margin: 0 0 var(--s4); font-size: 22px; }
  .secnav button { display: flex; align-items: center; gap: var(--s2); padding: 8px 10px; border-radius: var(--radius-sm); color: var(--text-dim); font-weight: 500; text-align: left; }
  .secnav button:hover { background: var(--bg-hover); color: var(--text); }
  .secnav button.on { background: var(--bg-hover); color: var(--text); font-weight: 600; }
  .status { display: flex; align-items: center; gap: 4px; margin-top: var(--s4); min-height: 18px; padding: 0 10px; font-size: 12px; color: var(--text-faint); }

  .content { display: flex; flex-direction: column; gap: var(--s6); }
  section { scroll-margin-top: var(--s4); }
  h2 { margin: 0 0 var(--s3); font-size: 13px; font-weight: 600; color: var(--text-faint); text-transform: uppercase; letter-spacing: 0.05em; }
  /* One card per group, rows split by hairlines (like system settings). */
  .group { background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--depth); }
  .row { display: flex; align-items: center; gap: var(--s4); padding: 14px 18px; }
  .row + .row { border-top: 1px solid var(--border); }
  .row.column { flex-direction: column; align-items: stretch; gap: var(--s2); }
  .row-top { display: flex; align-items: flex-start; gap: var(--s4); }
  .label { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; }
  .label b { font-weight: 600; }
  .label span { font-size: 13px; color: var(--text-dim); }
  .path { font-family: ui-monospace, "Cascadia Code", Consolas, monospace; font-size: 12px !important; color: var(--text-faint) !important; word-break: break-all; }
  .avatar { width: 44px; height: 44px; border-radius: 10px; display: grid; place-items: center; background: var(--bg-hover); font-weight: 700; color: var(--text-dim); flex: none; }
  .hint-small { display: block; margin-top: var(--s2); font-size: 12px; color: var(--text-faint); }
  .name { width: 180px; }
  .seg { display: inline-flex; gap: 2px; background: var(--bg-field); border: 1px solid var(--border); border-radius: 10px; padding: 3px; flex: none; }
  /* Segment radius 10, padding 3 → buttons 7 (concentric). */
  .seg button { padding: 5px 14px; border-radius: 7px; font-weight: 600; font-size: 13px; color: var(--text-dim); }
  .seg button.on { background: var(--accent); color: #fff; }
  /* Switch: pill track, round knob (radius = half the height, nested 3px in). */
  .switch { position: relative; width: 42px; height: 24px; border-radius: 999px; background: var(--bg-active); border: 1px solid var(--border); flex: none; }
  .switch span { position: absolute; top: 2px; left: 2px; width: 18px; height: 18px; border-radius: 50%; background: oklch(0.95 0.01 295); transition: transform 0.18s var(--ease-in-out), width 0.15s var(--ease-out); }
  .switch.on { background: var(--accent); border-color: var(--accent); }
  .switch.on span { transform: translateX(18px); }
  /* While pressed, the knob stretches a little toward where it will go (feels "grabbed").
     When on, it grows to the left, so its right edge stays put. */
  .switch:active span { width: 21px; }
  .switch.on:active span { transform: translateX(15px); }
  .invalid, .invalid:focus { border-color: var(--danger); }
  .field-error { color: var(--danger); font-size: 12px; }
  .error { background: oklch(0.64 0.2 25 / 0.12); color: var(--danger); padding: var(--s3) var(--s4); border-radius: var(--radius); }
  @media (max-width: 760px) {
    .page { grid-template-columns: 1fr; }
    .secnav { position: static; flex-direction: row; flex-wrap: wrap; }
    .secnav h1 { width: 100%; }
  }
</style>
