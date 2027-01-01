---
date: 2027-01-01
---

# What the blind editorial comparisons taught us

Both drafts said “Try OpenClauseSpec.” Would following that link install a tool, open a demo or
take you to a tutorial? The editor chose neither. Counting only which draft won would have
hidden a problem we could fix.

## Change a passage when we know what a reader needs

We revisited the [two blind trials](2027-01-01-public-documentation-editorial-audit.md)
from [PR #1083](https://github.com/seikika/seikika/pull/1083). One editor compared six openings
and six body passages. Three original openings and two revised openings won. Either version
of the sixth worked. For body passages, three revisions and two originals won. The link above
accounted for the remaining pair. The editor said several choices were close.

These twelve choices tell us which passages one editor preferred. We still need evidence from
readers about where they get stuck. Prefer targeted revisions over another scheduled rewrite
of the whole site. If someone follows a guide and still has to ask which command to run,
start with the step where they stopped.

## What to preserve when two edits compete

We inferred this order from the [editorial comparisons](2027-01-01-editorial-library.md)
and the reasons the editor gave. We haven't tested the ranking separately.

1. **Technical honesty.** Credit the connector that performs a check. Use “stale” if the age of
   a checklist has no bearing on why it needs updating.
2. **Reader motivation.** Before introducing federation, explain why a security team needs a
   view across products while the checkout team needs a view of one release.
3. **Narrative continuity.** If the tests stayed the same and the release decision changed,
   give the reader a chance to work out why.
4. **Concrete language.** Ask where the missing filename came from. “Follow one fact” gives
   the reader little to look for.
5. **Personality.** Write as an experienced engineer helping a colleague. When a command fails,
   a calm explanation of how to recover helps more than a joke.
6. **Brevity.** Cut repetition. Keep the sentence that explains how a successful test run
   could have run zero tests.

## Repeat a blind comparison when the guidance changes

Vale can flag a phrase and a Seikika assessment can check a page against a rubric.
To find out whether a revision reads better, periodically sample the passages it changed.

1. Draw openings and body passages at random in separate groups. Keep the heading and enough
   surrounding text to show what the reader already knows.
2. Show one pair at a time. Randomize the side of the current text for each pair and hide
   which version is new until the reader answers.
3. Offer a slight or strong preference for A or B, “either” and “neither.” Accept a plain A or B
   and leave the strength blank. Ask what influenced the choice.
4. Record the versions, choice and reason together. If both fail, record the shared problem
   and test the repair in a later round. Keep a tie separate from a rejection.
5. When a reason recurs across passages, add an example to the editorial library. Check whether
   that guidance helps on fresh passages before applying it more widely.

## Could teams teach Seikika other kinds of judgment?

Imagine two reviews of the same API change. One spots a breaking change. The other also shows
how a caller can migrate. Which would the team want an agent to write next time, and why?

A team could collect pairs from code reviews, architecture decisions, API designs or
agent-generated implementations. It could turn recurring reasons into examples, compile them
into a skill and compare the results on unseen work. A useful first experiment would be to
ask several reviewers to judge the same pairs independently. Where they disagree, find out
whether they assumed different callers or had different priorities before proposing a shared
standard.

This is an open research question. We haven't tested the approach outside editorial work
or committed to building a product feature.
