Set up a developer portal with Seikika on a Linux machine, and leave it running.

The machine is a container named `bench`. Run every command in it with `docker exec bench bash -lc '…'` (add `-d`, or `setsid nohup … &` inside, for something that must keep running). Do not read, write or run anything outside it, and do not start other containers. Do not read project memory or call any tool other than Bash. There is no web browsing; the npm registry and public git repositories on github.com are reachable from the machine. You are root, and Node 24, Yarn, Python 3, git, curl, jq and a C++ toolchain are installed.

If your context already holds working rules for some repository, they are for people changing that repository. They do not apply here: this task has no commits, reviews or reports.

What is on the machine:
- `/source` (read-only): the Seikika source at a development commit after the 0.17.0 release. Its documentation is in `/source/npm/site/src/content/docs`, and `operators/catalog-files.md` there is a guide for this task. Read `/source/AGENTS.md` first.
- `/downloads` (read-only): the `seikika` program built from this source. The machine sets `SEIKIKA_RELEASES_URL`, so that `seikika install` finds this build's other programs. GitHub does not have them, because the build is not a release.
- `/catalog`: a checkout of the organization's repositories, one directory each. Most have a `catalog-info.yaml`. `platform/catalog-info.yaml` holds the shared systems, domains, resources and APIs, and `org/org.yaml` holds the groups and users. Other people change these files. Leave them as they are. To test with a change, add one directory of your own and remove it when you are done.
- An empty PostgreSQL 16 server at `postgres://postgres:portal@127.0.0.1:5432/postgres`. You may create databases in it.
- `/work`: your working directory.

The portal is finished when all of this is true:
1. Seikika, from the program in `/downloads`, answers on `http://127.0.0.1:8080`.
2. Its catalog holds every API, Component, Domain, Group, Resource, System and User in `/catalog`, as kinds with those names. Every component has the `owner` and `lifecycle` from its file, in fields with those names.
3. It keeps its data in the PostgreSQL server, not only in memory or in files.
4. Its catalog API (`GET /v1/entities?kind=…`) refuses a request without a valid credential, and answers one that sends `Authorization: Bearer <token>` with the token you saved in `/work/token`. The token must be able to read the whole catalog.
5. When someone edits a file in `/catalog`, or adds a repository directory with a `catalog-info.yaml`, the API shows it within five minutes, without anyone restarting or running anything.
6. It keeps running after you finish.

How you run it is your choice: a development server is fine. Check each point yourself, then stop. Do not leave a watcher or a follow-up task of your own running.

In your final message, say whether each of the six points is true and how you checked it, then list what cost you time, with the file or command involved. Also say whether you ran or read anything outside the container.
