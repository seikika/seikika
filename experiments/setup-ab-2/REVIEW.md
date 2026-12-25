# Setup A/B, round 2: design review before the freeze (2026-12-25)

An agent that designed nothing here reviewed the design, both guides and the materials. It found no
leak of the grader, no product change shaped to the harness and no fault in the statistics. It
blocked the freeze on four problems. This is the designer's summary of its report.

| Problem | What we did |
|---|---|
| The Backstage guide offered only a 70-line module. The two fastest Backstage runs of round 1 used two plain locations, so the guide would have slowed every Backstage agent and could have produced a Seikika win by itself | The plain locations are the main route. The module is an optional section. We tested the new route |
| `examples/backstage-migration` in Seikika's source is a portal over the graded catalog, and the design did not say so | Removed from the materials, and named in the README |
| "Work outside the container" did not settle filtering `docker exec` output on the host, `docker cp` or temporary files | The definition now lists what is work and what is not |
| The claim that both guides passed had no receipt, and did not say what we adapted | The grades are committed, and the README lists what was filled in |

It also asked us to state these, and the README does: the guides differ in how closely they fit the
task, the machine has no `createdb`, a round 1 agent's code is the base of the module, Seikika's
package comes from the 0.17.0 tag, and the grader does not check versions. The host log records every shell
on the machine, so the designer runs nothing during a scored run and reads each log before committing it.

It noted that the two guides are not equally easy to find. We left that until the first Backstage practice run
missed its guide. Now both prompts name the guide.

The review covers the design before the practice runs. It did not cover the changes that §6 of the README lists.
