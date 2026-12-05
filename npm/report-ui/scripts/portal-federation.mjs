import assert from "node:assert/strict";

export async function checkPortalFederation(browser, origin) {
  const workflow = "workflow:example/app/.github/workflows/ci.yml";
  const repositories = ["repository:example/app", "repository:example/docs"];
  const fresh = {
    portal: "Federated fixture",
    viewerMethod: "guest",
    snapshot: "1.fixture",
    federationStatus: { pending: true, code: "reading-public-sources", detail: "Reading fixture sources" },
    catalog: { Repository: repositories },
    entities: {
      [repositories[0]]: { fields: { name: "example/app" } },
      [repositories[1]]: { fields: { name: "example/docs" } },
    },
    children: [{
      key: "app",
      title: "App",
      report: {
        portal: "App",
        catalog: { Workflow: [workflow] },
        kinds: { Workflow: { fields: { repository: { type: "string" }, audited: { type: "boolean" }, findings: { type: "list" } } } },
        entities: {
          [workflow]: {
            fields: { repository: "example/app", path: ".github/workflows/ci.yml", audited: true, findings: [] },
          },
        },
        scorecards: { "fixture-security": { kind: "Workflow", title: "Fixture workflow audit", levels: ["gold"], rules: {} } },
        scores: {},
      },
    }],
    scorecards: {},
    scores: {},
  };

  const page = await browser.newPage();
  try {
    let status = 200;
    let body = fresh;
    let etag = '"initial"';
    const reportPath = "/v1/views/home?public_catalog=true";
    const reportUrl = (url) => String(url).endsWith(reportPath);
    await page.clock.install();
    await page.route(reportUrl, async (route) => {
      await route.fulfill(status === 304
        ? { status, headers: { etag } }
        : { status, headers: { etag }, json: body });
    });
    async function refresh(nextStatus, expectedEtag) {
      status = nextStatus;
      const received = page.waitForResponse((response) => reportUrl(response.url()) && response.status() === nextStatus);
      await page.clock.runFor(10_000);
      const response = await received;
      assert.equal(await response.request().headerValue("if-none-match"), expectedEtag);
    }

    await page.goto(new URL("#catalog/Workflow", origin).href);
    const search = page.locator('#kind-list input[type="search"]');
    await search.fill("ci");
    await page.waitForURL((url) => url.hash === "#catalog/Workflow?q=ci");
    await search.evaluate((element) => { element.dataset.beforeRefresh = "true"; });
    etag = '"catalog"';
    body = structuredClone(fresh);
    body.snapshot = "2.fixture";
    body.children[0].report.kinds.Workflow.description = "Updated workflow catalog description";
    await refresh(200, '"initial"');
    await page.getByText("Updated workflow catalog description", { exact: true }).waitFor();
    assert.equal(await search.getAttribute("data-before-refresh"), "true");
    assert(await search.evaluate((element) => document.activeElement === element));
    assert.equal(await search.inputValue(), "ci");

    await page.getByRole("link", { name: "GitHub Actions", exact: true }).click();
    await page.getByText("Observed 1 workflow across 1 of 2 repositories in scope.").waitFor();
    assert.equal(await page.getByRole("link", { name: "Fixture workflow audit" }).getAttribute("href"),
      "#scorecard/" + encodeURIComponent("@app/fixture-security"));
    const docs = page.getByRole("article", { name: "example/docs" });
    await docs.getByText("No workflows observed").waitFor();
    assert.equal(await docs.getByRole("link", { name: "Workflow runs for example/docs" }).getAttribute("href"),
      "https://github.com/example/docs/actions");
    const row = page.getByRole("article", { name: "example/app" });
    await row.getByText("1 observed", { exact: true }).click();
    const detail = row.getByRole("link", { name: "ci.yml" });
    await detail.waitFor();
    assert.equal(await detail.getAttribute("href"), "#entity/" + encodeURIComponent("@app/" + workflow));

    await page.getByRole("button", { name: /Explore (catalog|federation)/ }).first().click();
    const explorer = page.getByRole("dialog");
    await explorer.waitFor();
    await refresh(304, '"catalog"');
    assert(await explorer.isVisible());
    await refresh(503, '"catalog"');
    await page.getByText("Report refresh temporarily unavailable. Showing the last public snapshot.").waitFor();
    assert(await explorer.isVisible());

    etag = '"changed"';
    body = { ...fresh, snapshot: "3.fixture", catalog: { ...fresh.catalog, Repository: repositories.slice(0, 1) } };
    await refresh(200, '"catalog"');
    await page.getByText("Observed 1 workflow across 1 of 1 repositories in scope.").waitFor();
    assert(await explorer.isVisible());
    await page.keyboard.press("Escape");
    await detail.waitFor();

    await refresh(403, '"changed"');
    await page.getByText("Your account does not have access to this view.", { exact: false }).waitFor();
    await detail.waitFor({ state: "detached" });
  } finally {
    await page.close();
  }

  // A link shared with repository grouping can arrive before all its sources.
  const grouped = await browser.newPage();
  try {
    await grouped.clock.install();
    let incoming = fresh;
    await grouped.route((url) => url.pathname === "/v1/views/home", (route) => route.fulfill({ json: incoming }));
    await grouped.goto(new URL("#catalog/Workflow?group=repository", origin).href);
    await grouped.getByRole("button", { name: "Cards", pressed: true }).waitFor();
    const docsWorkflow = "workflow:example/docs/.github/workflows/docs.yml";
    const newSource = structuredClone(fresh.children[0]);
    newSource.key = "docs";
    newSource.title = "Docs";
    newSource.report.catalog.Workflow = [docsWorkflow];
    newSource.report.entities = {
      [docsWorkflow]: { fields: { repository: "example/docs", path: ".github/workflows/docs.yml", audited: true, findings: [] } },
    };
    incoming = { ...fresh, snapshot: "2.fixture", children: [...fresh.children, newSource] };
    await grouped.clock.runFor(10_000);
    await grouped.getByRole("button", { name: "Grid", pressed: true }).waitFor();
    await grouped.getByRole("button", { name: "Stop grouping by Source" }).waitFor();
    await grouped.getByRole("button", { name: "Cards" }).click();
    await grouped.clock.runFor(10_000);
    await grouped.getByRole("button", { name: "Cards", pressed: true }).waitFor();
  } finally {
    await grouped.close();
  }

  // A signed-in failure clears the private view. Its retry needs the body, even if unchanged.
  const signedIn = await browser.newPage();
  try {
    await signedIn.clock.install();
    await signedIn.route((url) => url.pathname === "/v1/views/home", (route) => route.fulfill({ status: 204 }));
    let attempt = 0;
    const privateReport = { ...fresh, viewerMethod: undefined, viewer: "fixture-user" };
    await signedIn.route((url) => url.pathname === "/v1/views/report", async (route) => {
      if (++attempt === 2) {
        assert.equal(await route.request().headerValue("if-none-match"), '"private"');
        await route.fulfill({ status: 503 });
      } else {
        assert.equal(await route.request().headerValue("if-none-match"), null);
        await route.fulfill({ json: privateReport, headers: { etag: '"private"' } });
      }
    });
    await signedIn.goto(new URL("#github-actions", origin).href);
    const identity = signedIn.getByText("Signed in as fixture-user");
    await identity.waitFor();
    await signedIn.clock.runFor(10_000);
    await signedIn.getByText("The service is temporarily unavailable.", { exact: false }).waitFor();
    await identity.waitFor({ state: "detached" });
    await signedIn.clock.runFor(1_000);
    await identity.waitFor();
  } finally {
    await signedIn.close();
  }
}
