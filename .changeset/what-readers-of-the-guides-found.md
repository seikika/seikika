---
"seikika": minor
---

Portal pages say what went wrong where readers of the guides had to look in the server's log.

- A portal that accepts access tokens only says so in a browser. It no longer shows a sign-in link that leads back to the same page. Its `401` answers carry `sign_in: null`.
- Operations names each connector that could not be started and the last line it printed. `GET /v1/views/ops` has it as `not_started`.
- An approval that either of two people can give reads "Ann or Platform" instead of `user:ann|group:platform`.
- A withheld part of a page without an owner reads "Visible to its owners and portal admins".
- A finding's page is titled in words and opens with the reviewer's reason and suggestion. The next steps on an entity's page link to its findings.
- Search says what a kind is, and shows the id, when results share a name. Home shows no repository level while sources are being read.
- Back in Documentation returns to the link that was followed, also after a link under "On this page".
- A page opened while the portal starts says so and fills in by itself. Home counts connectors that did not start, and they no longer keep the portal "still reading".
