<script setup lang="ts">
/**
 * Investigate workflow activity in a connected portal.
 * @pageId github-actions
 * @audience operator
 * @task inspect-workflows
 * @alternative operations - Operations checks the health of the portal itself.
 */
import { computed } from "vue";
import type { ReportData } from "@seikika/astro-report/types";

const props = defineProps<{ data: ReportData }>();

interface Workflow {
  id: string;
  name: string;
  findings: number | null;
}

const repositories = computed(() => {
  const { catalog, entities = {} } = props.data;
  const byName = new Map<string, { name: string; id?: string; workflows: Workflow[] }>();
  function repository(name: unknown) {
    // GitHub owner/repository names are case-insensitive.
    if (typeof name !== "string" || !/^[\w.-]+\/[\w.-]+$/.test(name) ||
      name.split("/").some((part) => part === "." || part === "..")) return;
    const key = name.toLowerCase();
    const existing = byName.get(key);
    if (existing) return existing;
    const entry: { name: string; id?: string; workflows: Workflow[] } = { name, workflows: [] };
    byName.set(key, entry);
    return entry;
  }
  for (const id of catalog.Repository ?? []) {
    const entry = repository(entities[id]?.fields.name);
    if (entry) entry.id = id;
  }
  for (const id of catalog.Workflow ?? []) {
    const fields = entities[id]?.fields;
    if (!fields) continue;
    const entry = repository(fields.repository);
    if (!entry) continue;
    const name = typeof fields.path === "string" ? fields.path.split("/").at(-1) || id : id;
    const findings = fields.audited === true && Array.isArray(fields.findings) ? fields.findings.length : null;
    entry.workflows.push({ id, name, findings });
  }
  return [...byName.values()].sort((left, right) => left.name.localeCompare(right.name)).map((entry) => ({
    ...entry,
    audited: entry.workflows.filter((workflow) => workflow.findings !== null).length,
    withFindings: entry.workflows.filter((workflow) => (workflow.findings ?? 0) > 0).length,
    workflows: entry.workflows.sort((left, right) => left.name.localeCompare(right.name)),
  }));
});
const workflowCount = computed(() => repositories.value.reduce((total, repository) => total + repository.workflows.length, 0));
const unassigned = computed(() => (props.data.catalog.Workflow?.length ?? 0) - workflowCount.value);
const repositoryCoverage = computed(() => repositories.value.filter(({ workflows }) => workflows.length > 0).length);
const workflowScorecards = computed(() => Object.entries(props.data.scorecards)
  .filter(([, card]) => card.kind === "Workflow")
  .map(([id, card]) => ({ id, title: card.title || id })));
const entityHref = (id: string) => "#entity/" + encodeURIComponent(id);
</script>

<template>
  <section class="view" aria-labelledby="github-actions-heading">
    <h2 id="github-actions-heading">GitHub Actions</h2>
    <p v-if="unassigned" role="status">
      {{ unassigned }} {{ unassigned === 1 ? "workflow has" : "workflows have" }} no usable repository name.
      Repository counts exclude these workflows.
      <a href="#catalog/Workflow">Inspect the workflow catalog</a> and check the owner/repository field.
    </p>
    <ul v-if="workflowScorecards.length" aria-label="Workflow scorecards">
      <li v-for="card in workflowScorecards" :key="card.id">
        <a :href="'#scorecard/' + encodeURIComponent(card.id)">{{ card.title }}</a>
      </li>
    </ul>
    <template v-if="repositories.length">
      <p>Observed {{ workflowCount }} {{ workflowCount === 1 ? "workflow" : "workflows" }} across {{ repositoryCoverage }} of {{ repositories.length }} repositories in scope.</p>
      <p class="sub">
        Audits cover workflow files on each repository's default branch. Follow the Runs link for job results and history.
      </p>
      <div class="repository-list">
        <article v-for="repository in repositories" :key="repository.name.toLowerCase()" :aria-label="repository.name">
          <header>
            <h3>
              <a v-if="repository.id" :href="entityHref(repository.id)">{{ repository.name }}</a>
              <template v-else>{{ repository.name }}</template>
            </h3>
            <a :href="'https://github.com/' + repository.name + '/actions'" :aria-label="'Workflow runs for ' + repository.name">Runs</a>
          </header>
          <template v-if="repository.workflows.length">
            <p class="sub">{{ repository.audited }} audited<span v-if="repository.audited"> · {{ repository.withFindings }} with findings</span></p>
            <details>
              <summary>{{ repository.workflows.length }} observed</summary>
              <ul>
                <li v-for="workflow in repository.workflows" :key="workflow.id">
                  <a :href="entityHref(workflow.id)">{{ workflow.name }}</a>
                  <span class="sub"> · {{ workflow.findings === null ? "Audit unavailable" : workflow.findings === 0 ? "Clean audit" : workflow.findings + " findings" }}</span>
                </li>
              </ul>
            </details>
          </template>
          <p v-else class="sub">No workflows observed</p>
        </article>
      </div>
    </template>
    <p v-else-if="!unassigned" class="sub">No GitHub repositories or workflows are visible in this scope.</p>
  </section>
</template>

<style scoped>
.repository-list { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 19rem), 1fr)); gap: 1rem 1.5rem; }
.repository-list article { min-width: 0; overflow-wrap: anywhere; }
.repository-list header { display: flex; align-items: baseline; justify-content: space-between; gap: 0.75rem; }
.repository-list h3, .repository-list p { margin-block: 0 0.4rem; }
.repository-list summary { cursor: pointer; }
.repository-list ul { margin-block: 0.5rem 0; padding-inline-start: 1.25rem; }
</style>
