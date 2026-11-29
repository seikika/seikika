# Grist screen catalog with GitLab fixtures

Designers record verdicts and notes in Grist. The catalog steward changes assessment definitions in Git, runs the branch against fixtures, and previews the difference before publishing. App teams own the Backstage-style `catalog-info.yaml` and screenshots in their GitLab projects. This example exercises the operator SDLC and the field authority described in Seikika's designs. [Operator SDLC](../../docs/design/sdlc.md) · [Field ownership](../../docs/design/source-of-truth.md)

| Source | Owns |
| --- | --- |
| Checkout and Accounts repositories | Stable component IDs, names, titles, owners, routes, Figma links, screenshots, evidence revisions |
| Catalog repository | Assessment definitions, table schema, import, access rules and traffic fixture |
| Grist editors | Verdicts and notes for current reviews, with Grist document history |

The fixtures have two screens, a reusable component, a measured zero, and a component without a traffic measure. Screenshots are synthetic PNGs and Figma URLs are placeholders. Traffic is a frozen pageview fixture with an explicit date window. [Checkout metadata](fixtures/repositories/checkout/catalog-info.yaml) · [Accounts metadata](fixtures/repositories/accounts/catalog-info.yaml) · [Traffic](fixtures/traffic.json)

## Run the local example

From this directory, install dependencies in a Python environment and check the catalog. The checks need Python 3.10+ and can run offline after installation.

```sh
python -m pip install -r requirements.txt
python -m unittest -v
python catalog.py check
```

Expect 3 `Screens`, 2 `Assessments`, and 6 `Reviews`. Start the loopback-only Grist demo, then open <http://127.0.0.1:8484/o/catalog/login>. In the Home workspace, create a blank document. Use **Profile settings → API** to create a key for the local demo owner. The document ID is the first path segment after `/o/catalog/` in the document URL.

```sh
docker compose up -d
export GRIST_API_URL=http://127.0.0.1:8484/o/catalog/api
export GRIST_DOC_ID='your-document-id'
```

Set `GRIST_API_KEY` in your shell from the key you created. To open local evidence links from Grist, run `python -m http.server 8765 --bind 127.0.0.1` in this directory in a separate terminal and set `FIXTURE_URL=http://127.0.0.1:8765`. GitLab mode generates commit-specific evidence links instead.

```sh
python catalog.py publish
python catalog.py publish
```

Open `Reviews`, filter `Current` to true, and fill or paste `Verdict` and `Notes`. A repeat publish should report zero actions and preserve the edit. In a shared Grist instance, use normal authentication, keep the publisher credential with the document Owner, and share the document with Design as Editors after the first publish. The installed access rules allow Editors to update verdicts and notes on current reviews and give the Owner responsibility for publishing and schema changes. The loopback Compose instance uses one local identity to simplify the demo. [Grist access rules](https://support.getgrist.com/access-rules/)

## Rehearse a change on a branch

1. Save a copy of this directory as a base, or export its committed revision with `git archive`.
2. Add the following entry to `assessments` in [catalog.yaml](catalog.yaml).

   ```yaml
   - id: keyboard
     title: Keyboard navigation
     scope: [screen]
     question: Can a keyboard user operate the controls needed to finish the task?
   ```

3. Run `python -m unittest -v`, `python catalog.py check`, and `python catalog.py plan --base /path/to/base`. The preview should add one definition and two reviews with no retirements. For a visual preview, run `publish` against a separate blank Grist document set in `GRIST_DOC_ID`.
4. Publish the reviewed change to the live document. Change an existing question in a second branch to see the distinction. The old review rows become non-current and retain their verdicts. New rows are ready for review. The app team can likewise bump `catalog.example.com/review-revision` when the evidence for a screen changes. A traffic-only update preserves current verdicts.

The publisher adds missing columns and rejects conflicting column types. It marks removed catalog rows non-current and retains their data. Use a dedicated document and serialize publishes. The example treats table or column deletion, type conversion, and access policy upgrades as explicit migrations.

## Propose an assessment from Seikika

[The steward portal](steward/seikika.yaml) turns an assessment title, review question, and scope into a GitLab merge request. The title also supplies the stable ID. The action tests the proposed definition against the fixtures, previews the YAML diff, and pushes a review branch after confirmation. [Change executor](../../docs/design/forges.md)

Run these commands from the root of a writable clone of the GitLab operator project. Install the Python requirements and OpenFGA. Configure the clone's Git credential with a GitLab account that can push a proposal branch. For self-managed GitLab, add a `forges` entry with the GitLab instance URL and `type: gitlab` to the portal manifest.

```sh
seikika validate examples/grist-screen-catalog/steward
seikika test examples/grist-screen-catalog/steward
seikika serve examples/grist-screen-catalog/steward --fixtures --listen 127.0.0.1:18087
```

1. Open <http://127.0.0.1:18087/?as=design-steward#actions> and select **propose-assessment**. Enter **Keyboard navigation**, a review question, and **Screens**.
2. Select **Preview action**, inspect the diff, then select **Dispatch action**. Open the merge request from the run result.
3. In GitLab, open **Catalog preview** in the merge request or read the preview job log. The preview should list Payment and Account settings. A Design maintainer reviews the change and merges after the pipeline passes.
4. Run **publish-catalog** from the protected default branch pipeline. In Grist, filter current reviews for **Keyboard navigation** and enter a verdict. Check that the existing mobile and i18n reviews retain their verdicts and notes.

The example's [access model](steward/roles.fga) grants the action to `design-steward`. The loopback demo passes identities through `?as=`. Use normal authentication for a shared portal and assign the steward role through the authorization model. In GitLab, give the proposer branch permissions and Design maintainers permission to merge the protected default branch. Enable **Pipelines must succeed** to make the preview checks a merge requirement. GitLab Free supports recording an approval and leaves mandatory approval rules to paid plans. [GitLab merge request approvals](https://docs.gitlab.com/user/project/merge_requests/approvals/)

## Host fixtures and run the operator workflow on GitLab

Create two projects called `checkout` and `accounts` in the same group. Make the contents of the corresponding [fixture directories](fixtures/repositories) the roots of those repositories, commit, and push them. Each contains `catalog-info.yaml` and its own PNG evidence. Use a read-only GitLab token for private projects. Set the project refs in [catalog.yaml](catalog.yaml) to commit SHAs when you want an exact, repeatable preview and publish. The default `main` refs make it easy to try the demo.

```sh
export GITLAB_FIXTURE_GROUP='your-group'
# For a self-managed GitLab, also set GITLAB_URL.
# For private projects, set GITLAB_READ_TOKEN with read_api access.
python catalog.py check
python catalog.py plan --base /path/to/base
python catalog.py --verify-fixtures publish
```

The importer uses GitLab's Repository Files API. Its source and screenshot links point to the commit returned by GitLab. The stable catalog ID comes from the Backstage entity reference. It stays the same when the repo's default branch or the screen's route changes. [GitLab Repository Files API](https://docs.gitlab.com/api/repository_files/) · [Backstage descriptors](https://backstage.io/docs/features/software-catalog/descriptor-format/)

To exercise [the GitLab pipeline](.gitlab-ci.yml), put this checkout in an operator project. After the initial import, set the project's CI configuration file to `examples/grist-screen-catalog/.gitlab-ci.yml`. Merge requests test the checked-in fixture snapshot and show the affected screens in the **Catalog preview** artifact and job log. The JSON plan is also available as a job artifact. When changing remote fixture refs, refresh the corresponding local fixtures and run the GitLab-backed plan as well. The protected default branch provides a manual, serialized publish job. It checks that the GitLab metadata and screenshots match the tested fixture copies before touching Grist. Set `GITLAB_FIXTURE_GROUP`, `GRIST_API_URL`, and `GRIST_DOC_ID` in the operator project's CI/CD variables. Set `GITLAB_URL` there for self-managed GitLab. Store `GRIST_API_KEY` as a masked, protected variable and add a protected `GITLAB_READ_TOKEN` for private fixture projects. The job's runner needs network access to Grist and the fixture repositories.
