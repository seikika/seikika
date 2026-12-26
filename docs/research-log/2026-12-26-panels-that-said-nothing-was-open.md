---
date: 2026-12-26
---

# Panels that said nothing was open

**Result.** Some of the new [tool panels](../design/tool-panels.md) left out what a team most needs to see, and
said that nothing was there. Five faults are fixed. Reading the Backstage plugins' own code, READMEs and changelogs
beside the packages found them. The earlier stand-ins could not, because they held only answers to the
requests we had thought of.

| Fault | What a reader saw | Evidence |
|---|---|---|
| PagerDuty lists incidents of the last month unless asked for more | "No open incidents", with one open for longer | [PagerDuty's API description](https://github.com/PagerDuty/api-schema): "default is 1 month" |
| The newest 20 security alerts were read, and nothing said there were more | An older critical alert was missing | GitHub sorts by creation. The panel now asks for critical and high ones by themselves |
| A Jenkins folder or multibranch project has jobs and no builds | "The job has no builds", while a branch was failing | Jenkins 2.346.3 in a container, with a folder of four jobs |
| An Argo CD application can have no health status yet | "1 of 1 records could not be shown" | A stand-in without the status |
| A tool can send one `Link` header for each relation | A full read ended after its first page, so later records would count as gone | A stand-in with `self` and `next` in two headers |

The portal read the real Jenkins after the fix: the failed job came first, then the one that was building, the
one without a build and the one that succeeded. The other four were tried on stand-ins only.

## Not fixed here

- Several forms of annotation are not read. The guide said that catalog files could stay as they are, and now
  lists the forms.
- A request under `with` reads one page. Its reference now says so.
- A level can be granted while one of its rules has no data. The scorecard page said otherwise and is
  corrected. Whether it should be granted is a question for the owner of scorecards.
- An image or link inside a decision record folder works. The guide said it did not.
