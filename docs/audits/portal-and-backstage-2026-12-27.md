# The portal beside Backstage by keyboard, phone and ear, 27 December 2026

*Status:* the sixth round of review by agents. No person outside the project took part, and nobody who depends on a screen reader.

**Result.** Three new reviewers scored Seikika ahead of Backstage on all 14 dimensions, and ahead with the keyboard, on a phone and with a screen reader. Each lead with these three is one point. All three counted 12 of the 13 tasks as success on Seikika, and two of them also the new one. The reviewers also named what Backstage does better. We fixed the four faults that most of them put first: the folded answers, the long form, the drop-down of templates and the order of suggestions. The rest is listed below. The fixes are recorded again, but not scored.

The [rules and tasks](../../experiments/backstage-ux/README.md#round-6-keyboard-screen-reader-phone-and-an-existing-template) were committed before either portal was opened for this round. [Rounds 1 to 5](portal-and-backstage-2026-12-26.md) have their own page. This is about the box: the hosted portal, as developers, team leads and operators use it.

## Scores

Medians of three, from 0 to 4. A 2 means the reader succeeds with effort, a 3 means success with rough edges.

| Dimension | Backstage | Seikika |
|---|---:|---:|
| U1 Answer first | 2 | 3 |
| U2 Reader’s language | 2 | 3 |
| U3 Recognition over recall | 2 | 3 |
| U4 Hierarchy | 2 | 3 |
| U5 Data integrity | 2 | 3 |
| U6 Consistency | 2 | 3 |
| U7 Wayfinding | 2 | 3 |
| U8 Honest states | 1 | 3 |
| U9 Accessibility | 2 | 4 |
| U10 Density and responsiveness | 2 | 3 |
| J1 First impression | 2 | 3 |
| J2 Feel of use | 2 | 3 |
| J3 Progress and pride | 1 | 2 |
| J4 Voice | 1 | 3 |
| Keyboard alone | 2 | 3 |
| Screen reader | 2 | 3 |
| Phone, by touch | 2 | 3 |

One reviewer had both portals level on U7 and J1. [Every score with its reason](evidence/portal-and-backstage-2026-12-27/panel.json), where A is Backstage and B is Seikika.

**Compare the two columns, not this round with an earlier one.** U1 was 4 for Seikika in rounds 2 to 5 and is 3 here. Other reviewers looked, at other pictures.

## Tasks

- **Success on Seikika:** 12 tasks for all three reviewers. For D7, the existing Backstage template, one of them said partial. The review listed what would be made, and hid the answers behind a fold.
- **On Backstage:** nine tasks were a success for all three. O2 failed for all three, because no page says how current the catalog is. D7 was partial for all three, because the review shows the answers and not what will be made. D6 and L1 were partial for two.

| Way of use | Task | Backstage | Seikika | Seikika after the fixes |
|---|---|---:|---:|---:|
| Keyboard | D1 Find the payments service | 13 | 9 | 5 |
| Keyboard | D2 Its owner, lifecycle and runbook | 13 | 9 | 8 |
| Keyboard | D4 How to create a refund | 37 | 9 | 9 |
| Keyboard | D6 Create a service, with a mistake | 45 | 27 | 26 |
| Keyboard | L1 What the team owns | 10 | 6 | 7 |
| Keyboard | O1 What is wrong with an entity | 8 | 5 | 5 |
| Phone | D1 Find the payments service | 3, 666 px | 2, 0 px | 2, 0 px |
| Phone | D2 Its owner, lifecycle and runbook | 3, 1300 px | 2, 0 px | 2, 0 px |
| Phone | D5 The queue keeps growing | 3, 658 px | 2, 0 px | 2, 0 px |
| Phone | D6 Create a service, with a mistake | 10, 87 px | 10, 943 px | 11, 579 px |
| Phone | L1 What the team owns | 3, 1814 px | 1, 0 px | 1, 430 px |
| Phone | O1 What is wrong with an entity | 3, 0 px | 2, 0 px | 2, 0 px |
| Screen reader | D1 Find the payments service | 16 ¹ | 10 | 6 |
| Screen reader | D2 Its owner, lifecycle and runbook | 58 | 14 | 13 |
| Screen reader | D4 How to create a refund | 24 | 35 | 35 |
| Screen reader | D6 Create a service, with a mistake | 55 ² | 17 to the refusal | 39 ² |
| Screen reader | L2 The team and its parent | 73 | 36 | 38 |
| Screen reader | O1 What is wrong with an entity | 37 | 13 | 13 |

¹ The reviewers saw the first recording, which opened a documentation page instead of the service. This is the corrected route. ² To the sent request. The reviewers saw both only to the refused form, 23 and 17 presses.

Phone rows give taps, then how far one has to scroll. On the last recording a request was waiting, so the home page listed it above what the team owns. That is the 430 px of L1. Backstage needs fewer presses than Seikika in one row, D4 with the screen reader. The keyboard and screen reader rows count key presses, without the typed text. [All recordings in numbers](evidence/portal-and-backstage-2026-12-27/ways.json)

Counts depend on the route. The same person wrote every route, by the headings, landmarks and labels that a reader would try first. Routes in both portals were corrected when a transcript showed a wrong or longer way. Corrections after the review are marked.

## What the screen reader says

Orca ran with Chromium on Linux. It got real keys, and its words went to a file instead of a voice.

| Moment | Backstage | Seikika |
|---|---|---|
| Results arrive while typing | Nothing | *12 suggestions* |
| A result | *Payments API link*, twice for two different things | *Payments API Component*, then its owner. Since the fixes: what it does |
| The page opens | *Search push button*, the place where the search began | *Payments API heading level 2* |
| The form is refused | Nothing, and *invalid entry* once one has gone back to the field | *“Gift Cards” does not work as the service name. Try “gift-cards”.* |
| The API operation, reached by its button | Enter does nothing until Tab and Shift+Tab have moved the focus there | Read in order, after *Documentation* and *Loading page* |

[Finding the payments service, in Backstage](evidence/portal-and-backstage-2026-12-27/reader-D1-backstage.txt) and [in Seikika](evidence/portal-and-backstage-2026-12-27/reader-D1-seikika.txt).

## What Backstage does better

These come from the reviewers. The last column says what happened since.

| Backstage | Named by | Seikika now |
|---|---:|---|
| The review of a template shows every answer | 3 | Fixed. The answers are open, above what will change |
| A form with numbered steps | 3 | Fixed in part. *Fill in*, *Review* and *Follow* are steps. A template with several pages is still one form with headings |
| Templates are cards that can be compared | 2 | Fixed. *Create and request* lists each action with its description |
| Creating a service on a phone takes 87 px of scrolling. Seikika took 943 | 3 | Better, still behind: 579 px |
| Search results can be narrowed | 3 | Fixed in part. By kind, not by lifecycle |
| API pages can send a request, show the source, and color the methods | 3 | Open |
| Relations are drawn on the entity’s own page | 3 | Open. Seikika lists them there and draws them one click away |
| A documentation page has its own contents and search | 3 | Open |
| A list in a form takes one item at a time | 3 | Open. Seikika takes one on each line |
| A bar stays at the bottom of the phone | 3 | Open |
| Members have a photo or initials, and their email | 3 | Open |
| Entities can be starred | 3 | Open |
| Icons tell the entries of the menu and the links apart | 3 | Open |
| Tags are visible in lists | 2 | Open |
| Notifications can be filtered by severity, topic and date | 2 | Open |

| | Review of the same template |
|---|---|
| Backstage | ![The review step in Backstage lists six answers in a table](evidence/portal-and-backstage-2026-12-27/review-backstage.jpg) |
| Seikika, as the reviewers saw it | ![The review in Seikika below the form, with the answers folded](evidence/portal-and-backstage-2026-12-27/review-seen.jpg) |
| Seikika, after the fixes | ![The review step in Seikika with six answers and four changes](evidence/portal-and-backstage-2026-12-27/review-after.jpg) |

## What else was fixed

- **Search order.** The service was the fifth suggestion after a team, a system, a database and an API with nearly the same name. Components now come first, and each says what it does.
- **Wrong owner.** The search page named the platform team as the owner of other teams, because it answers for everything without an owner.
- **Words.** A missing page spoke of a *snapshot* and an *older report*. The check says *5 minutes*, not *5m*. *Production* no longer breaks in the middle.
- **Found while recording, before the reviewers looked.** The header covered both skip links. The first link followed from the home page lost the focus. The search box was 13 Tab stops away. Kinds and their counts ran together, as in *Component33*. So the reviewers saw a version that this recording had already improved.

## Still open in Seikika

The table above has the larger ones. Also:

- Opening a documentation page announces *Documentation* before its own title.
- The menu is a list of tabs. A listener may not expect that arrow keys open pages.
- The home page is 3,617 px long on a phone, and the header takes about 200 px of each page.
- The list beside a component ends at the edge of the window, without a sign that more follows.
- The owner field of an imported template suggests ids. A typed name such as *Checkout* is accepted as it is.

## What was compared

Backstage 1.58.0, the same app as in rounds 1 to 5. Seikika was its effort branch at `0d390a05` with #947, this change, the second round on plugins at `b3f40d6d` and #950 at `8ca588bd`. Both portals held the [same catalog](../../experiments/backstage-ux/catalog.py) and the same existing template.

Tool panels for the software that a team already uses exist in both products, in Backstage as plugins. They were neither installed nor scored here.

## Limits

- The reviewers are agents looking at pictures and transcripts. They can recognize both products.
- Orca with Chromium on Linux is one pair of many. NVDA, JAWS and VoiceOver were not tried.
- The people who configured Backstage and wrote its routes maintain Seikika. [Routes](../../experiments/backstage-ux/ways-backstage.mjs) and [settings](../../experiments/backstage-ux/app-config.ux.yaml) are there to check.
- The reviewers’ transcripts of D6 with the screen reader ended at the refused form. Both were recorded to the end afterwards, and both reach the result.
- The catalog is invented and has 109 entities. GitHub was a practice server.
