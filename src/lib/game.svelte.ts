import { t } from "$lib/i18n.svelte";
// Live state of every instance (preparing / running / crashed ...) plus its log.
// Filled by events from Rust, read by the cards and the log window.

import { listen } from "@tauri-apps/api/event";
import type { GameLogEvent, GameStateEvent, GameStateName, LaunchProgressEvent } from "./api";

export interface InstanceRun {
  state: GameStateName;
  stage: string;
  done: number;
  total: number;
  message: string | null;
  code: number | null;
  log: string[];
}

const MAX_LOG_LINES = 2000;

export const runs = $state<Record<string, InstanceRun>>({});

function get(id: string): InstanceRun {
  runs[id] ??= { state: "stopped", stage: "", done: 0, total: 0, message: null, code: null, log: [] };
  return runs[id];
}

let started = false;

/** Call once at app start. */
export function startListening() {
  if (started) return;
  started = true;

  listen<LaunchProgressEvent>("launch-progress", ({ payload: p }) => {
    const run = get(p.instanceId);
    run.stage = p.stage;
    run.done = p.done;
    run.total = p.total;
  });

  listen<GameStateEvent>("game-state", ({ payload: p }) => {
    const run = get(p.instanceId);
    if (p.state === "preparing" || p.state === "warm") {
      // New launch: start with a fresh log.
      run.log = [];
      run.stage = t("Starte …");
      run.done = run.total = 0;
    }
    run.state = p.state;
    run.message = p.message;
    run.code = p.code;
  });

  listen<GameLogEvent>("game-log", ({ payload: p }) => {
    const run = get(p.instanceId);
    run.log.push(p.line);
    if (run.log.length > MAX_LOG_LINES) run.log.splice(0, run.log.length - MAX_LOG_LINES);
  });
}
