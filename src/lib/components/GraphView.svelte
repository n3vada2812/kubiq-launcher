<script lang="ts">
  import { t } from "$lib/i18n.svelte";
  // "Abhängigkeiten": every mod is a dot, a line means "needs". Mods that many others need
  // (libraries like Fabric API) are big and end up in the middle. Red dashed lines are
  // conflicts, red/orange dots have problems in the mod check. Hover = show neighbours,
  // click = details, mouse wheel = zoom, drag = move.
  //
  // Layout: a small "force" simulation – lines pull connected dots together, all dots push
  // each other apart. Computed once when the window opens (fast enough for a few hundred mods).
  import { checkMods, modGraph, type GraphMod, type Instance, type ModStatus } from "$lib/api";
  import Icon from "./Icon.svelte";

  let { instance, onClose }: { instance: Instance; onClose: () => void } = $props();

  type Node = { m: GraphMod; x: number; y: number; vx: number; vy: number; r: number; status: ModStatus | undefined; neededBy: string[] };
  let nodes = $state<Node[]>([]);
  let error = $state("");
  let hover = $state<string | null>(null);
  let selected = $state<string | null>(null);
  let view = $state({ x: 0, y: 0, k: 1 }); // pan + zoom

  const byFile = $derived(new Map(nodes.map((n) => [n.m.fileName, n])));
  const edges = $derived(
    nodes.flatMap((n) => [
      ...n.m.requires.filter((r) => byFile.has(r)).map((r) => ({ a: n, b: byFile.get(r)!, conflict: false })),
      ...n.m.conflicts.filter((r) => byFile.has(r)).map((r) => ({ a: n, b: byFile.get(r)!, conflict: true })),
    ]),
  );
  const focus = $derived(hover ?? selected);
  const neighbours = $derived.by(() => {
    const n = focus ? byFile.get(focus) : null;
    return new Set(n ? [n.m.fileName, ...n.m.requires, ...n.m.conflicts, ...n.neededBy] : []);
  });

  function layout(mods: GraphMod[], status: Record<string, ModStatus>): Node[] {
    const enabled = mods.filter((m) => m.enabled);
    const neededBy = new Map<string, string[]>();
    for (const m of enabled) for (const r of m.requires) neededBy.set(r, [...(neededBy.get(r) ?? []), m.fileName]);
    const list: Node[] = enabled.map((m, i) => {
      const a = i * 2.39996; // golden angle: an even spiral as starting point
      const d = 20 * Math.sqrt(i + 1);
      const deg = neededBy.get(m.fileName)?.length ?? 0;
      return { m, x: Math.cos(a) * d, y: Math.sin(a) * d, vx: 0, vy: 0, r: 5 + Math.min(16, Math.sqrt(deg) * 3.2), status: status[m.fileName], neededBy: neededBy.get(m.fileName) ?? [] };
    });
    const idx = new Map(list.map((n, i) => [n.m.fileName, i]));
    const links = list.flatMap((n, i) => [...n.m.requires, ...n.m.conflicts].filter((r) => idx.has(r)).map((r) => [i, idx.get(r)!] as const));
    for (let step = 0; step < 320; step++) {
      const heat = 1 - step / 320;
      for (let i = 0; i < list.length; i++) {
        for (let j = i + 1; j < list.length; j++) {
          const a = list[i], b = list[j];
          let dx = a.x - b.x, dy = a.y - b.y;
          const d2 = Math.max(dx * dx + dy * dy, 25);
          const f = 900 / d2;
          dx *= f; dy *= f;
          a.vx += dx; a.vy += dy; b.vx -= dx; b.vy -= dy;
        }
      }
      for (const [i, j] of links) {
        const a = list[i], b = list[j];
        const dx = b.x - a.x, dy = b.y - a.y;
        const d = Math.sqrt(dx * dx + dy * dy) || 1;
        const f = (d - 60) * 0.02;
        a.vx += (dx / d) * f; a.vy += (dy / d) * f; b.vx -= (dx / d) * f; b.vy -= (dy / d) * f;
      }
      for (const n of list) {
        n.vx -= n.x * 0.015; n.vy -= n.y * 0.015; // pull to the middle, so lone mods don't drift off
        n.x += Math.max(-12, Math.min(12, n.vx)) * heat;
        n.y += Math.max(-12, Math.min(12, n.vy)) * heat;
        n.vx *= 0.5; n.vy *= 0.5;
      }
    }
    return list;
  }

  // svelte-ignore state_referenced_locally
  Promise.all([modGraph(instance.id), checkMods(instance.id).catch(() => [])])
    .then(([g, reports]) => {
      const status = Object.fromEntries(reports.map((r) => [r.fileName, r.status]));
      nodes = layout(g, status);
      if (nodes.length) {
        // Fit all dots into the window. Dots and labels keep a readable size on screen (see "px").
        const xs = nodes.map((n) => n.x), ys = nodes.map((n) => n.y);
        const [x0, x1, y0, y1] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
        const w = x1 - x0 + 120, h = y1 - y0 + 120;
        view = { x: -(x0 + x1) / 2, y: -(y0 + y1) / 2, k: Math.min(1.6, 960 / w, 600 / h) };
      }
    })
    .catch((e) => (error = String(e)));

  function color(n: Node) {
    if (n.status === "error") return "var(--danger)";
    if (n.status === "warn") return "var(--warn)";
    return n.neededBy.length > 2 ? "var(--accent)" : "#8a7db3";
  }

  // Pan with the mouse, zoom with the wheel (around the cursor).
  let drag: { x: number; y: number } | null = null;
  function wheel(e: WheelEvent) {
    e.preventDefault();
    view.k = Math.max(0.2, Math.min(4, view.k * (e.deltaY < 0 ? 1.12 : 1 / 1.12)));
  }

  /** n screen pixels in graph units, so dots/labels don't shrink to specks when zoomed out. */
  const px = (n: number) => n / view.k;
  const size = (nd: Node) => Math.max(nd.r, px(6));

  const sel = $derived(selected ? byFile.get(selected) : null);
  const nameOf = (f: string) => byFile.get(f)?.m.name ?? f.replace(/\.jar$/, "");
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} onmouseup={() => (drag = null)} />

<div class="overlay">
  <button class="backdrop" aria-label={t("Schließen")} onclick={onClose}></button>
  <div class="dialog">
    <div class="head">
      <div>
        <h2>{t("Abhängigkeiten")}</h2>
        <p class="hint">{t("{length} Mods · groß = von vielen gebraucht · rot gestrichelt = Konflikt", { length: nodes.length })}</p>
      </div>
      <button class="icon-btn" aria-label={t("Schließen")} onclick={onClose}><Icon name="close" /></button>
    </div>

    {#if error}
      <div class="err">{error}</div>
    {:else}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="canvas"
        onwheel={wheel}
        onmousedown={(e) => (drag = { x: e.clientX, y: e.clientY })}
        onmousemove={(e) => {
          if (!drag) return;
          view.x += (e.clientX - drag.x) / view.k;
          view.y += (e.clientY - drag.y) / view.k;
          drag = { x: e.clientX, y: e.clientY };
        }}
      >
        {#if !nodes.length}<p class="hint loading">{t("Lese die Mods …")}</p>{/if}
        <svg viewBox="-480 -300 960 600" aria-hidden="true">
          <g transform="scale({view.k}) translate({view.x} {view.y})">
            {#each edges as e, i (i)}
              <line
                x1={e.a.x} y1={e.a.y} x2={e.b.x} y2={e.b.y} stroke-width={px(e.conflict ? 1.6 : 1.3)}
                class:conflict={e.conflict}
                class:dim={focus && !(neighbours.has(e.a.m.fileName) && neighbours.has(e.b.m.fileName) && (e.a.m.fileName === focus || e.b.m.fileName === focus))}
              />
            {/each}
            {#each nodes as n (n.m.fileName)}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <g
                class="node"
                class:dim={focus && !neighbours.has(n.m.fileName)}
                transform="translate({n.x} {n.y})"
                onmouseenter={() => (hover = n.m.fileName)}
                onmouseleave={() => (hover = null)}
                onclick={() => (selected = selected === n.m.fileName ? null : n.m.fileName)}
              >
                <rect x={-size(n)} y={-size(n)} width={size(n) * 2} height={size(n) * 2} rx={size(n) * 0.35} fill={color(n)} class:sel={selected === n.m.fileName} />
                {#if n.r > 10 || neighbours.has(n.m.fileName)}
                  <text y={size(n) + px(13)} font-size={px(12)} stroke-width={px(3)}>{n.m.name}</text>
                {/if}
              </g>
            {/each}
          </g>
        </svg>

        {#if sel}
          <div class="info">
            <b>{sel.m.name}</b>
            {#if sel.m.requires.length}<div><span>{t("Braucht")}</span> {sel.m.requires.map(nameOf).join(", ")}</div>{/if}
            {#if sel.neededBy.length}<div><span>{t("Gebraucht von")}</span> {sel.neededBy.map(nameOf).join(", ")}</div>{/if}
            {#if sel.m.conflicts.length}<div class="bad"><span>{t("Konflikt mit")}</span> {sel.m.conflicts.map(nameOf).join(", ")}</div>{/if}
            {#if !sel.m.requires.length && !sel.neededBy.length && !sel.m.conflicts.length}<div><span>{t("Steht für sich allein.")}</span></div>{/if}
          </div>
        {/if}
      </div>
    {/if}
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; display: grid; place-items: center; z-index: 60; }
  .backdrop { position: absolute; inset: 0; background: rgb(0 0 0 / 0.6); cursor: default; }
  .dialog { position: relative; width: min(1100px, calc(100vw - 32px)); height: min(760px, calc(100dvh - 48px)); background: var(--bg-raised); border: 1px solid var(--border); padding: var(--s5); display: flex; flex-direction: column; gap: var(--s3); }
  .head { display: flex; justify-content: space-between; align-items: flex-start; }
  h2 { margin: 0; font-size: 18px; }
  .hint { margin: 0; color: var(--text-dim); font-size: 13px; }
  .err { background: var(--danger-tint); color: var(--danger-text); padding: var(--s3) var(--s4); border-radius: var(--radius); }

  .canvas { position: relative; flex: 1; min-height: 0; background: var(--bg-field); border-radius: var(--radius); overflow: hidden; cursor: grab; user-select: none; }
  .canvas:active { cursor: grabbing; }
  .loading { position: absolute; inset: 0; display: grid; place-items: center; }
  svg { width: 100%; height: 100%; display: block; }
  line { stroke: #4a4163; transition: opacity 0.15s; }
  line.conflict { stroke: var(--danger); stroke-dasharray: 5 4; }
  .node { cursor: pointer; transition: opacity 0.15s; }
  .node rect { stroke: var(--bg); stroke-width: 2; vector-effect: non-scaling-stroke; }
  .node rect.sel { stroke: #fff; }
  .node text { fill: var(--text); text-anchor: middle; pointer-events: none; paint-order: stroke; stroke: var(--bg); }
  .dim { opacity: 0.12; }

  .info { position: absolute; left: var(--s3); bottom: var(--s3); max-width: 420px; background: var(--bg-raised); border: 1px solid var(--border); border-radius: var(--radius); padding: var(--s3) var(--s4); display: flex; flex-direction: column; gap: var(--s1); font-size: 13px; cursor: default; }
  .info b { font-family: var(--font-display); font-size: 16px; }
  .info span { color: var(--text-faint); font-weight: 600; margin-right: var(--s1); }
  .info .bad { color: var(--danger-text); }
</style>
