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
