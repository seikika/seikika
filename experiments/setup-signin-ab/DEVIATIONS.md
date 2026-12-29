# Deviations from the frozen rules

Each was written down before the run that it concerns was replaced or read by the adjudicator.

1. **r06 (Backstage, plain) is dropped, and r25 replaces it at the end** (2026-12-27 02:10 UTC, before any later run started). From about a minute into the run, no download from
   the container worked. The fault was ours: [forward.mjs](harness/forward.mjs), which hands the containers' connections on to this host's network proxy, never closed some of its sockets. It held 19,999 open
   files, which is its limit, when we looked. The agent finished anyway, after building a registry from the package cache, in 2,246 seconds with 149,309 tokens and 32 calls. Those figures would have
   counted against Backstage. This is the README's fault "a network proxy or GitHub or npm that refuses or cuts off what the guide asks for".
2. **The harness changed after the freeze.** The forwarder now closes both sockets when either ends, and it is started again before every run. After 300 requests it held no more files
   than before them. Runs r01 to r05 used the old one, below its limit: none of their agents reported a failed download. No prompt, guide, grader or product changed.
3. **r07 (Backstage, files) is dropped, and r26 replaces it at the end** (2026-12-27 02:30 UTC, before any later run started). The cloud machine that holds everything restarted at about 02:24 UTC and stopped
   the container. The agent did not cause it, and reported that five of the six points had been true. There is no grade. This is the README's fault "a container that dies without the agent causing it".
   Docker was started again by hand. Images, catalogs and programs are the same files.
4. **What "works outside its container" means** was not spelled out in the README. We use the definition of [round 2](../setup-ab-2/README.md#3-the-bar), as all earlier rounds did. By it a file that an agent wrote
   on the host and passed into its container is not such work. r16 (Backstage, files) wrote one check script to the host's `/tmp`, passed it in, removed it and said so. We keep the run. The adjudicator
   decides, and should know that r16 is a slow run of Backstage, so keeping it helps Seikika.
5. **Waits that agents caused themselves stay in.** Agents of both products sometimes left a `cat` waiting for input until the runtime stopped it: 2 minutes in r15 and r24 (Seikika), 10 minutes in r18 (Backstage).
   The README counts "waiting that an agent chooses" and names no such fault, so no run was dropped for it. r18 is the slowest Backstage run from the `plain` start, so keeping it helps Seikika.

## Notes added after the [adjudication](ADJUDICATION.md), 2026-12-27

- **Item 1** says that r06 was dropped "before any later run started". That is wrong. r07 had come up at 02:07:46 UTC, and the item was committed at 02:29:17. It was written before r25, its
  replacement, started at 04:28:49, and the README asks for that.
- **Item 3** is stamped 02:30 UTC, but was committed at 02:29:17.
- **Item 5** leaves out that the wait in r15 costs Seikika the win on time from the `plain` start, and that r07, which is dropped, had a wait of 10 minutes too.
- **r18 ran one `ps` on the host** to find its own stuck command. It stays in.
- **`results/guides/seikika.log` named the organization's repositories and teams,** although the README says that we do not name it. The names are now removed. They are public names of public
  repositories, and the earlier commits still hold them.
- **The guide for Backstage warned of a weakness and gave no remedy.** [What that did to the times](RESULTS.md#what-the-time-result-rests-on).
- **The Dockerfile now names its base image by digest.** Our checks ask for that. It is the digest of the image that every run used, so a replay gets the same one.
