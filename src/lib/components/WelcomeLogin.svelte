<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // First thing a new player sees: Kubiq only works with a Microsoft account that owns
  // Minecraft: Java Edition (no offline mode in release builds), so we ask for the sign-in
  // up front instead of letting "Spielen" fail later. Dev builds can skip it for testing.
  import type { AccountInfo } from "$lib/api";
  import ClientLogo from "./ClientLogo.svelte";
  import Icon from "./Icon.svelte";
  import LoginDialog from "./LoginDialog.svelte";

  let { onDone, onSkip }: { onDone: (a: AccountInfo) => void; onSkip?: () => void } = $props();
  let open = $state(false);
</script>

<div class="welcome">
  <div class="card">
    <ClientLogo size={56} />
    <h1>{t("Willkommen bei Kubiq")}</h1>
    <p>{t("Melde dich mit dem Microsoft-Konto an, mit dem du")} <b>{t("Minecraft: Java Edition")}</b> {t("gekauft hast. Danach geht's los.")}</p>
    <button class="btn primary big" onclick={() => (open = true)}><Icon name="user" size={18} /> {t("Mit Microsoft anmelden")}</button>
    <p class="small">{t("Dein Passwort gibst du nur bei Microsoft ein, nie in Kubiq. Kubiq ist kein offizielles Produkt von Mojang oder Microsoft.")}</p>
    {#if onSkip}
      <button class="skip" onclick={onSkip}>{t("Ohne Anmeldung weiter (nur Entwicklung)")}</button>
    {/if}
  </div>
</div>

{#if open}
  <LoginDialog onClose={() => (open = false)} onDone={(a) => { open = false; onDone(a); }} />
{/if}

<style>
  .welcome { position: fixed; inset: 0; z-index: 55; display: grid; place-items: center; background: var(--bg); padding: var(--s5); }
  .card { width: min(440px, 100%); display: flex; flex-direction: column; align-items: center; text-align: center; gap: var(--s3); padding: var(--s6) var(--s5); background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius-lg); box-shadow: var(--depth-pop); }
  h1 { margin: var(--s2) 0 0; font-size: 24px; }
  p { margin: 0; color: var(--text-dim); line-height: 1.5; }
  p b { color: var(--text); }
  .big { height: 46px; padding: 0 var(--s5); margin-top: var(--s2); }
  .small { font-size: 12px; color: var(--text-faint); }
  .skip { font-size: 12px; color: var(--text-faint); text-decoration: underline; }
  .skip:hover { color: var(--text); }
</style>
