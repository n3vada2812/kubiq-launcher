<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // "Mit Microsoft anmelden": shows the short code from Microsoft. The player opens
  // microsoft.com/link in their own browser, types the code and signs in there – Kubiq never
  // sees the password. Meanwhile loginFinish() waits in the background and walks the rest of
  // the chain (Xbox → Minecraft). Logic: src-tauri/src/auth.rs
  import { onDestroy } from "svelte";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { loginCancel, loginFinish, loginStart, type AccountInfo, type DeviceCode } from "$lib/api";
  import Icon from "./Icon.svelte";

  let { onClose, onDone }: { onClose: () => void; onDone: (a: AccountInfo) => void } = $props();

  let code = $state<DeviceCode | null>(null);
  let error = $state("");
  let copied = $state(false);
  let closed = false;

  async function start() {
    error = "";
    code = null;
    try {
      code = await loginStart();
      const account = await loginFinish();
      if (account && !closed) onDone(account);
    } catch (e) {
      if (!closed) error = String(e);
    }
  }
  start();

  async function copyAndOpen() {
    if (!code) return;
    await navigator.clipboard.writeText(code.userCode).then(() => (copied = true)).catch(() => {});
    await openUrl(code.verificationUri);
  }

  function cancel() {
    closed = true;
    loginCancel();
    onClose();
  }
  onDestroy(() => {
    if (!closed) loginCancel();
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && cancel()} />

<div class="overlay">
  <button class="backdrop" aria-label={t("Abbrechen")} onclick={cancel}></button>
  <div class="dialog">
    <div class="head">
      <h2>{t("Mit Microsoft anmelden")}</h2>
      <button class="icon-btn" aria-label={t("Abbrechen")} onclick={cancel}><Icon name="close" /></button>
    </div>

    {#if error}
      <div class="err">{error}</div>
      <div class="buttons">
        <button class="btn" onclick={cancel}>{t("Schließen")}</button>
        <button class="btn primary" onclick={start}>{t("Nochmal versuchen")}</button>
      </div>
    {:else if !code}
      <p class="hint">{t("Frage Microsoft nach einem Code …")}</p>
    {:else}
      <ol>
        <li>{t("Öffne")} <b>{code.verificationUri.replace(/^https?:\/\//, "")}</b> {t("in deinem Browser.")}</li>
        <li>{t("Gib diesen Code ein:")}<div class="code" aria-label={t("Anmeldecode")}>{code.userCode}</div></li>
        <li>{t("Melde dich mit dem Microsoft-Konto an, mit dem du Minecraft gekauft hast.")}</li>
      </ol>
      <button class="btn primary wide" onclick={copyAndOpen}>
        <Icon name={copied ? "check" : "share"} size={16} />
        {copied ? t("Code kopiert, Seite geöffnet") : t("Code kopieren und Seite öffnen")}
      </button>
      <p class="wait">{t("Kubiq wartet, bis du fertig bist. Dein Passwort gibst du nur bei Microsoft ein, nie in Kubiq.")}</p>
    {/if}
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 60; }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.6); cursor: default; }
  .dialog { position: relative; width: min(440px, calc(100vw - 32px)); background: var(--bg-raised); border: 1px solid var(--border); padding: var(--s5); display: flex; flex-direction: column; gap: var(--s3); }
  .head { display: flex; justify-content: space-between; align-items: center; }
  h2 { margin: 0; font-size: 18px; }
  .hint, .wait { margin: 0; color: var(--text-dim); font-size: 13px; }
  ol { margin: 0; padding-left: 20px; display: flex; flex-direction: column; gap: var(--s1); }
  /* The code is the one thing to read off the screen: big, monospace, easy to compare. */
  .code { font-family: ui-monospace, Consolas, monospace; font-size: 32px; font-weight: 700; letter-spacing: 0.12em; text-align: center; padding: var(--s4); margin: var(--s2) 0; background: var(--bg-field); border: 1px solid var(--border-strong); border-radius: var(--radius); color: var(--accent-soft); user-select: all; }
  .wide { justify-content: center; }
  .buttons { display: flex; justify-content: flex-end; gap: var(--s2); }
  .err { background: rgb(239 83 80 / 0.12); color: #ff8a80; padding: var(--s3) var(--s4); border-radius: var(--radius); }
</style>
