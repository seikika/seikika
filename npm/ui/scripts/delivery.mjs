import { createHash } from "node:crypto";

// The operator chooses a provider at build time. No snapshot, request or environment URL
// can nominate a script. Both external modes pin the file from the installed npm package.
export function mermaidDelivery(mode = "embedded", version, bytes) {
  if (!["embedded", "mirror", "jsdelivr"].includes(mode)) throw new Error("SEIKIKA_MERMAID must be embedded, mirror or jsdelivr");
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new Error("Expected an exact Mermaid release");
  const integrity = "sha384-" + createHash("sha384").update(bytes).digest("base64");
  const origin = mode === "jsdelivr" ? "https://cdn.jsdelivr.net/npm" : "/vendor";
  const src = origin + "/mermaid@" + version + "/dist/mermaid.min.js";
  const script = mode === "embedded" ? null :
    `<script src="${src}" integrity="${integrity}" crossorigin="anonymous" referrerpolicy="no-referrer"></script>`;
  // An opaque frame uses CORS even for a same-site mirror. Allow just this hash off site.
  const hash = mode === "jsdelivr" ? ` '${integrity}'` : "";
  const policy = `default-src 'none'; script-src 'self'${hash}; style-src 'unsafe-inline'; img-src data:; frame-ancestors 'self'; sandbox allow-scripts`;
  return { script, policy };
}
