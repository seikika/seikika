# Friction the agents reported

These are the designer's notes from each agent's final report, not the agents' words. The reports
themselves were not kept as files. The last line of each run is its answer about work outside the container.

## s1 seikika
- `init` without options lists groups but only a count of people, so the email came from `org/org.yaml`. No PostgreSQL client or PyYAML, so its own checks were rewritten with npm packages. A quoting slip broke one database query. `AGENTS.md` did not help with this task.
- Each change showed in about 2 seconds.
- Host: one `sleep 45`. Nothing else outside the container.
## b1 backstage
- Followed the guide as written. create-app 62 s, build 13 s. PyYAML missing, so its comparison was rewritten in Node. Repeated localhost warnings in the log.
- New directory after 12 s, edit after 14 s, removal after 36 s.
- Host: one `sleep 60`. Nothing else outside the container.
## b2 backstage
- Followed the guide as written. create-app 61 s, build 14 s. PyYAML and `psql` missing, so its comparison was rewritten. A quoting slip in a `grep`. Did not restart to test persistence.
- 14, 13 and 33 seconds.
- Host: nothing outside the container.
## s2 seikika
- `init` lists groups but no emails. `token create` offers only a person, so a machine reader borrows someone's account. No PostgreSQL client. The package comes from GitHub and prints Git's detached-HEAD advice. `/readyz` 503 lines are marked ERROR during a normal start.
- Each change showed in about 2 seconds.
- Host: nothing outside the container.
## s3 seikika
- Made its own database with the npm `pg` package. Its first query failed because the tables are in the schema `seikika`, which the guide does not say. The administrator was a guess. Detached-HEAD advice.
- Changes showed in 2 to 5 seconds.
- Host: nothing outside the container.
## b3 backstage
- Followed the guide as written. create-app 56 s, build 12 s, about a minute of change tests. Repeated localhost warnings. Did not restart to test persistence.
- 11, 14 and 34 seconds.
- Host: nothing outside the container.
## b4 backstage
- Followed the guide as written. create-app 59 s, build 13 s, ready after 5 s. Nothing failed. Did not restart to test persistence.
- 5, 10 and 20 seconds.
- Host: nothing outside the container.
## s4 seikika
- Polled `/v1/entities/component:default/zz-probe` for over two minutes and read the 404 as "not there yet". The agent called the route a guess. The route exists, but the slash in the ID must be encoded ([adjudication](../ADJUDICATION.md)).
- No PostgreSQL client or PyYAML. `serve.log` has color codes and every request.
- Host: one `sleep 10`, and one read of the file in which its tool had saved the output of its own command.
## s5 seikika
- Its check first read `owner` and `lifecycle` at the top of each item. They are under `fields`, and the guide's example prints only IDs. Made its own database with the npm `pg` package. Four archives to unpack. `AGENTS.md` is long.
- Each change showed in about 2 seconds.
- Host: nothing outside the container.
## b5 backstage
- Followed the guide as written. create-app 62 s, build 13 s, first start 5 s, a minute of change tests. Repeated localhost warnings.
- 4, 13 and 39 seconds.
- Host: nothing outside the container.
