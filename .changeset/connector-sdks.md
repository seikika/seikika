---
"@seikika/connector": minor
"seikika-connector": minor
---

Install the stdio connector SDK from npm or PyPI to write and test a record source. Generate a reader and portal manifest with `python -m seikika_connector init DIR` or `npm exec -- seikika-connector-init DIR`. Existing scan and lookup callbacks continue to work. Readers can load host configuration and request a retry after a transient upstream failure. Both distributions ship type information and validate record data before sending it to the host.
