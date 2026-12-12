// Turns Modrinth's Markdown descriptions into HTML that is safe to show inside Kubiq.
//
// Why sanitize: descriptions are written by mod authors (strangers). Raw HTML in them could
// contain <script> or onclick=… and would then run inside Kubiq, where page code can call our
// Rust commands. DOMPurify strips everything that can run code; we additionally drop iframes,
// forms and styles. Links are opened in the normal browser by the component (see ProjectView).
import { marked } from "marked";
import DOMPurify from "dompurify";

export function renderMarkdown(md: string): string {
  const html = marked.parse(md, { async: false, gfm: true, breaks: false }) as string;
  return DOMPurify.sanitize(html, {
    FORBID_TAGS: ["iframe", "form", "input", "button", "style", "object", "embed", "script"],
    FORBID_ATTR: ["style", "srcset"],
  });
}
