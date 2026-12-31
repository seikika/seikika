---
"seikika": patch
---

On the Backstage surface, entities whose IDs lead to the same Backstage reference, such as `component:acme/pay+api` and `component:acme/pay-api`, each get a reference with their own ending. The reference without an ending then answers `404`. So adding an entity with a similar ID can end a reference that a client has stored, and nothing reports it yet. Before, the first ID in alphabetical order had it. With `deployment`, a reference that several entities claim as theirs in that Backstage names none of them either. If you store references to such entities, look them up once after the upgrade. Every other reference stays the same.
