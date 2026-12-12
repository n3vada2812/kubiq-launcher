// Tiny translation layer. The German UI texts stay the keys (they were the original
// texts, so components still read naturally), and `src/lib/i18n/en.ts` maps each one to
// English. German is therefore always complete; a missing English entry falls back to German.
//
// `t()` reads the reactive `i18n.lang`, so every template that calls it re-renders when the
// language changes: switching in the settings applies at once, no restart.
import { invoke } from "@tauri-apps/api/core";
import { en } from "./i18n/en";

export type Lang = "en" | "de";
/** Setting value. English is the default for everyone; German only when picked in the settings. */
export type LanguageSetting = Lang;

export const i18n = $state<{ lang: Lang }>({ lang: "en" });

/**
 * Translates a German UI text. `{name}` placeholders are filled from `vars`, in both languages:
 * t("Schritt {step} von 2", { step }) → "Step 2 of 2".
 */
export function t(text: string, vars?: Record<string, unknown>): string {
  let out = i18n.lang === "en" ? (en[text] ?? text) : text;
  if (vars) out = out.replace(/\{(\w+)\}/g, (m: string, k: string) => (k in vars ? String(vars[k] ?? "") : m));
  return out;
}

/** Number with the right thousands separator for the current language. */
export function num(n: number): string {
  return n.toLocaleString(i18n.lang === "de" ? "de-DE" : "en-US");
}

/** Date/time locale for toLocaleString & co. */
export function locale(): string {
  return i18n.lang === "de" ? "de-DE" : "en-US";
}

/**
 * Applies the language setting: UI texts switch at once, and Rust is told too, so its
 * progress and error messages come in the same language.
 */
export function applyLanguage(setting: LanguageSetting | string | undefined) {
  const lang: Lang = setting === "de" ? "de" : "en"; // old "auto" values → English
  i18n.lang = lang;
  document.documentElement.lang = lang;
  invoke("set_language", { lang }).catch(() => {});
}
