---
"seikika": minor
"@seikika/astro-report": patch
---

The portal and offline reports share one compiled client in standard builds. The Astro report loads its theme once. Mermaid remains embedded by default. Portal builders can set `SEIKIKA_MERMAID` to `mirror` or `jsdelivr` during `pnpm build` to serve the pinned diagram library separately.
