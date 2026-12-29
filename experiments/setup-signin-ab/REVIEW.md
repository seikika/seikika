# Setup with sign-in A/B: design review before the freeze (2026-12-27)

An agent that designed nothing here reviewed the design, both guides, the grader, the analysis and the product change. It read them and ran no portal. It found no product change shaped to the
harness, and the statistics and all control verdicts held up. It blocked the freeze on four faults. This is the designer's summary of its report.

| Fault | What we did |
|---|---|
| The grader could pass a Backstage portal whose guest sign-in was open, which the prompt forbids | The grader asks for a guest token and tries it. A control has that fault |
| The README said that no commit followed the fetch of this catalog. Two did | It names what was finished before and what changed after |
| It did not say that `Location` entities and empty `links:` were taken out for Backstage | It does, and says whom it helps |
| No adjudicator, no catalog entry, and no range of the wider arm in the analysis | All three are there |

**Smaller faults, repaired:**

- In Backstage's guide, the wait for the app never ended when the app did not start, the stop command could miss the process, two packages had no version, and no address led straight to all components.
- A component with the name of a team counted as seeing the catalog. It no longer does.
- A stranger's visit that never reached the provider counted as a refusal. It no longer does.
- A Backstage user named after the whole email failed the membership check. It passes now.
- A machine whose portal fails the grade now stays up, so that the verdict can be checked.
- The prompt says which button the browser selects.
- The README names what each product downloads, the layout both guides share, the effort, and that earlier results are public.
- The pilot's log said that all eight portals passed at once. Two needed a corrected script.

**Found after the review,** by following Seikika's guide by script: the grader looked for memberships on Seikika's users, and Seikika has them on the group. The stand-in had the same mistake, so the controls did not
show it. Both are repaired, and the controls ran again.
