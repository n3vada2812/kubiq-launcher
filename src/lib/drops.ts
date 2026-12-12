// Minecraft's big updates ("drops") with their names, and a look for each one: the block
// island on version cards and instance covers gets the update's colors and a typical prop
// (cherry tree for Trails & Tales, copper for The Copper Age …). Kubiq draws these itself:
// no artwork from Mojang (copyright, and Kubiq must never look like an official product).
// Flat colors only, no green (green is kept for the mod check). Backgrounds stay in cool hues
// that sit well next to the brand purple; the update shows through the accent blocks.

export type Prop = "tree" | "crystal" | "pillar" | "none";

export interface Drop {
  /** Update name as Mojang calls it. Proper names, not translated. */
  name: string;
  /** Background hue of the cover. */
  hue: number;
  /** [top, left, right] colors of the accent blocks (leaves, copper, crystals …). */
  accent: [string, string, string];
  prop: Prop;
}

const D = (name: string, hue: number, accent: [string, string, string], prop: Prop): Drop => ({ name, hue, accent, prop });

// Most specific first: "1.21.11" must match before "1.21".
const TABLE: [string, Drop][] = [
  ["26.2", D("Chaos Cubed", 300, ["#ff9ec7", "#e06aa0", "#b84d7f"], "crystal")],
  ["26.1", D("Tiny Takeover", 214, ["#ffe08a", "#e6b84f", "#bf9035"], "tree")],
  ["1.21.11", D("Mounts of Mayhem", 262, ["#d8a07a", "#b07650", "#8a5638"], "pillar")],
  ["1.21.10", D("The Copper Age", 228, ["#f0a070", "#c8774a", "#9c5634"], "pillar")],
  ["1.21.9", D("The Copper Age", 228, ["#f0a070", "#c8774a", "#9c5634"], "pillar")],
  ["1.21.8", D("Chase the Skies", 205, ["#bfe3ff", "#8cc2ef", "#619bcc"], "crystal")],
  ["1.21.7", D("Chase the Skies", 205, ["#bfe3ff", "#8cc2ef", "#619bcc"], "crystal")],
  ["1.21.6", D("Chase the Skies", 205, ["#bfe3ff", "#8cc2ef", "#619bcc"], "crystal")],
  ["1.21.5", D("Spring to Life", 334, ["#ffc2d6", "#eb93b2", "#c56c8d"], "tree")],
  ["1.21.4", D("The Garden Awakens", 260, ["#d9d4e6", "#aaa3bd", "#7f7894"], "tree")],
  ["1.21.3", D("Bundles of Bravery", 286, ["#d3a6ff", "#a879db", "#8256b5"], "crystal")],
  ["1.21.2", D("Bundles of Bravery", 286, ["#d3a6ff", "#a879db", "#8256b5"], "crystal")],
  ["1.21", D("Tricky Trials", 250, ["#e89a6a", "#bd7346", "#94552f"], "pillar")],
  ["1.20", D("Trails & Tales", 322, ["#ffb7d5", "#ec8db8", "#c96a95"], "tree")],
  ["1.19", D("The Wild Update", 214, ["#7fb4d6", "#5a8db0", "#3f6c8c"], "tree")],
  ["1.18", D("Caves & Cliffs: Part II", 200, ["#a9d8ff", "#7fb3e0", "#5a8cbb"], "pillar")],
  ["1.17", D("Caves & Cliffs: Part I", 274, ["#c9a6ff", "#9f7be0", "#7b58bb"], "crystal")],
  ["1.16", D("Nether Update", 358, ["#ff7a6a", "#d4514a", "#a83a36"], "pillar")],
  ["1.15", D("Buzzy Bees", 228, ["#ffd36b", "#e0ab3d", "#b8862a"], "tree")],
  ["1.14", D("Village & Pillage", 250, ["#d9b48a", "#b08c64", "#8a6b48"], "pillar")],
  ["1.13", D("Update Aquatic", 200, ["#8fd3f0", "#5fadd6", "#3f88b0"], "crystal")],
  ["1.12", D("World of Color", 300, ["#ff9ad5", "#9ad0ff", "#c9a6ff"], "pillar")],
  ["1.11", D("Exploration Update", 250, ["#c9c3e0", "#a19bbd", "#7c7699"], "pillar")],
  ["1.10", D("Frostburn Update", 210, ["#d8f0ff", "#a9d2ef", "#80aed1"], "crystal")],
  ["1.9", D("Combat Update", 265, ["#d0c4ff", "#a597e0", "#7e70bb"], "crystal")],
  ["1.8", D("Bountiful Update", 245, ["#c9c9e6", "#a0a0c4", "#7b7ba0"], "pillar")],
  ["1.7", D("The Update that Changed the World", 255, ["#bcd0ff", "#91a8e0", "#6d84bb"], "tree")],
];

/** The update a Minecraft version belongs to, or null (snapshots, very old or unknown versions). */
export function dropFor(version: string | null | undefined): Drop | null {
  if (!version) return null;
  for (const [prefix, drop] of TABLE) {
    if (version === prefix || version.startsWith(prefix + ".")) return drop;
  }
  return null;
}

/** All updates, newest first, each once (for the "Versionen" page). */
export function allDrops(): { prefix: string; drop: Drop }[] {
  const seen = new Set<string>();
  const out: { prefix: string; drop: Drop }[] = [];
  for (const [prefix, drop] of TABLE) {
    if (seen.has(drop.name)) continue;
    seen.add(drop.name);
    out.push({ prefix, drop });
  }
  return out;
}

/** Same update? ("1.21.9" and "1.21.10" are both The Copper Age.) */
export const sameDrop = (version: string, drop: Drop) => dropFor(version)?.name === drop.name;

export interface About {
  /** German key, shown with t(). Our own short words, not Mojang's texts. */
  text: string;
  /** German keys too. */
  tags: string[];
  /** Version most mods exist for, if this update is a popular one for modding. */
  modded?: string;
}

// Only updates we can describe for sure; newer ones show just their name and versions.
export const ABOUT: Record<string, About> = {
  "Mounts of Mayhem": { text: "Speere als neue Waffe, reitbare Nautilusse und Zombie-Reiter auf Pferden.", tags: ["Kampf", "Mobs"] },
  "The Copper Age": { text: "Kupfergolems, die Kisten sortieren, Werkzeuge und Rüstung aus Kupfer, Regale zum Ausstellen.", tags: ["Bauen", "Technik", "Mobs"] },
  "Chase the Skies": { text: "Glückliche Ghasts zum Reiten durch die Luft, Leinen für mehr Tiere und ein Locator-Balken für Freunde.", tags: ["Erkundung", "Mobs", "Mehrspieler"] },
  "Spring to Life": { text: "Tiere in Varianten je nach Klima, fallende Blätter, Glühwürmchen und neue Pflanzen.", tags: ["Natur", "Mobs"] },
  "The Garden Awakens": { text: "Der blasse Garten mit dem Knarzer, einem Wächter, der sich nur bewegt, wenn du wegschaust.", tags: ["Erkundung", "Mobs", "Bauen"] },
  "Bundles of Bravery": { text: "Bündel zum Sortieren im Inventar, Bündel in allen Farben und viele Feinschliffe.", tags: ["Inventar"] },
  "Tricky Trials": { text: "Prüfungskammern mit Tresoren, der Breeze, der Streitkolben als Waffe und der Crafter für Automatik.", tags: ["Kampf", "Technik", "Erkundung"], modded: "1.21.1" },
  "Trails & Tales": { text: "Kirschblüten-Wälder, Archäologie mit Pinsel, Kamele, Sniffer und Rüstungsverzierungen.", tags: ["Erkundung", "Bauen", "Natur"], modded: "1.20.1" },
  "The Wild Update": { text: "Die Tiefe Dunkelheit mit dem Wächter, Mangroven-Sümpfe, Frösche und Allays.", tags: ["Erkundung", "Mobs"], modded: "1.19.2" },
  "Caves & Cliffs: Part II": { text: "Die Welt wird höher und tiefer: riesige Höhlen, hohe Berge und neue Erzverteilung.", tags: ["Erkundung", "Höhlen"], modded: "1.18.2" },
  "Caves & Cliffs: Part I": { text: "Kupfer, Amethyst, Axolotl, Ziegen und Tropfstein.", tags: ["Höhlen", "Bauen", "Mobs"] },
  "Nether Update": { text: "Neue Nether-Biome, Piglins, Bastionen und Netherit als beste Ausrüstung.", tags: ["Nether", "Kampf"], modded: "1.16.5" },
  "Buzzy Bees": { text: "Bienen, Bienennester und Honig, mit dem sich auch Redstone bauen lässt.", tags: ["Natur", "Mobs"] },
  "Village & Pillage": { text: "Dörfer neu gebaut, Berufe für Dorfbewohner, Plünderer-Überfälle und viele neue Blöcke.", tags: ["Mobs", "Bauen", "Kampf"] },
  "Update Aquatic": { text: "Lebendige Ozeane mit Korallen, Schiffswracks, Delfinen und dem Dreizack.", tags: ["Unterwasser", "Erkundung"] },
  "World of Color": { text: "Glasierte Keramik, Beton in 16 Farben und Errungenschaften als Fortschritte.", tags: ["Bauen"], modded: "1.12.2" },
  "Exploration Update": { text: "Waldanwesen, Kartografen mit Schatzkarten, Totem der Unsterblichkeit.", tags: ["Erkundung", "Kampf"] },
  "Frostburn Update": { text: "Eisbären, Magmablöcke und Fossilien im Untergrund.", tags: ["Natur", "Mobs"] },
  "Combat Update": { text: "Neuer Kampf mit Abklingzeit, zweite Hand, Schild und das End wird größer.", tags: ["Kampf", "Erkundung"] },
  "Bountiful Update": { text: "Ozeanmonumente, neue Gesteinsarten, Rüstungsständer und Banner.", tags: ["Bauen", "Erkundung"], modded: "1.8.9" },
  "The Update that Changed the World": { text: "Viele neue Biome und eine neue Weltgenerierung.", tags: ["Erkundung", "Natur"], modded: "1.7.10" },
};
