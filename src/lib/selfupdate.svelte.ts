// Kubiq's own update, shared by the sidebar banner and Einstellungen → "Nach Updates suchen".
// Before, both asked the server separately: the settings found 0.8.1 but the banner only
// learned about it after a restart. Now there is one state, and whoever finds it, both show it.
import { checkUpdate, installUpdate, type UpdateInfo, type UpdateProgress } from "$lib/api";
import { listen } from "@tauri-apps/api/event";

export const selfUpdate = $state<{
  info: UpdateInfo | null;
  /** "Später": hides the banner for this version until Kubiq is started again. */
  later: string | null;
  updating: boolean;
  progress: UpdateProgress | null;
}>({ info: null, later: null, updating: false, progress: null });

let listening = false;
function listenProgress() {
  if (listening) return;
  listening = true;
  listen<UpdateProgress>("update-progress", (e) => (selfUpdate.progress = e.payload)).catch(() => {});
}

/** Asks the update server. Returns the new version (or null) and shows the banner again. */
export async function lookForUpdate(): Promise<UpdateInfo | null> {
  const u = await checkUpdate();
  selfUpdate.info = u;
  if (u) selfUpdate.later = null; // asked on purpose: show it even after "Später"
  return u;
}

/** Downloads and installs; Kubiq restarts on success. Throws the error text otherwise. */
export async function installSelfUpdate() {
  listenProgress();
  selfUpdate.updating = true;
  try {
    await installUpdate();
  } catch (e) {
    selfUpdate.updating = false;
    selfUpdate.progress = null;
    throw e;
  }
}
