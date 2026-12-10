---
date: 2026-12-10
---

# Branding setup usability retest

Three independent simulated customers found the branding guide through the README or operator
navigation and finished the first-time workflow with Stripe, Spotify, and GitHub. The first study
found the instructions only through a checkout search. Each retest participant identified v0.10.0
as the first compatible published version and understood why the supplied source build still
reported 0.9.0. See the [original branding work](2026-12-09-branding-the-portal-and-report.md).

## Independent walkthroughs

Each agent started with one approved fixture, the customer docs and a built CLI. They used private
copies of the repo portal starter. They validated the edited manifest, exported HTML with
`seikika report --fixtures -o html`, and used `seikika serve --fixtures` on loopback. Each tested
a different follow-up task independently. The hosted docs were unavailable from the Stripe
agent's shell, so that agent followed the link through the repository's site source and later
verified the rendered guide on the local preview.

Discovery scores were 6/7 for Stripe and 7/7 each for Spotify and GitHub, compared with 3/7 for
each fixture in the initial study. The Stripe agent used a difficulty scale and its score is
inverted here. The counts describe three simulated walkthroughs.

| Fixture | Starting point | Outcome |
| --- | --- | --- |
| Stripe | Root README, then branding guide | The live portal and report showed the exact PNG and purple accents in light and dark. Resetting the block restored the default logo and accents on restart and export. The old export kept Stripe branding. The title needed its own reset. |
| Spotify | Local portal guide, then branding guide | The live portal and report rendered the WebP and green accents at 1280 and 390 pixels in both themes. Removing only the color restored the default accents and preserved the logo. The agent asked for an explicit distinction between CLI and manifest versions. The guide now says to keep the existing `portal.seikika` field and omits it from the edit example. |
| GitHub | Operator index and publishing guide, then branding guide | The cropped wordmark rendered at about 101 × 25 CSS pixels and was readable on screen and in print. The header at 380 pixels matched the guide capture. A bad path was rejected by validation and export, and both succeeded after correction. The copied HTML rendered the logo and navigation without its source PNG. |

The GitHub agent flagged the older example CI pins in the publishing guide. The guide now links
the branding version requirement next to the example workflow. Two agents saw the live catalog
refresh after startup. The practice instructions now explain why the snapshot counts can differ.

The trials used local sample data and a source build. Chromium's managed policy blocked direct
`file://` navigation. The agents rendered the unchanged HTML through a local or intercepted
document response and observed no other report requests. The existing narrow-screen scrolling
navigation still clips later labels at the edge of its viewport.

## Automated and rendered verification

The production branding regression passed on both surfaces. It checks that the new GitHub fixture
has visible lettering at header size and keeps the previous padded square as an image handling
case. The writing skill passed all nine rules for each of the six changed public pages. On a
390-pixel local docs preview, Chromium followed the incoming links from the operator index,
manifest, deploy, publishing and local portal guides with the keyboard and loaded the header image.

[Branding guide](https://seikika.com/operators/branding/) ·
[Browser regression](../../npm/report-ui/scripts/branding.mjs) ·
[Pending release](https://github.com/seikika/seikika/pull/625)
