// Private download + launcher counter. Only adds 1 to "this thing, this day" in the D1 table
// `stats`: no IP, no id, no cookie, nothing about who it was. Shown on /admin ("Numbers").

const BOT = /bot|crawl|spider|slurp|preview|curl|wget|python|facebookexternalhit|monitor/i;

/** Link previews and crawlers are not downloads. */
export function isPerson(request) {
  const ua = request.headers.get("User-Agent") || "";
  return ua !== "" && !BOT.test(ua);
}

/** Runs after the answer is on its way, and a broken counter never breaks a download or an update. */
export function count(context, names) {
  if (!names.length || !context.env.DB) return;
  const day = new Date().toISOString().slice(0, 10); // UTC
  const add = context.env.DB.prepare("INSERT INTO stats (day, name, n) VALUES (?, ?, 1) ON CONFLICT (day, name) DO UPDATE SET n = n + 1");
  context.waitUntil(context.env.DB.batch(names.map((n) => add.bind(day, n))).catch((e) => console.error("counter", e)));
}
