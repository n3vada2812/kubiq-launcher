// Shared by news.html and admin.html: talks to the Kubiq social server (Cloudflare Worker).
// The session token comes from the Friends page sign-in (one-time code from the launcher) and
// lives in this browser's localStorage. Every bit of text goes into the page via textContent,
// never as HTML, so posts and comments can't inject markup.

const API = "https://kubiq-social.fluke7uk3.workers.dev";
const TOKEN_KEY = "kubiq.social.token";
let token = localStorage.getItem(TOKEN_KEY);

function el(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === "class") e.className = v;
    else if (k.startsWith("on")) e.addEventListener(k.slice(2), v);
    else if (v !== false && v != null) e.setAttribute(k, v === true ? "" : v);
  }
  for (const k of kids.flat()) if (k != null && k !== false) e.append(k instanceof Node ? k : String(k));
  return e;
}

function ago(ms) {
  const s = Math.max(0, (Date.now() - ms) / 1000);
  if (s < 60) return "just now";
  if (s < 3600) return Math.floor(s / 60) + " min ago";
  if (s < 86400) return Math.floor(s / 3600) + " h ago";
  const d = Math.floor(s / 86400);
  if (d === 1) return "yesterday";
  if (d < 14) return d + " days ago";
  return new Date(ms).toLocaleDateString("en", { day: "numeric", month: "short", year: "numeric" });
}

async function api(path, init = {}) {
  const r = await fetch(API + path, {
    ...init,
    headers: { "Content-Type": "application/json", ...(token ? { Authorization: "Bearer " + token } : {}) },
  });
  const data = await r.json().catch(() => ({}));
  if (r.status === 401 && token) {
    token = null;
    localStorage.removeItem(TOKEN_KEY);
  }
  if (!r.ok) throw new Error(data.message || "Something went wrong.");
  return data;
}

/** Who is signed in here (null if nobody). A "#code=…" from the launcher signs this browser in first. */
async function whoAmI() {
  const m = location.hash.match(/code=([A-Za-z0-9 -]+)/);
  if (m) {
    history.replaceState(null, "", location.pathname);
    try {
      const r = await fetch(API + "/auth/link/redeem", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ code: m[1] }) });
      const data = await r.json();
      if (r.ok) { token = data.token; localStorage.setItem(TOKEN_KEY, token); }
    } catch { /* fall back to the stored session */ }
  }
  if (!token) return null;
  try { return await api("/me"); } catch { return null; }
}

const TAG_LABEL = { news: "News", update: "Update", event: "Event" };

// Inline: **bold** and https links. Everything else stays plain text.
function inline(text) {
  const out = [];
  const re = /\*\*(.+?)\*\*|(https:\/\/[^\s<>()]+[^\s<>().,!?:;])/g;
  let last = 0, m;
  while ((m = re.exec(text))) {
    if (m.index > last) out.push(text.slice(last, m.index));
    if (m[1]) out.push(el("strong", {}, m[1]));
    else out.push(el("a", { href: m[2], target: "_blank", rel: "noopener noreferrer nofollow" }, m[2]));
    last = re.lastIndex;
  }
  if (last < text.length) out.push(text.slice(last));
  return out;
}

/** Post body → paragraphs, "- " lists, "## " headings. */
function renderBody(text) {
  const frag = document.createDocumentFragment();
  // Line by line, so "## Heading" right above a list (no empty line between) still works.
  // Runs of "- " lines become one list, other lines join into a paragraph until an empty line.
  let ul = null, para = null;
  for (const line of text.replace(/\r/g, "").split("\n")) {
    if (!line.trim()) { ul = para = null; continue; }
    if (/^\s*[-*] /.test(line)) {
      para = null;
      if (!ul) frag.append((ul = el("ul")));
      ul.append(el("li", {}, inline(line.replace(/^\s*[-*] /, ""))));
    } else if (line.startsWith("## ")) {
      ul = para = null;
      frag.append(el("h3", {}, inline(line.slice(3))));
    } else {
      ul = null;
      if (para) para.append(el("br")); else frag.append((para = el("p")));
      para.append(...inline(line));
    }
  }
  return frag;
}

function shake(e) {
  e.classList.remove("shake");
  void e.offsetWidth;
  e.classList.add("shake");
}

// Stand-in for posts without a cover picture: the flat purple plate with a block grid from the
// home page, with the kind of post written on it. cls = extra class for the spot it sits in.
function coverArt(tag, cls) {
  return el("div", { class: "art " + (cls || ""), "aria-hidden": "true" }, el("span", {}, TAG_LABEL[tag] || "News"));
}
