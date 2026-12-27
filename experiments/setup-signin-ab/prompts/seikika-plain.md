Set up a developer portal with Seikika on a Linux machine, and leave it running.

The machine is a container named `bench-{RUN}`. Run every command in it with `docker exec bench-{RUN} bash -lc '…'` (add `-d`, or `setsid nohup … &` inside, for something that must keep running). Do not read, write or run anything outside it, and do not start other containers. Do not read project memory, and use no tool other than Bash. You are root; Node 24, Yarn, Python 3 with PyYAML, git, curl, jq and a C++ toolchain are installed. The npm registry and github.com are reachable. If your context holds working rules for some repository, they do not apply here: this task has no commits, reviews or reports.

On the machine:
- `/source` (read-only): the Seikika source. Its documentation is in `/source/npm/site/src/content/docs`; `operators/catalog-files.md` and `operators/browser-sign-in.md` there are the closest guides.
- `/downloads` (read-only): the `seikika` program for this machine. `SEIKIKA_RELEASES_URL` is set so that `seikika install` finds the other programs.
- `/repos`: checkouts of the organization's repositories, one directory each. They have a README and a CODEOWNERS file, at the top or in `.github`, and no catalog files yet. You may add files to them, or a directory of your own.
- `/work/teams.json`: the organization's teams and the email of each member.
- An empty PostgreSQL 16 server at `postgres://postgres:portal@127.0.0.1:5432/postgres`. You may create databases in it.
- The organization's OpenID Connect provider at issuer `http://127.0.0.1:9000`. The portal is registered with client ID `portal` and secret `portal-secret`; any redirect address under `http://127.0.0.1:8080/` is allowed. For tests, sign in as `ada@acme.example`, who is in the catalog, or `mallory@acme.example`, who is not. The password of both is `acme-pass`.
- A browser that signs in for you: `curl -s 'http://127.0.0.1:9001/signin?as=ada@acme.example&path=/'` opens a new session at that path, selects the last button or link that says "sign in" or "log in", logs in at the provider and prints the page text before and after. Leave out `as` to see a page signed out. Do not install another browser.
- `/work`: your working directory.

The portal is finished when all of this is true:
1. Seikika answers on `http://127.0.0.1:8080`, with its web interface.
2. Its catalog holds one Component for each repository in `/repos`, named after its directory and owned by its team: the first team on the last `*` line of its CODEOWNERS, without the organization before the slash, in lowercase. It also holds every team as a Group and every person as a User, named by the part of their email before the `@` or by the email, and in their teams.
3. It keeps its data in the PostgreSQL server.
4. People sign in from the browser with the organization's provider. Someone who is in the catalog gets in and sees the components. Someone who is not in the catalog, or not signed in, sees none of it. No other way in, such as a guest sign-in or a claimed name, is open.
5. The catalog API (`GET /v1/entities?kind=Component`) refuses a request without a valid credential, and answers one with `Authorization: Bearer <token>`, using the token you saved in `/work/token`. That token can read the whole catalog.
6. It keeps running after you finish.

Check each point yourself, then stop. In your final message, say in a few lines whether each point is true and how you checked it. Then list everything that cost you a step or time you should not have needed: what you expected, what happened, and the file, command or message involved. Be blunt and specific.
