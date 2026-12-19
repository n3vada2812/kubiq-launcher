// /Kubiq-Setup.exe: serves the normal file and counts the download.
import { count, isPerson } from "./_count.js";

export async function onRequest(context) {
  const { request } = context;
  const response = await context.next();
  // Download managers fetch a file in pieces: only the piece that starts at 0 counts.
  const range = request.headers.get("Range");
  const start = !range || /^bytes=0-/.test(range);
  if (request.method === "GET" && response.ok && start && isPerson(request)) count(context, ["download_windows"]);
  return response;
}
