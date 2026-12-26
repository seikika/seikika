---
title: Assessments connector configuration
description: Settings, record shapes and likely failures for the Assessments connector that every portal runs.
sidebar:
  label: Configuration
  order: 2
---

Seikika declares this connector in every portal as `seikika-assessments`, so most portals never configure it. Install `seikika-connector-assessments` next to `seikika`. The release installers for 0.7.0 and later include it. Releases up to 0.6.0 read assessments with the Workspace connector. [Install a connector](/start/install/#install-a-connector) · [Connector overview](/connectors/assessments/) · [Worked example](/connectors/assessments/example/)

## Settings

| Key | Default | What it does |
|---|---|---|
| `root` | `.` | The directory the globs and each `path` start at, relative to where the command runs. Quotes and citations start at the root of the Git checkout that holds the portal. |
| `exclude` | `[]` | Globs removed from the walk, whatever else matches them. |
| `assessments` | `[]` | Globs of assessment files. Without one, the connector reports nothing. |
| `assessmentManifest` | unset | The portal’s manifest. With it, each file is checked against the portal’s rubrics: whether the rubric exists, whether the assessment covers its current version, and which criteria are due. |

## Choose where assessments live

The core reads `assessments/**/*.y*ml` next to the portal manifest. To keep one rubric’s assessments elsewhere, for example where several portals share them, map the rubric to a directory relative to the portal in `portal.assessmentDirectories`:

```yaml
portal:
  name: payments
  owner: group:payments
  assessmentDirectories:
    crate-design: ../shared/crate-reviews
```

The core passes every directory’s glob and the manifest to the connector. Write an assessment file with `seikika assess brief` and check it with `seikika assess check`. [Assessment files](/operators/assessments/)

## Read the records

| Kind | External ID | Data |
| --- | --- | --- |
| `assessment` | `assessment:<rubric>/<entity>`, such as `assessment:scorecard-quality/scorecard:payments/docs` | `entity`, `rubric`, `path`, `assessor`, `assessorId`, `contributors`, `at`, `verdict`, `verdicts`, `failing`, `unsure`, `summary`, `subjectHash`, `rubricHash`, `rubricValid`, `rubricCurrent`, `dueCriteria`, the files it `cited` and the criteria it left `uncited`, `unquoted` or `unsuggested`, and `independentReview` |
| `finding` | `finding:<rubric>/<entity>#<criterion>` | `assessment`, `subject`, `rubric`, `criterion`, `verdict` (`fail` or `unsure`), `reason`, `suggestion`, `assessor`, `at`, `since` (when the finding was first raised) and `due` |

A file that is not an assessment is logged and skipped. Two files for the same entity and rubric make one record that fails and is not current.

## Fix a likely failure

| Symptom | Cause and fix |
| --- | --- |
| A report says it cannot start `seikika-connector-assessments` | Install the connector in the same directory as `seikika`, or on the path. The [release installer](/start/install/) installs it with the CLI. |
| An assessment shows `rubricValid: false` | The file names a rubric the portal does not declare. Correct `rubric:` or declare the rubric. |
| An assessment shows `rubricCurrent: false` | The rubric changed after the review. Request a new brief and re-assess the criteria in `dueCriteria`. |
| A criterion is listed in `uncited` | Its reason cites no file, id or URL that exists. Name the file that shows the verdict, with its path from the root of the Git checkout. |

To see what the connector reports, run `seikika connector records --portal . --name seikika-assessments` from the checkout.

[Connector implementation](https://github.com/seikika/seikika/tree/main/crates/seikika-connector-assessments/src) · [Portal manifest](/operators/manifest/)
