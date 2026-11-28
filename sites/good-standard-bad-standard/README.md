# Good Standard, Bad Standard

An independent Astro microsite for developers, agents and Seikika package authors. The catalog consumes Seikika's CLI to assess adoption readiness. Seikika's own workspace and builds have no dependency on this site.

## Build and deploy

Use Node 24, npm and a built Seikika CLI. From a Seikika checkout, build the CLI using the repository's [build instructions](../../AGENTS.md). The site automatically finds `../../target/debug/seikika`. To use another binary, set `SEIKIKA_BIN` to its absolute path.

```sh
cd sites/good-standard-bad-standard
npm ci
npm run dev
```

`npm run build` generates the downloadable Lighthouse recipe, checks scorecard fixtures, scores all entries with Seikika, builds Astro's static output in `dist/`, and verifies machine-readable outputs. Set `SITE_URL` before building to change the canonical origin. The default is the Cloudflare Pages production hostname.

Run `npm run deploy` with Cloudflare Pages access to build and deploy to the existing `good-standard-bad-standard` Pages project. The deployment script explicitly targets its production branch. The project uses direct uploads.

## Maintain the catalog

Add or update one record in [the collection data](src/data/standards.json). Give each record a stable URL slug, a tool name, an actionable standard, applicable languages or technologies, upstream documentation and an adoption prompt. Include a command when a reproducible invocation is available. For a known package, identify its publisher or maintainer, source and installation instructions.

Astro's collection schema validates entries before rendering. The [Seikika scorecard](scoring/seikika.yaml) checks five signals and reports evidence per entry. Its levels describe how much adoption material the catalog contains. The [Lighthouse recipe](public/recipes/lighthouse/README.md) demonstrates a separate scorecard that grades measured software behavior.

Compare coverage against [CodeRabbit's current tool list](https://docs.coderabbit.ai/tools/list) when updating the inventory. The baseline includes both open-source tools and commercial integrations. Each standard is also published in Markdown, JSON and Agent Skills format.
