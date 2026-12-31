---
date: 2026-12-31
---

# Why the scale gate failed on unchanged code

Three sessions reported `scripts/scale-gate.py` just over its 2% limit in `ci-local.py`, without a change to the code it
measures. This looked for the cause on main at fe23809c6, with the baseline of 10 December.

**Is it noise? No.** Three runs here gave +2.24%, +2.11% and +2.13% for the parallel count. GitHub gave +1.33% for that
commit.

**Did main become slower? A little, and gradually.** In the 46 runs on main from 27 to 31 December the parallel count
was between +0.89% and +1.47%. It was about 1.0% until #1009 and about 1.3% after it. So most of the limit was used
before anybody changed anything.

**Where do the other 0.8 points come from?** From the C compiler. Each row is the parallel count for the same Rust code.

| Build and run | Parallel | Against the old baseline |
|---|---|---|
| gcc 13.3, glibc 2.39, Valgrind 3.22 (a cloud session) | 10,141 to 10,154 million | +2.1% to +2.2% |
| The same program with glibc 2.43 and Valgrind 3.26, as on GitHub | 10,141 and 10,147 million | +2.1%, +2.2% |
| mimalloc built with gcc 15.2, as on GitHub | 10,063 million | +1.33% |
| mimalloc built with clang 18.1 | 9,662 million | −2.7% |
| GitHub's own run | 10,064 million | +1.33% |

The first guess was the C library, and the second row refuted it.

**After the change**, the same programs against the new baseline:

| Program | Serial | Parallel without the allocator | Allocator | Verdict |
|---|---|---|---|---|
| gcc 13 | +0.44% | −0.02% | +4.33% | passes |
| gcc 15 | −0.47% | −0.06% | −0.73% | passes |
| gcc 15, with 60 needless strings for each entity | −0.16% | +4.88% | +10.97% | fails |

**Also found.** #1057 needed a second try for five local steps. The gate was one. `curl` lost the connection while it
downloaded osv-scanner, and two steps needed tools of the same install. `curl --retry 3` does not repeat a transfer that
was cut off: a test server that resets the first connection ends it with error 56, and with `--retry-all-errors` it
succeeds. `ci-tools.sh` and `ci-local.py` now pass that option. The fifth was a page of the self-portal that showed
nothing within 20 seconds on a busy machine. It was seen once, and its cause is open.
