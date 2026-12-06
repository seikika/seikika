---
date: 2026-12-04
pr: 361
commit: e88ff08aeb
---

# Reserved kinds

Eight rounds of page mocks for the kinds Seikika ships led to
[reserved-kinds.md](../design/reserved-kinds.md) and four decisions (D01M91JBXQ58ZQ5ECCKPE4DJB9W,
D01M91JBYV2Z4TGTJ6YQ1XVXJ61, D01M91JBZYCJTWTDF6KFTVT5YPK, D01M91JC11SHN4M9K4K4T60AV3Q).
What was checked by hand before deciding:

| Question | Method | Finding |
|---|---|---|
| Can a portal extend a package's kind today? | Read `crates/seikika-model/src/extend.rs` and `validate.rs` | Yes, through namespaced `kindExtensions`; redeclaring is `xref.duplicate`, and nothing protects model kinds |
| Can an operator set display on a package's kind? | Read `manifest.rs` (`PortalDisplay`, `KindExtension.display`) | No: only `focus` and namespace order, and an extension's own facts |
| Which of `meta-scoring`'s 202 fields are opinions? | Classified every field of its 11 kinds by description | 28: review state over its own rubrics, text heuristics, and facts naming its own cards; 13 of them are computed in Rust by `describe portal` |
| Which portals declare a reserved name? | `grep` over every manifest | `Group`/`User` in five examples and `seikika init`'s catalog; `Portal` in federated-actions/org; `Assessment` in `.seikika/writing` |
| What org structures must `Group` hold? | Read the sixteen `examples/enterprise-federation/orgs` scenarios and `seikika-org`'s `Team` | a reporting parent, a type, and six interaction modes (collaboration, x-as-a-service, facilitating, dotted-line, reports-to, member) |
| Are actions entities? | Read `seikika-api/src/report.rs` and `report-ui/src/lib/meta-catalog.ts` | No: the report lists them and the UI invents `action:<portal>/<name>` ids |

The Team, User and Action pages were mocked on the reference portal's fixture snapshot
(`seikika report examples/reference-portal --fixtures -o web`), with its real groups, members,
ownership claims, levels and FGA relations.
