# Setup A/B, round 4: deviations, written when they happened

## b4 is replaced because the host's disk was full (22:21 UTC, before its replacement started)

**What happened.** The host had 17 MB of disk left when b4's agent created its Backstage app, so `yarn install` failed after 36
seconds. The agent made room inside the container, passed the grader, and needed 313 seconds, 86,097 tokens and 13 calls. The designer
had left the machines of six earlier runs on the disk. Backstage's app needs about 2 GB, and a Seikika portal about 0.1 GB, so
only a Backstage run could meet this.

**Why this is a deviation.** The rules drop a run when the container or PostgreSQL died, a download was refused, the runtime failed, or
the agent worked outside the container. A full disk on the host is a fault of the machine too, but the rules do not list it.

**What we do.** b4 stays in `results/runs.tsv` as not scored. b4r takes its place in the order, after the earlier apps' packages are
deleted. The run harmed Backstage, so replacing it can only make Seikika's result worse or leave it the same. The results give
every label both ways, with b4 and with b4r, and the adjudicator decides whether the replacement stands. The remaining runs are
s4, s5 and b5, in that order. At least 5 GB is free before each of them.

**Added after the adjudication.** Eight earlier runs were on the disk, with the two practice runs, not six. The apps of d2, b1, b2 and b3 held
the space. And "can only" says too much: b4r could have been slower or costlier than b4, though it was not.
