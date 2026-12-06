# Brand and homepage design for Seikika

*Status:* Calibration identity and lifecycle walkthroughs implemented in the public Astro site. The site chrome accent is the shared kit token `color.accent` (`#2f5d8a` on paper, `#8fbbe6` on dark panels). The mark and the calibration illustration keep their painted checkpoint.

Choose **Calibration**. A reference line and one changed result tie the mark to the product: compare what happened in this change with a baseline the team established. Carry that same idea from the favicon to a larger editorial illustration. Lead the homepage with the repository workflow and show how the same evidence becomes useful across repositories.

![Calibration, Ledger and Lattice marks and palettes](brand/directions.svg)

## Practice and positioning

The working persona is an identity designer for developer infrastructure. Observe how engineers choose tools, trace the product claim to a mechanic, sketch alternative marks, test the system at favicon and page scale, then give maintainers assets and operating rules. Use Design Council's discover, define, develop and deliver cycle to keep a first idea provisional. Mozilla's documented flag, wordmark and other visual elements demonstrate how a meaningful symbol can extend beyond a header.

The primary visitor maintains a repo and wants to catch a regression without replacing the existing toolchain. The alternative is a check script or a CI gate for each tool. Seikika makes a saved finding baseline and comparisons across checks available in one report. The secondary visitor maintains engineering standards across repositories and wants to follow a score or ownership assertion back to its source. A catalog alone can list the assertion. The evaluation question is whether the evidence Seikika shows is enough to decide what to investigate or fix.

| Reference | Observed approach | Application |
| --- | --- | --- |
| Astro | Names the framework category, offers an immediate start, then shows use cases. | State CLI plus developer portal in the first paragraph. |
| Biome | Pairs a simple scope statement with an example of the software at work. | Use one recognizable result with a trail to reproduce it. |
| Bun | Makes the exact command and benchmark conditions available beside its claim. | Quote real output and label the practice setup. Use the quickstart for prerequisites and versions. |
| Backstage | Gives the catalog a concrete job in ownership and discovery. | Frame the portal around an ownership decision. |
| Port | Uses short entry actions and puts the demo within reach of the pitch. | Offer a self-guided report and public snapshot for evaluation. |
| Postman | Leads with a category and routes different visitors to product surfaces. | Distinguish local use and cross-repository evaluation by the action each visitor can take. |

These are observations from public pages and docs. The review did not compare conversion or establish product performance.

## Japanese-language inspiration

The Physical Society of Japan gives 正規化 the reading せいきか and the English gloss “normalization” in its domain. Treat that as the design prompt of bringing observations into a comparable form. The reference line and exception do that work visually. The Digital Agency's design system gives a separate, concrete reference for role-based type and deliberate whitespace. That source informs layout discipline. Use Latin “Seikika” as the wordmark, keep the Japanese spelling in the research rationale, and use no borrowed seals, crests or invented characters.

## Three directions

| Direction | Mark and palette | Homepage concept | Assessment |
| --- | --- | --- | --- |
| Calibration | Three bands and a square checkpoint. Ink `#1e211e`, vermilion `#b93825`, paper `#f5f2e9`. | An editorial tool illustration and one regression teach the baseline. | Works as a monochrome mark. Best fit for repo-first adoption and the product's comparison mechanic. |
| Ledger | A bound page with a tab and ruled rows. Indigo `#192c65`, amber `#e7a83f`, mist `#ebedf6`. | A scorecard dossier leads with multi-repo evidence. | Credible for a portal audience. The favicon's finer rules and first-visit adoption path are weaker. |
| Lattice | Four linked tiles with one emphasized source. Pine `#17342e`, jade `#216f5a`, porcelain `#edf5ef`. | Show connectors joining inputs across a catalog. | Conveys the integration architecture. The founding problem needs more explanation, and the mark is less distinct among platform tools. |

## Calibration brand kit

- **Mark and lockup**. Use the three-band mark beside the wordmark or on its own in small slots. Use the ink-plus-vermilion version on paper and the monochrome version for single-color reproduction. Keep at least one checkpoint width of clear space around it. Use the boxed version at 16–32px and the standalone mark at 24px or larger. Keep the aspect ratio and band spacing.
- **Color**. Paper is the main surface, ink is text and dark panel color, vermilion is the checkpoint and primary action. Supporting muted ink and rule colors are defined in the homepage stylesheet. Reserve text labels for pass/fail and other semantic states.
- **Typography and layout**. Use a system sans for the wordmark, headings and text, and a system monospace for commands and evidence labels. Distinguish headings by scale and weight. Use a generous outer margin and a readable text measure. Preserve the mark’s alignment and offset in large illustrations.
- **Voice**. Use direct verbs and name inputs, decisions and results. “Save a baseline in Git” works because it says what to do and what persists. Link claims to code, examples or reports. Leave superlatives to comparative evidence.
- **Illustration**. The calibration instrument is the recurring visual character. Its stacked plates and offset square express the comparison. Keep product screenshots literal and label their data. A character mascot would need a reusable job, such as guiding a tutorial, before adoption.
- **Motion**. One brief settling movement on the illustration as the page loads. No loop. Static view takes priority and reduced-motion users see it immediately.
- **Assets**. The [lockup](../../npm/site/public/brand/lockup.svg), [two-color mark](../../npm/site/public/brand/mark.svg), [monochrome mark](../../npm/site/public/brand/mark-mono.svg) and [favicon](../../npm/site/public/favicon.svg) are reusable SVGs. The SVG alternatives above are concept artwork.

## Illustration tool selection

| Tool | Strongest use | Homepage decision |
| --- | --- | --- |
| SVG plus CSS | Crisp marks and vector shapes that can share tokens, with short transform/opacity transitions. | Use for the mark, favicon and calibration instrument. Keep body copy and evidence in HTML. |
| Mermaid | Text-maintained process diagrams that reviewers can update with architecture changes. | Suitable for technical docs. The homepage workflow is a readable HTML sequence and the hero needs a bespoke silhouette. |
| Lottie | Designer-authored After Effects sequences exported as JSON and rendered by a player. | A fit for complex, linear animation. The single transform here needs no export pipeline or player. |
| Rive | Interactive vector characters and state machines, with a web runtime. | Revisit if a character needs meaningful interactive states. |
| Raster screenshot | Authentic UI with the data and formatting a visitor will recognize. | Use the Git-files report capture for the ownership section. Provide the deciding observation in text. |

## Homepage concept loop

1. Start with three alternatives. Calibration explains the repo baseline first. Ledger leads on organization scorecards. Lattice gives CLI and portal equal weight.
2. Independent review selected Calibration. The first draft risked looking like a Markdown checker and obscured the distinction between practice and real proof. Use exact quickstart output, link Seikika's report explicitly, name SARIF as a second input and give the portal a separate ownership decision. Keep the charter's audit-first entry point.
3. Refine the order to promise and actions, calibration illustration with practice evidence, repo workflow, portal with ownership example, and final navigation. Explicitly identify the Payments API capture as a fixture and link the published organization snapshot separately.
4. Judge the built page against the [homepage publishing criteria](homepage-publishing.md). Check the hero and key actions at mobile size, and test that the evidence is reachable and the illustration survives without animation.

## Lifecycle illustrations

A compact overview after the hero links to both lifecycle walkthroughs. The repository workflow and portal example give readers concrete evidence before the walkthroughs expand it into two distinct decisions. A standards owner needs to decide what to define or revise next. A software author needs to find what applies to an edit and see how its evidence carries into production.

| Journey | Linear layout | Loop layout | Selected |
| --- | --- | --- | --- |
| Standard | Easy to scan in release order, but puts revision at the end of the story. | Makes the return from measured results and counterexamples to a revised rule visible. | A loop fills as readers scroll through the stacked stages. |
| Software author | Puts preflight at the first decision and carries a change through build, CI, release and production. | Foregrounds iteration, but makes the point of intervention before editing harder to spot. | A checkpoint advances down a rail as readers scroll through the stacked stages. |

Preflight is the first software-author stage. Its scope comes from the adopting portal's assignments, so a lookup can resolve the rule, owner and review criteria for a path. The later stages link to the draft check, pull request gate, deployment example and runtime example. The illustrations keep the explanations and guide links in the HTML so readers can access them with reduced motion or without scripting.

## Implementation evidence

The root retains its Starlight metadata entry, canonical URL and Pagefind indexing. The previous task index is available under Docs. The local quickstart replay using the source CLI produced one regression with exit 1 after moving `portal.md`, and returned to exit 0 after restoring it.

An independent Chromium reviewer tested production output at 1440, 390 and 320 CSS pixels. The first pass identified missing arrow glyphs and alt text describing fields outside the screenshot crop. The second pass verified both fixes. All 13 distinct local destinations resolved, the keyboard skip link focused the heading, and searching the headline in Pagefind returned the homepage. The report opened, the ownership capture enlarged, and the named guide was reachable. The homepage and its quickstart link worked without JavaScript. The no-preference view showed one animation and the reduced-motion views had none. Axe reported zero WCAG 2/2.1 A or AA findings across the three review configurations.

On December 1, an independent reviewer approved the lifecycle revision after a second production Chromium pass at 1440, 768, 390 and 320 CSS pixels. The second pass verified the corrected loop arrow and the documented preflight command, exercised all ten stages with a keyboard, followed their guide links and checked the HTML fallback. Axe reported zero findings under the tested WCAG A and AA rules. A local preflight against the focused writing portal returned the `maintainer-site` scorecard for the example path.

An independent Chromium review of the subsequent scroll-driven revision checked wheel scrolling in both directions at the same four widths. The standards loop hands off to the author walkthrough, which reaches Production at the end of the page. The reviewer also verified all ten guide destinations, mobile keyboard focus, reduced motion, and the JavaScript-disabled reading order. Axe reported zero findings under the tested rules.

## Sources

- [Design Council Double Diamond](https://www.designcouncil.org.uk/resources/the-double-diamond/) · [Mozilla identity case study](https://www.mozilla.org/en-US/foundation/annualreport/2024/article/a-rebrand-and-a-call-to-action-reclaim-the-internet/)
- [Astro](https://astro.build/) · [Biome](https://biomejs.dev/) · [Bun](https://bun.com/) · [Backstage catalog](https://backstage.io/docs/features/software-catalog/) · [Port](https://www.port.io/) · [Postman](https://www.postman.com/)
- [Physical Society of Japan glossary](https://glossary.jps.or.jp/normalization/) · [Digital Agency typography](https://design.digital.go.jp/dads/foundations/typography/) · [Digital Agency spacing](https://design.digital.go.jp/dads/foundations/spacing/)
- [SVG reference](https://developer.mozilla.org/en-US/docs/Web/SVG) · [Mermaid](https://mermaid.js.org/) · [Lottie Web](https://github.com/airbnb/lottie-web) · [Rive web runtime](https://rive.app/docs/runtimes/web/web-js)
- [CLI practice exercise](../../npm/site/src/content/docs/start/quickstart.md) · [Git-files ownership fixture](../../npm/site/src/content/docs/connectors/git-files/example.md)
