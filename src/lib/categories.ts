// Display names for Modrinth's category tags (Entdecken filter chips). Modrinth only sends
// the tag ("game-mechanics"); English is made from it, German comes from this table.
import { i18n } from "$lib/i18n.svelte";

const DE: Record<string, string> = {
  adventure: "Abenteuer", cursed: "Verflucht", decoration: "Deko", economy: "Wirtschaft", equipment: "Ausrüstung",
  food: "Essen", "game-mechanics": "Spielmechanik", library: "Bibliothek", magic: "Magie", management: "Verwaltung",
  minigame: "Minispiel", mobs: "Mobs", optimization: "Leistung", social: "Sozial", storage: "Lager",
  technology: "Technik", transportation: "Transport", utility: "Werkzeuge", worldgen: "Weltgenerierung",
  challenging: "Herausfordernd", combat: "Kampf", "kitchen-sink": "Von allem etwas", lightweight: "Leicht",
  multiplayer: "Mehrspieler", quests: "Quests", cartoon: "Comic", fantasy: "Fantasy", realistic: "Realistisch",
  "semi-realistic": "Halb-realistisch", "vanilla-like": "Wie Vanilla", modded: "Für Mods", simplistic: "Schlicht",
  themed: "Thema", tweaks: "Verbesserungen", atmosphere: "Atmosphäre", bloom: "Leuchten",
  "colored-lighting": "Farbiges Licht", foliage: "Pflanzen", "path-tracing": "Path Tracing", pbr: "PBR",
  reflections: "Spiegelungen", shadows: "Schatten", audio: "Sound", blocks: "Blöcke", "core-shaders": "Core-Shader",
  entities: "Wesen", environment: "Umgebung", fonts: "Schriften", gui: "Menüs", items: "Gegenstände",
  locale: "Sprache", models: "Modelle", high: "Hoch", low: "Niedrig", medium: "Mittel", potato: "Schwacher PC",
  screenshot: "Nur Screenshots",
};

const HEADERS_DE: Record<string, string> = {
  categories: "Kategorien", features: "Merkmale", resolutions: "Auflösung", "performance impact": "Leistungsbedarf",
};

export function categoryLabel(tag: string): string {
  if (i18n.lang === "de" && DE[tag]) return DE[tag];
  if (/^\d/.test(tag)) return tag; // resolutions like "16x"
  const words = tag.replace(/-/g, " ");
  return tag === "pbr" ? "PBR" : words.charAt(0).toUpperCase() + words.slice(1);
}

export function headerLabel(header: string): string {
  if (i18n.lang === "de" && HEADERS_DE[header]) return HEADERS_DE[header];
  return header.charAt(0).toUpperCase() + header.slice(1);
}
