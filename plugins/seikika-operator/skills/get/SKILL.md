---
name: get
description: >-
  Reads one entity from a running portal, including where each field came from. Use when an agent needs the current value of one id, and after the server is up.
---

# seikika get

Prerequisite. The portal is running and your credentials allow reads.

1. Confirm the running portal's URL and the entity ID. Use `seikika search` if you only know its name.
2. Request the fields you need. Use JSON when passing the result to another tool.
3. Read source annotations before attributing a value to its author.

```
seikika get crate:seikika-expr -o json
```

If the request fails, check the portal connection first. If it responds, verify the ID and your read access.

## Command reference

Generated from `seikika get --help`.

```text
Read one entity (fields and where each came from)

Usage: seikika get [OPTIONS] <ID>

Arguments:
  <ID>  Entity id, e.g. repository:payments-api

Options:
      --fields <FIELDS>  Comma-separated fields to return (default: every visible field)
      --url <URL>        Portal URL [env: SEIKIKA_URL=] [default: http://127.0.0.1:8080]
      --token <TOKEN>    Personal access token [env: SEIKIKA_TOKEN=]
      --as <AS_USER>     Dev servers only: act as this user [env: SEIKIKA_AS=]
  -o, --output <OUTPUT>  Output: md (default), json or yaml [default: md]
  -h, --help             Print help
```
