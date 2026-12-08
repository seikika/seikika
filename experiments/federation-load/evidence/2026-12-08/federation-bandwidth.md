# Seikika federation and bandwidth

Each child publishes a report snapshot. A parent pulls those publications, applies
its source-audience rules and can republish the composed tree. A live parent can
read a staged file, Git, a served report URL or a command. In the load test, all
three child-to-parent links used live URLs and every portal used PostgreSQL.

## Live portal

Arrows show data flowing toward the reader. The parent initiates the source
requests. A served child shapes its publication for the parent’s reader token.

```mermaid
flowchart LR
    Inputs["Connector inputs"]
    Pg[("PostgreSQL<br/>per served portal")]
    Primary["Primary portal<br/>derives and publishes"]
    Division["Division portal<br/>includes Primary"]
    Peer["Peer portal"]
    Root["Root portal<br/>composes sources"]
    Live["Live browser<br/>parses and renders grid"]

    Inputs --> Pg
    Pg -->|"A · input snapshot"| Primary
    Primary -->|"B · child report"| Division
    Division -->|"B · nested report"| Root
    Peer -->|"B · child report"| Root
    Root -->|"C · report API"| Live

    classDef storage fill:#e5f5f4,stroke:#559895,color:#173438;
    classDef portal fill:#e9efff,stroke:#7a92cb,color:#1b315a;
    classDef reader fill:#f0ecfb,stroke:#9e8dbd,color:#30264a;
    class Inputs,Pg storage;
    class Primary,Division,Peer,Root portal;
    class Live reader;
```

## Static report

```mermaid
flowchart LR
    Repo["Repository inputs<br/>manifest and connector records"]
    Sources["Public child publications<br/>file · Git · URL · command"]
    Build["CI build<br/>seikika report"]
    Host["Static host or CDN<br/>published web assets"]
    Static["Static browser<br/>parses and renders report"]

    Repo --> Build
    Sources -->|"Read once per build"| Build
    Build -->|"Publish snapshot and UI"| Host
    Host -->|"D · HTML / JS / snapshot"| Static

    classDef storage fill:#e5f5f4,stroke:#559895,color:#173438;
    classDef portal fill:#e9efff,stroke:#7a92cb,color:#1b315a;
    classDef reader fill:#f0ecfb,stroke:#9e8dbd,color:#30264a;
    class Repo,Sources storage;
    class Build,Host portal;
    class Static reader;
```

The static build consumes only sources declared public. The standalone HTML
embeds the snapshot. Astro path routing publishes it once as a shared
`data.json` asset. Browsing uses the snapshot from that build. The same
`report.json` format can also be supplied as a source to a live parent.

## Where the bytes move

| Link | Observed result | Factor that drives bandwidth |
| --- | --- | --- |
| **A · PostgreSQL → portal** | The separate SQL test streamed **4.68 GB in 25–26 s** at 524,288 rows. | A full input read moves the entire stored record set. The test measured the database stream before portal derivation. |
| **B · Child → parent** | At 1,536 rows, Primary returned **15.50 MiB** and Peer returned **5.20 MiB**. At 1,584 rows, Root rejected Division’s nested publication at the **16 MiB per-source cap**. Primary’s own publication was still **15.98 MiB**. | Each changed publication carries its nested reports across another hop. An unchanged HTTP source can return **304** with no report body. |
| **C · Live portal → browser** | At 1,536 rows, Root returned **20.79 MiB**. Grid ready was **1.20 s** and median Lighthouse was **63**. At 1,024 rows, the equivalents were **13.93 MiB**, **1.05 s** and **64**. | The tested grid fetches the composed report from `/v1/views/report?partial=true`, then parses it and renders the grid. |
| **D · Static host → browser** | Static transfer bytes and Lighthouse are still to be measured. | A build moves child publications to the builder. Readers then download the published snapshot from the static host, subject to browser and host caching. |

The report sizes are serialized payload sizes from the test. Actual bytes on a
deployed link depend on compression and caching. For scale, **16 MiB takes about
1.34 s at 100 Mb/s or 13.4 s at 10 Mb/s** before transport and processing overhead.
The live child HTTP fetch currently has a **15 s timeout**. The Lighthouse results
came from the local runner. At the test's rate of 10 full Root responses/s,
the 20.79 MiB payload amounts to about **208 MiB/s (1.74 Gb/s)** before
compression or cache reuse.

## Planning sequence

1. **Measure each link.** Replay the same fixture on a shaped network. Record
   serialized bytes, transferred bytes, refresh frequency and the share of 304s
   on each federation hop. Measure static and live first view and revisit with
   equivalent visible data. Pair Lighthouse with grid-ready time.
2. **Shrink the first load and the federation payload independently.** Trial the
   existing child summaries and single-child endpoint for live drill-down.
   For the cross-source grid, prototype fetching the fields needed for the first
   view and loading details on demand. Evaluate partitioned or incremental
   publication separately for the upstream 16 MiB boundary.
3. **Profile snapshot refresh as update volume grows.** Compare full reads with
   an incremental input path under the same mutation workload. The direct
   PostgreSQL experiment recorded 44,365 indexed reads/s at four clients on the
   largest tier. Use per-operation evidence to decide where index changes help.

## Sources

- [Federated storage and publication behavior](../../../../docs/design/federated-storage.md)
- [Live portal fetch code](../../../../npm/ui/src/components/PortalApp.vue#L23)
- [Static HTML and report JSON output](../../../../crates/seikika-cli/src/report.rs#L874)
- [Astro report delivery](../../../../npm/report-ui/README.md)
- [Federated catalog measurements](../../../../docs/research-log/2026-12-08-federated-catalog-capacity-on-postgresql.md)
- [Direct PostgreSQL measurements](../../../../docs/research-log/2026-12-08-postgresql-catalog-capacity.md)
