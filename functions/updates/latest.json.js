// /updates/latest.json: the file every launcher asks for on start and every 6 hours.
// The launcher itself says what to count (header X-Kubiq-Count, see src-tauri/src/updater.rs):
// "day" = its first check today, "month" = first this month, "new" = first ever. So we can
// count launchers without being able to tell them apart.
import { count } from "../_count.js";

const NAMES = { day: "active_day", month: "active_month", new: "launcher_new" };

export async function onRequest(context) {
  const { request } = context;
  const response = await context.next();
  if (request.method === "GET" && (response.ok || response.status === 304)) {
    const header = request.headers.get("X-Kubiq-Count");
    if (header !== null) {
      const said = new Set(header.split(","));
      count(context, Object.keys(NAMES).filter((k) => said.has(k)).map((k) => NAMES[k]));
    } else if (!request.headers.has("Sec-Fetch-Mode") && /tauri/i.test(request.headers.get("User-Agent") || "")) {
      // Launchers before 0.14.1 don't send the header: only the raw number of checks.
      count(context, ["check_old"]);
    }
  }
  return response;
}
