<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // Big start screen while Kubiq prepares the game: the steps (scan → Java → loader → files → start)
  // and the instance's block island, which is built cube by cube as the progress goes up.
  // It closes by itself once the game runs; "Im Hintergrund" hides it earlier.
  import type { Instance } from "$lib/api";
  import type { InstanceRun } from "$lib/game.svelte";
  import Icon from "./Icon.svelte";
  import InstanceCover from "./InstanceCover.svelte";

  let { instance, run, onHide }: { instance: Instance; run: InstanceRun | undefined; onHide: () => void } = $props();

  // Steps in the order launch.rs runs them. Each one is recognised by words in the stage text
  // (German and English, see the tr! texts in launch.rs).
  const STEPS = [
    { label: "Sicherheits-Scan", match: ["Schadsoftware", "malware"] },
    { label: "Anmelden", match: ["Melde", "Signing in"] },
    { label: "Versionsinfos", match: ["Versionsinfos", "version info"] },
    { label: "Java", match: ["Java"] },
    { label: "Mod-Loader", match: ["Fabric", "Quilt", "Forge", "NeoForge", "Lade Spiel", "Loading game", "Installer", "installer", "Prozessor"] },
    { label: "Spieldateien", match: ["Spieldateien", "game files"] },
    // Not "Starte": that is the placeholder text game.svelte.ts sets before the first real step.
    { label: "Starten", match: ["Bibliotheken", "libraries"] },
  ];
  // Vanilla has no scan and no loader step.
  const steps = $derived(instance.loader === "vanilla" ? STEPS.filter((s) => s.label !== "Sicherheits-Scan" && s.label !== "Mod-Loader") : STEPS);

  // Highest step reached so far. Only ever goes up: Java is checked twice for modded
  // instances, that must not jump the list back.
  let reached = $state(0);
  $effect(() => {
    const stage = run?.stage ?? "";
    const i = steps.findIndex((s) => s.match.some((m) => stage.includes(m)));
    if (i > reached) reached = i;
  });

  const percent = $derived(run && run.total > 0 ? run.done / run.total : 0);
  // Overall progress 0..1: finished steps plus the share of the current one.
  const built = $derived(Math.min(0.98, (reached + percent) / steps.length));
</script>

<div class="screen" role="dialog" aria-label={t("{name} wird gestartet", { name: instance.name })}>
  <div class="box launch-box">
    <div class="art"><InstanceCover name={instance.name} height={220} variant="banner" built={built} gameVersion={instance.gameVersion} /></div>
    <div class="body">
      <h2>{instance.name}</h2>
      <p class="stage shimmer-text">
        {run?.stage || t("Starte …")}{run && run.total > 0 ? ` · ${Math.round(percent * 100)} %` : ""}
      </p>
      <div class="bar"><div class="fill" style="width: {Math.round(built * 100)}%"></div></div>

      <ol class="steps">
        {#each steps as s, i (s.label)}
          <li class:done={i < reached} class:now={i === reached}>
            <span class="mark">{#if i < reached}<Icon name="check" size={14} />{:else}{i + 1}{/if}</span>
            {t(s.label)}
          </li>
        {/each}
      </ol>

      <div class="foot">
        <span class="hint">{t("Das hier geht von selbst zu, sobald Minecraft da ist.")}</span>
        <button class="btn" onclick={onHide}>{t("Im Hintergrund")}</button>
      </div>
    </div>
  </div>
</div>

<style>
  /* Covers the app below our own title bar (36px). */
  .screen { position: fixed; inset: 36px 0 0 0; z-index: 60; background: rgb(10 9 14 / 0.82); display: grid; place-items: center; padding: var(--s5); }
  .box { width: min(560px, 100%); background: var(--bg-raised); border: 1px solid var(--border); border-radius: 14px; overflow: hidden; box-shadow: 0 16px 48px rgb(0 0 0 / 0.5); }
  .body { padding: var(--s5); }
  h2 { margin: 0; font-size: 20px; }
  .stage { margin: var(--s1) 0 var(--s3); color: var(--text-dim); min-height: 1.5em; }
  .bar { height: 6px; background: var(--bg-field); border-radius: 3px; overflow: hidden; }
  .fill { height: 100%; background: var(--accent); transition: width 0.25s ease; }
  .steps { list-style: none; padding: 0; margin: var(--s5) 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(150px, 1fr)); gap: var(--s2); }
  .steps li { display: flex; align-items: center; gap: var(--s2); color: var(--text-faint); font-weight: 600; font-size: 14px; }
  .mark { width: 24px; height: 24px; flex-shrink: 0; border-radius: 7px; background: var(--bg-card); box-shadow: var(--depth); border: 1px solid var(--border); display: grid; place-items: center; font-size: 12px; }
  .steps li.done { color: var(--text-dim); }
  .steps li.done .mark { background: rgb(122 76 240 / 0.2); border-color: transparent; color: var(--accent-soft); }
  .steps li.now { color: var(--text); }
  .steps li.now .mark { background: var(--accent); border-color: var(--accent); color: #fff; }
  .foot { display: flex; justify-content: space-between; align-items: center; gap: var(--s3); }
  .hint { color: var(--text-faint); font-size: 13px; }
</style>
