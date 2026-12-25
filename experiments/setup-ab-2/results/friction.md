# Friction the agents reported

These are the designer's notes from each agent's final report, not the agents' words. The reports
themselves were not kept as files. The last line of each run is its answer about work outside the
container. The host logs beside the grades show the commands. The designer's own note-taking command was
caught at the end of two logs, b3 and s5, and removed from them.

## s1 seikika
- Followed the guide. Added `org.yaml` to `paths`. Three update checks at 2m freshness took about six minutes, the largest cost.
- Python has no yaml module, so the check script was moved to npm packages. User ids are emails, which its name comparison reported as differences.
- Host: one `sleep` between two docker exec calls. Nothing else outside the container.
## b1 backstage
- Followed the guide, with its optional module. create-app 52 s, build 14 s, a fixed 60 s wait, about two minutes of update checks. Nothing failed.
- No web sign-in in production mode. Did not restart to test persistence.
- Host: nothing outside the container.
## b2 backstage
- Followed the guide, with its optional module. create-app 58 s, a fixed 60 s wait, 2 min 20 s of update checks. No psql in the container, so one database check was redone with the app's pg module.
- No web sign-in in production mode. Did not restart to test persistence.
- Host: redirected the output of one docker exec to /tmp/bs.out on the host, read it with tail and deleted it. Nothing else.
## s2 seikika
- Named the administrator `user:default/frank.tiernan` by analogy with groups. `validate` reported 0 errors and the server started, but `/v1/me` said admin: false and a field was redacted. The guide does not say user ids are emails. The fix needed a policy rollout and restarts.
- First comparison script reported 35 false differences, from email ids. Three update checks at 2m freshness took about six minutes, the largest cost.
- `paths` needed `org.yaml`; the example's `platform` group does not exist; no psql or Python yaml.
- Host: nothing outside the container.
## s3 seikika
- Three update checks at 2m freshness took about six minutes, the largest cost.
- Email user ids showed up as mismatches; the guide does not mention them, the package README does. `paths` needed `org.yaml`; the example's `platform` group does not exist; no psql or Python yaml.
- Install, validate, connector records and serve --detach worked first time.
- Host: two `sleep` commands. Nothing else outside the container.
## b3 backstage
- Followed the guide, with its optional module. create-app 58 s, build 12 s. Restarted to test persistence and tested a broken YAML file as well, so the update checks took longer. Printed whole catalog files with long API definitions, which cost tokens.
- No web sign-in in production mode. Startup log is noisy.
- Host: one `sleep 5`. Nothing else outside the container.
## b4 backstage
- Followed the guide, with its optional module. create-app 67 s, build 13 s, fixed waits of 60 s and 45 s, a restart test, a broken YAML file and about five minutes of update checks. Nothing failed.
- No web sign-in in production mode. Startup log is noisy.
- Host: one `sleep 45`. Nothing else outside the container.
## s4 seikika
- Gave `user:default/frank.tiernan` a reader relation it had added; `validate` accepted the wrong id with 0 errors. It corrected the id before the first start. `apiSuppliers` still came back redacted, so it made the person an administrator, which needed one policy replacement and a restart. (Corrected after the [adjudication](../ADJUDICATION.md).)
- The guide assumes a platform group. `paths` needed `org.yaml`. No psql, createdb or Python yaml. Waiting for 2m freshness.
- A stray `-` in seikika.yaml was reported only as "not valid under any of the schemas listed in the 'oneOf' keyword" at /authz/tuples/0.
- Host: a no-op `cat > /dev/null` before one docker exec; one long output saved by the tool and not opened. Nothing else outside the container.
## s5 seikika
- Left out the guide's admin line because no suitable group exists. The token then returned every entity with user emails redacted. The guide does not say so, nor how to set up an identity that reads everything. Fixing it needed a policy replacement and restart, and the update checks were repeated.
- Five update checks at 2m freshness, the largest cost. The guide's `createdb` needs a client that is not there. `paths` needed `org.yaml`. Email ids made owners look different; the guide says "the same entities, IDs and relations" and does not mention it.
- Host: two short `sleep` commands; one long output saved by the tool and not opened. Nothing else outside the container.
## b5 backstage
- Followed the guide, with its optional module. create-app 60 s, build 13 s, a fixed 60 s wait, about two minutes of update checks. No psql in the container. Nothing failed.
- No web sign-in in production mode. Did not restart to test persistence.
- Host: one `sleep 60`. Nothing else outside the container.
