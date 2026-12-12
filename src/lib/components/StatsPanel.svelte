<script lang="ts">
  // "Statistik" tab: how much and when this instance is played. Data: one entry per game
  // session (src-tauri/src/stats.rs), worked out here in the player's own time zone.
  // One series, so no legend; values sit in tooltips (hover) and the totals above.
  import { t } from "$lib/i18n.svelte";
  import { instanceSessions, type Instance, type Session } from "$lib/api";

  let { instance }: { instance: Instance } = $props();

  let sessions = $state<Session[] | null>(null);
  $effect(() => {
    const id = instance.id;
    instanceSessions(id).then((s) => (sessions = s)).catch(() => (sessions = []));
  });

  function dur(secs: number): string {
    if (secs < 60) return t("{n} Sek.", { n: Math.round(secs) });
    const m = Math.round(secs / 60);
    if (m < 60) return t("{n} Min.", { n: m });
    const h = Math.floor(m / 60);
    // From 10 hours on the minutes don't matter (and the number fits its tile).
    return m % 60 && h < 10 ? t("{h} Std. {m} Min.", { h, m: m % 60 }) : t("{h} Std.", { h });
  }

  const dayKey = (d: Date) => `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;

  const s = $derived.by(() => {
    const list = sessions ?? [];
    const recorded = list.reduce((n, x) => n + x.secs, 0);
    const days = new Set(list.map((x) => dayKey(new Date(x.start * 1000))));
    // Weekday chart, Monday first.
    const weekday = Array(7).fill(0);
    for (const x of list) weekday[(new Date(x.start * 1000).getDay() + 6) % 7] += x.secs;
    // Last 14 days, oldest first.
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    const daily = Array.from({ length: 14 }, (_, i) => {
      const d = new Date(today);
      d.setDate(d.getDate() - (13 - i));
      return { date: d, secs: 0 };
    });
    const index = new Map(daily.map((d, i) => [dayKey(d.date), i]));
    for (const x of list) {
      const i = index.get(dayKey(new Date(x.start * 1000)));
      if (i !== undefined) daily[i].secs += x.secs;
    }
    const servers = new Map<string, number>();
    for (const x of list) for (const host of x.servers ?? []) servers.set(host, (servers.get(host) ?? 0) + 1);
    return {
      count: list.length,
      avg: list.length ? recorded / list.length : 0,
      activeDays: days.size,
      joins: [...servers.values()].reduce((a, b) => a + b, 0),
      topServers: [...servers].sort((a, b) => b[1] - a[1]).slice(0, 5),
      weekday,
      daily,
      since: list.length ? new Date(list[0].start * 1000) : null,
    };
  });

  const WEEKDAYS = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
  const dateFmt = $derived(new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short" }));

  /** Hovered bar: which chart and which bar. */
  let hover = $state<{ chart: "week" | "day"; i: number } | null>(null);
</script>

{#snippet bars(chart: "week" | "day", values: number[], labels: string[], tips: string[])}
  {@const max = Math.max(...values, 60)}
  <div class="plot" role="list">
    <!-- Recessive guide lines at half and full height. -->
    <span class="grid" style="bottom: 50%"></span>
    <span class="grid" style="bottom: 100%"></span>
    {#each values as v, i (i)}
      <!-- The whole column is the hover target, bigger than the bar itself. -->
      <div class="col" role="listitem" aria-label={tips[i]} onmouseenter={() => (hover = { chart, i })} onmouseleave={() => (hover = null)}>
        <span class="bar" class:empty={v === 0} class:on={hover?.chart === chart && hover.i === i} style="height: {v ? Math.max(3, (v / max) * 100) : 0}%"></span>
        {#if hover?.chart === chart && hover.i === i}<span class="tip">{tips[i]}</span>{/if}
        <span class="lbl">{labels[i]}</span>
      </div>
    {/each}
  </div>
{/snippet}

{#if sessions === null}
  <p class="dim">{t("Lädt …")}</p>
{:else}
  <div class="tiles">
    <div class="tile"><span>{t("Gesamte Spielzeit")}</span><b>{dur(instance.playtimeSecs ?? 0)}</b></div>
    <div class="tile"><span>{t("Sitzungen")}</span><b>{s.count}</b></div>
    <div class="tile"><span>{t("Schnitt pro Sitzung")}</span><b>{s.count ? dur(s.avg) : "–"}</b></div>
    <div class="tile"><span>{t("Aktive Tage")}</span><b>{s.activeDays}</b></div>
    <div class="tile"><span>{t("Server-Beitritte")}</span><b>{s.joins}</b></div>
  </div>

  {#if s.count === 0}
    <p class="dim note">{t("Ab jetzt merkt sich Kubiq jede Sitzung. Nach dem nächsten Spielen stehen hier Diagramme.")}</p>
  {:else}
    <div class="charts">
      <section class="chart">
        <h3>{t("Wann du spielst")}</h3>
        <p class="dim">{t("Spielzeit nach Wochentag")}</p>
        {@render bars("week", s.weekday, WEEKDAYS.map((d) => t(d)), s.weekday.map((v, i) => `${t(WEEKDAYS[i])}: ${dur(v)}`))}
      </section>
      <section class="chart">
        <h3>{t("Spielzeit pro Tag")}</h3>
        <p class="dim">{t("Die letzten 14 Tage")}</p>
        {@render bars("day", s.daily.map((d) => d.secs), s.daily.map((d, i) => (i % 2 === 1 ? "" : String(d.date.getDate()))), s.daily.map((d) => `${dateFmt.format(d.date)}: ${d.secs ? dur(d.secs) : t("nicht gespielt")}`))}
      </section>
    </div>
    {#if s.topServers.length}
      <section class="chart servers">
        <h3>{t("Deine Server")}</h3>
        {#each s.topServers as [host, n] (host)}
          <div class="srv"><span>{host}</span><span class="dim">{n === 1 ? t("1 Mal") : t("{n} Mal", { n })}</span></div>
        {/each}
      </section>
    {/if}
    {#if s.since}<p class="dim note">{t("Sitzungen gezählt seit {date}. Ältere Spielzeit steckt nur in der Gesamtzeit.", { date: s.since.toLocaleDateString() })}</p>{/if}
  {/if}
{/if}

<style>
  .tiles { display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: var(--s3); margin-bottom: var(--s4); }
  .tile { background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--depth); padding: var(--s3) var(--s4); display: flex; flex-direction: column; gap: 2px; }
  .tile span { font-size: 13px; color: var(--text-dim); }
  .tile b { font-size: 22px; font-variant-numeric: tabular-nums; }
  .charts { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: var(--s3); }
  .chart { background: var(--bg-card); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--depth); padding: var(--s4); }
  .chart h3 { margin: 0; font-size: 15px; }
  .chart > .dim { margin: 0 0 var(--s4); font-size: 13px; }
  .dim { color: var(--text-dim); }
  .note { font-size: 13px; margin-top: var(--s3); }
  .plot { --bar: #9a76ff; position: relative; height: 150px; display: flex; align-items: flex-end; gap: 2px; padding-bottom: 20px; }
  :global(html:is([data-theme="light"], [data-theme="glass-light"])) .plot { --bar: #7a4cf0; }
  .grid { position: absolute; left: 0; right: 0; height: 1px; background: var(--border); margin-bottom: 20px; pointer-events: none; }
  .col { position: relative; flex: 1; height: 100%; display: flex; flex-direction: column; justify-content: flex-end; align-items: center; }
  .bar { width: min(70%, 28px); background: var(--bar); border-radius: 4px 4px 0 0; transition: opacity 0.15s; }
  .bar.empty { height: 2px !important; background: var(--border); }
  .plot:hover .bar:not(.on):not(.empty) { opacity: 0.55; }
  .lbl { position: absolute; bottom: -20px; font-size: 11px; color: var(--text-faint, var(--text-dim)); }
  .tip { position: absolute; bottom: calc(100% + 4px); white-space: nowrap; background: var(--bg-raised); border: 1px solid var(--border); border-radius: var(--radius-sm); padding: 4px 8px; font-size: 12px; z-index: 2; pointer-events: none; }
  .servers { margin-top: var(--s3); display: flex; flex-direction: column; gap: 6px; }
  .srv { display: flex; justify-content: space-between; font-size: 14px; }
</style>
