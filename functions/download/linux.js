// /download/linux: counts, then sends the visitor to the newest AppImage on GitHub
// (too big for Cloudflare Pages). The address comes from the updater's latest.json.
import { count, isPerson } from "../_count.js";

const REPO = "https://github.com/n3vada2812/kubiq-launcher/";

export async function onRequest(context) {
  const { request, env } = context;
  let target = REPO + "releases/latest";
  try {
    const latest = await (await env.ASSETS.fetch(new URL("/updates/latest.json", request.url))).json();
    const url = latest.platforms?.["linux-x86_64"]?.url;
    if (url?.startsWith(REPO)) target = url;
  } catch { /* keep the releases page */ }
  if (request.method === "GET" && isPerson(request)) count(context, ["download_linux"]);
  return new Response(null, { status: 302, headers: { Location: target, "Cache-Control": "no-store" } });
}
