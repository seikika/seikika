---
date: 2026-12-09
pr: 645
---

# Branding the portal and report

Seikika should accept two optional settings for the viewing organization: a logo file and a brand
color. Apply them to the shared portal and report header and to the current-view marker. Keep
Calibration's neutral surfaces and the established colors for actions, focus, results, medals and
charts. The operator can preview the same settings in both outputs before publishing.

## Market comparison

We compared six products across three categories: developer portals, branded customer surfaces,
and reports. For each, we looked for the inputs an operator must supply, the surfaces they affect,
and how the operator can inspect the result. This was a review of first-party documentation on
2026-12-09. It verifies documented capabilities. Setup effort, plan eligibility and administrator
behavior were outside the evidence from this review.

| Product | Documented controls and behavior | Implication for Seikika |
|---|---|---|
| Stripe customer portal and invoice PDF | An account logo, icon and brand color apply to both. The portal supports a separate accent or background color and the invoice PDF uses the primary brand color. Stripe previews the invoice PDF. [Account branding](https://docs.stripe.com/get-started/account/branding) · [Invoice customization](https://docs.stripe.com/invoicing/customize) | Share one identity across the live and exported outputs. Let operators see each before publication. |
| Auth0 Organizations | An organization can provide a logo URL, a primary hex color and a page background hex. [Organization settings](https://auth0.com/docs/manage-users/organizations/configure-organizations/create-organizations) | Treat identity as an organization setting. Keep the number of color decisions low. |
| Zendesk Help Center | The standard theme offers a logo, favicon and five named color settings. It recommends transparent artwork that scales proportionally. Changes can be previewed before publishing. [Branding](https://support.zendesk.com/hc/en-us/articles/4408824139546) · [Preview](https://support.zendesk.com/hc/en-us/articles/4408845893274) | Give the logo a predictable space and supply preview and reset. Derive the color used on each surface. |
| GitLab Self-Managed | Operators can supply a sidebar logo, sign-in logo and favicon and choose a preset default navigation theme. [Appearance settings](https://docs.gitlab.com/administration/appearance/) | A bounded appearance configuration is practical for self-hosted software. One mark covers the two Seikika surfaces in scope. |
| Backstage | The UI customization guide starts with core tokens. A full custom theme can involve Backstage UI CSS and legacy Material UI theme code. [User interface configuration](https://backstage.io/docs/conf/user-interface/) | Give an adopting operator stable named inputs independent of implementation tokens. |
| Microsoft Power BI | Report-level themes offer presets and JSON customization. Per-visual overrides must be reset to inherit theme colors again. [Report themes](https://learn.microsoft.com/en-us/power-bi/create-reports/desktop-report-themes) | Keep the reading experience predictable by applying branding to shared shell roles. Result semantics belong to the report. |

Stripe is the closest example of one identity appearing in both a live portal and a portable
document. Backstage and GitLab are the closest operator experiences. Together the examples support
a single shared logo and color as a starting point. A second color would need a specific job that
the previews show the primary color cannot do.

## Proof of concept

The [Storybook artboards](../../npm/report-ui/stories/branding.stories.ts) render `PortalApp` and
`ReportApp` with the same repository standards data. The branding preview lets the reader replace
the mark with a local PNG or WebP, edit one hex color, reset the example and switch between both
outputs and light or dark appearance. These controls operate in the preview. Operators set the
same two values in `portal.branding` when they deploy their own portal.

The proposed logo slot uses a white surface, preserves aspect ratio, and falls back to the Seikika
mark when the example logo is removed or cannot be displayed. The image picker advises operators
to use a logo suitable for a light background. Stripe, Spotify and GitHub are illustrative examples.
Their names appear in ordinary text in the logo slot. The artboards contain no third-party logo
files. The colors represent a vivid midtone, a bright color that needs correction on paper, and a
monochrome lockup. [Stripe newsroom](https://stripe.com/newsroom/information) ·
[Spotify design guidelines](https://developer.spotify.com/personal/documentation/design) ·
[GitHub logo guidance](https://brand.github.com/foundations/logo)

The same brand color feeds the thin header rule and the current-view marker. The proof keeps the
submitted color where it reaches 3:1 on the adjacent surface. Otherwise it blends the color toward
the higher-contrast end of the black-to-white range until the result reaches 3:1. Navigation also
indicates selection through type weight, a distinct background and `aria-selected`. Text and controls
use the existing Calibration pairs. WCAG AA requires 4.5:1 for ordinary text and 3:1 for relevant
non-text indicators. Information such as a rule result also needs a cue beyond hue.
[Text contrast](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) ·
[Non-text contrast](https://www.w3.org/WAI/WCAG22/Understanding/non-text-contrast.html) ·
[Use of color](https://www.w3.org/WAI/WCAG22/Understanding/use-of-color.html)

If the artboards are approved, the runtime should consume the same optional configuration on the
hosted portal and in generated reports. Keep the logo local to the publishing operator and include
it in the standalone output so the file can be moved and opened offline. Keep branding with the
viewing portal when a reader scopes to a federated source. Regression cases should exercise the
approved colors and logo proportions, missing configuration and images, invalid hex, near-white
and near-black hex, both appearance modes and the copied HTML file with the network unavailable.

## Verification

- `pnpm check:ui`, the module coupling and browser wait checks, the report script unit suite
  (59 tests), and native lint passed. The cached Seikika binary lacked `skills preflight`. The
  [UI CI job](../../.github/workflows/ci.yml) supplied the applicable check scope.
- `pnpm storybook:build` and the `customer-branding` browser probe passed all 12 desktop and mobile
  views. Independent browser inspection found that the Catalog rail's 28px links had overlapping
  hit areas. Making each grid row at least 28px resolved the target-size failure.
- Chromium checked all 24 brand, appearance, width, and output combinations against the rendered
  colors and axe WCAG A and AA rules. The preview had no serious or critical axe findings and no
  document overflow across this matrix. Additional checks exercised keyboard navigation, invalid
  and extreme colors, square and wide PNGs, corrupt replacement recovery, the default mark, and
  reset. The Cloud browser blocks `file://` navigation, so verification served the single HTML
  response from an intercepted loopback origin and blocked every other request.
- Independent design review confirmed that the editor makes the shared settings visible and that
  readers can identify the current view without confusing the brand color with a result. It asked
  for clearer reset wording and examples of different upload proportions, which the revised
  proof shows. The existing narrow-screen rail and search text still truncate in the mobile view.

## Production integration

The portal resolves its logo when it loads the manifest and checks that the relative path stays
inside the portal directory. Validation checks PNG and WebP structure, image chunks, file size,
and dimensions. The report stores the logo bytes as a raster data URL. A snapshot imported from an
older or separate publisher can omit branding or contain unreadable artwork. The shared renderer
keeps the report title and falls back to the Seikika mark when the artwork fails to load. The title
should include the organization name so the adjacent logo can be decorative.

The live report's ETag includes a logo content digest. Replacing the asset at the same path takes
effect when the manifest is loaded again. The parent and its descendants can publish different
brands. Selecting a child scope continues to show the viewing parent's brand. For printing, the
branded report selects the light tokens so headings and body text remain readable when the browser
omits backgrounds. [Operator setup](../../npm/report-ui/README.md#add-a-logo-and-brand-color)

The approved names and colors are shared by the production-backed Storybook and the real hosted
and copied-report acceptance suite. Fixture artwork consists of plain rendered text in three
different proportions, using PNG and WebP. An independent review reproduced header-only images
passing validation and found pale body text in a dark-mode print. The follow-up adds image-chunk
checks and verifies text contrast alongside the logo with print backgrounds off. An additional
federation check selects and restores a child scope while checking the parent's rendered accent.
[Fixtures](../../npm/report-ui/fixtures/branding/examples.json) ·
[Production browser checks](../../npm/report-ui/scripts/branding.mjs)

The production browser checks passed for all three examples on served portals and copied reports.
The federated report check passed on both surfaces, including child-scope restoration. The model
and API suites passed 200 tests with one existing test ignored. The manifest schema scored gold,
and the reference validator accepted the manifest and all 43 recorded protocol messages.

The model reuses the repository's pinned `base64` 0.23.1 and `sha2` for embedded bytes and their
digest. The vendored `base64` source includes MIT and Apache 2.0 license text.
