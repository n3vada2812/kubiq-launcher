// Simple chat filter: replaces the worst words with stars. Not perfect on purpose: friends
// chat with friends, and real problems go through "Report" + the admin page.
// Add words in lower case; matching ignores case and catches simple tricks like "a$$".

const WORDS = [
  // English
  "nigger", "nigga", "faggot", "retard", "kys", "kill yourself",
  // German
  "hurensohn", "missgeburt", "spast", "schwuchtel", "neger", "bring dich um",
];

const LEET: Record<string, string> = { "0": "o", "1": "i", "3": "e", "4": "a", "5": "s", "7": "t", "@": "a", "$": "s", "!": "i" };

function normalize(ch: string): string {
  return LEET[ch] ?? ch.toLowerCase();
}

/** Returns the text with filtered words replaced by * (same length, so nothing shifts). */
export function clean(text: string): string {
  const norm = [...text].map(normalize).join("");
  const out = [...text];
  for (const w of WORDS) {
    let i = norm.indexOf(w);
    while (i !== -1) {
      // Whole words only for short ones ("spast" shouldn't hit inside other words).
      const before = i === 0 || !/[a-zäöüß]/.test(norm[i - 1]);
      const after = i + w.length >= norm.length || !/[a-zäöüß]/.test(norm[i + w.length]);
      if (w.length > 6 || (before && after)) for (let k = i; k < i + w.length; k++) if (out[k] !== " ") out[k] = "*";
      i = norm.indexOf(w, i + 1);
    }
  }
  return out.join("");
}
