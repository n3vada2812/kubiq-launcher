<script lang="ts">
  // "Extras" on the Kubiq Client page: a few checked mods to switch on with one click, like
  // OneClient's add-ons. Installed from Modrinth into the hidden client instance (with their
  // dependencies), removed again with the same switch. Only mods we know work with the client.
  import { t } from "$lib/i18n.svelte";
  import { listInstalledMods, removeMods, type Instance, type ModEntry } from "$lib/api";
  import { installOne } from "$lib/content";
  import { toast } from "$lib/toast.svelte";
  import Icon from "./Icon.svelte";

  let { inst, running, renderer }: { inst: Instance; running: boolean; renderer: "sodium" | "vulkan" } = $props();

  type Extra = { id: string; title: string; text: string; icon: "sliders" | "server" | "sun"; sodiumOnly?: boolean };
  // Modrinth project ids (checked: all have 1.21.11 Fabric versions).
  const EXTRAS: Extra[] = [
    { id: "DOUdJVEm", title: "Controlify", text: "Mit dem Controller spielen, mit Menüs und Vibration.", icon: "sliders" },
    { id: "9eGKb6K1", title: "Simple Voice Chat", text: "In der Nähe miteinander reden, auf Servern, die es auch haben.", icon: "server" },
    { id: "YL57xq9U", title: "Iris Shaders", text: "Shader wie Complementary oder BSL. Kostet FPS.", icon: "sun", sodiumOnly: true },
  ];

  let mods = $state<ModEntry[]>([]);
  let busy = $state<string | null>(null);
  const load = () => listInstalledMods(inst.id).then((m) => (mods = m)).catch(() => {});
  $effect(() => {
    void inst.id;
    load();
  });

  const entry = (e: Extra) => mods.find((m) => m.projectId === e.id);
  const shown = $derived(EXTRAS.filter((e) => !e.sodiumOnly || renderer === "sodium"));

  async function toggle(e: Extra) {
    busy = e.id;
    try {
      const m = entry(e);
      if (m) {
        await removeMods(inst.id, [m.fileName]);
        toast(t("{title} ist aus dem Kubiq Client entfernt.", { title: e.title }));
      } else {
        const deps = await installOne(inst, "mod", e.id);
        toast(t("{title} ist jetzt im Kubiq Client.", { title: e.title }) + (deps.length ? t(" Automatisch dazu: {list}.", { list: deps.join(", ") }) : ""));
      }
      await load();
    } catch (err) {
      toast(String(err), "bad");
    } finally {
      busy = null;
    }
  }
</script>

<section>
  <h3>{t("Extras")}</h3>
  <div class="extras">
    {#each shown as e (e.id)}
      {@const on = !!entry(e)}
      <div class="extra">
        <span class="eicon"><Icon name={e.icon} size={18} /></span>
        <span class="etext"><b>{e.title}</b><span>{t(e.text)}</span></span>
        <label class="switch" title={running ? t("Erst das Spiel schließen.") : on ? t("Entfernen") : t("Hinzufügen")}>
          <input type="checkbox" checked={on} disabled={running || busy !== null} onchange={() => toggle(e)} />
          <span class:spin={busy === e.id}></span>
        </label>
      </div>
    {/each}
  </div>
</section>

<style>
  .extras { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: var(--s2); }
  .extra { display: flex; align-items: center; gap: var(--s3); padding: var(--s3); border-radius: var(--radius); background: var(--bg-card); border: 1px solid var(--border); box-shadow: var(--depth); }
  .eicon { width: 36px; height: 36px; border-radius: var(--radius-sm); background: var(--bg-hover); display: grid; place-items: center; color: var(--text-dim); flex-shrink: 0; }
  .etext { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .etext b { font-size: 14px; }
  .etext span { font-size: 12px; color: var(--text-faint); }
  .switch { position: relative; width: 36px; height: 20px; flex-shrink: 0; cursor: pointer; }
  .switch input { opacity: 0; width: 0; height: 0; position: absolute; }
  .switch span { position: absolute; inset: 0; background: var(--bg-active); border-radius: 999px; transition: background 0.15s; }
  .switch span::after { content: ""; position: absolute; width: 14px; height: 14px; left: 3px; top: 3px; background: white; border-radius: 50%; transition: transform 0.15s var(--ease-out, ease); }
  .switch input:checked + span { background: var(--accent); }
  .switch input:checked + span::after { transform: translateX(16px); }
  .switch input:disabled + span { opacity: 0.5; cursor: not-allowed; }
  .switch span.spin { opacity: 0.6; }
  .switch input:focus-visible + span { outline: 2px solid var(--accent); outline-offset: 2px; }
</style>
