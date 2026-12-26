<script setup lang="ts">
/**
 * What a reserved kind's entity is, in its own terms (reserved-kinds.md §5): a scorecard's results,
 * a rule's outcomes, a track's scorecards, a campaign's progress, a rubric's or assessment's
 * criteria, a kind's entities, a field's values, a group's or user's holdings, an action's contract,
 * a language's size and checks, a unit's ecosystem, subject and languages.
 * The model kinds with a dedicated view show that view's body, under the page's own heading.
 */
import { computed } from "vue";
import Badge from "@seikika/ui/components/Badge.vue";
import ShareBar from "@seikika/ui/components/ShareBar.vue";
import { formatShare } from "@seikika/ui/share-bar";
import AssessmentView from "../../AssessmentView.vue";
import { hrefTo } from "../../lib/nav";
import { catalogEntityPath, kindListPath } from "../../lib/routes";
import { languageMark, languageParts, languagesHref, type LanguageMark } from "../../lib/languages";
import { title } from "../../lib/rings";
import { fmt, plural } from "../../lib/words";
import CampaignView from "../../views/CampaignView.vue";
import RuleView from "../../views/RuleView.vue";
import ScorecardBody from "../../views/ScorecardBody.vue";
import TrackView from "../../views/TrackView.vue";
import OwnRows from "../own/OwnRows.vue";
import { fieldOwn, fieldsOf, groupOwn, inThisReport, kindOwn, list, ownView, portalOwn, str, userOwn } from "../own/own";
import type { BlockContext } from "../types";

const props = defineProps<{ ctx: BlockContext; params: Record<string, unknown> }>();
const view = computed(() => ownView(props.ctx));
const f = computed(() => fieldsOf(props.ctx));
// Each kind's own content, worked out once per entity rather than once per use in the template.
const group = computed(() => props.ctx.kind === "Group" ? groupOwn(props.ctx) : undefined);
const user = computed(() => props.ctx.kind === "User" ? userOwn(props.ctx) : undefined);
const kind = computed(() => props.ctx.kind === "Kind" ? kindOwn(props.ctx) : undefined);
const field = computed(() => props.ctx.kind === "Field" ? fieldOwn(props.ctx) : undefined);
const portal = computed(() => props.ctx.kind === "Portal" ? portalOwn(props.ctx) : undefined);
// A language's profile in the words the Language list and the Overview use: yes, missing or not needed.
const profileText = computed(() => {
  const fields = f.value;
  const missing = Number(fields.ungovernedFiles) || 0;
  if (fields.profiled === true || fields.coverage === "yes") return "Yes: its profile names the tools and standards that check it";
  if (fields.coverage === "missing" || missing > 0) return "Missing: " + plural(missing, "file") + (missing === 1 ? " needs one" : " need one") + ", since no policy covers " + (missing === 1 ? "it" : "them");
  return "Not needed: every file is left out (excluded, generated or vendored)";
});
// The files no profile is expected to govern, and why. A left-out file either matches the portal's
// `exclude` list or is generated or vendored with no dialect naming it, so the parts add up to the total.
// generatedFiles and vendoredFiles count Linguist's classes, which also take in files the profile
// checks, such as `.github/` workflows, so they cannot explain this count.
const leftOutText = computed(() => {
  const fields = f.value;
  const total = Number(fields.leftOutFiles) || 0;
  if (!total) return "";
  const excluded = Math.min(Number(fields.excludedFiles) || 0, total);
  const why = [[excluded, "excluded by the portal"], [total - excluded, "generated or vendored"]] as const;
  return plural(total, "file") + ": " + why.filter(([n]) => n > 0).map(([n, word]) => fmt(n) + " " + word).join(", ");
});
// Linguist's classes, named as Linguist's so that they are not read as parts of the left-out count:
// a file can be in more than one, a dialect can still check a generated file, and Linguist's vendored
// paths such as `.github/` stay in policy. Which files are left out is the line above. Documentation
// only keeps a file out of share, which the share line says, so it is not listed here.
const classesText = computed(() => {
  const fields = f.value;
  const parts = [[fields.generatedFiles, "generated"], [fields.vendoredFiles, "vendored"]] as const;
  const shown = parts.map(([n, word]) => [Number(n) || 0, word] as const).filter(([n]) => n > 0);
  if (!shown.length) return "";
  return shown.map(([n, word]) => fmt(n) + " " + word).join(", ") + ", as Linguist classes them"
    + (shown.length > 1 ? "; a file can be both" : "")
    // A record from before leftOutFiles says nothing about what is left out.
    + (fields.leftOutFiles === undefined || fields.leftOutFiles === null ? ""
      : Number(fields.leftOutFiles) > 0 ? ". Files left out, above, are counted by policy" : ". None is left out");
});
// A language's place in the whole, the tools its profile names, and the scorecards it is rated by.
const language = computed(() => {
  if (props.ctx.kind !== "Language") return undefined;
  const fields = f.value;
  const D = props.ctx.data;
  const tokei = (fields.tokei ?? {}) as Record<string, unknown>;
  const lines = typeof tokei.codeShare === "number" ? tokei.codeShare : typeof fields["tokei.codeShare"] === "number" ? fields["tokei.codeShare"] as number : undefined;
  const tools = list(fields.tools).map(text => {
    const m = /^(.+?) \((.+)\)$/.exec(text);
    return { text, name: m ? m[1] : text, role: m ? m[2].split(",")[0].trim() : "", detail: m ? m[2] : undefined };
  });
  const standards = list(fields.standards).map(text => {
    const m = /^via (language|unit): (.+)$/.exec(text);
    const name = m?.[2];
    return name && D.scorecards?.[name]
      ? { text, label: title(D, name), via: m![1] === "language" ? "for the language" : "for its units", href: hrefTo("scorecard/" + encodeURIComponent(name)) }
      : { text, label: text, via: "", href: undefined };
  });
  return {
    label: str(fields.name) ?? props.ctx.id, share: typeof fields.share === "number" ? fields.share : 0,
    parts: languageParts(D), all: languagesHref(D), lines, tools, standards,
  };
});
const unitLanguages = computed(() => props.ctx.kind === "Unit"
  ? list(f.value.languages).map(id => languageMark(props.ctx.data, id)).filter((m): m is LanguageMark => Boolean(m))
  : []);
const assessmentMode = computed(() => view.value?.mode === "rubric" || view.value?.mode === "assessment" ? view.value.mode : undefined);
</script>

<template>
  <div class="own-block" :data-own="ctx.kind">
    <div v-if="view?.mode === 'scorecard' || view?.mode === 'compare'" class="own-embed">
      <ScorecardBody :data="ctx.data" :summary="ctx.summary" :route="{ mode: 'scorecard', name: view.name, query: ctx.query }" :active="view.name!" :catalog-id="ctx.id" described />
      <p v-if="view.mode === 'compare'"><a :href="hrefTo('compare/' + encodeURIComponent(view.name!))">Open the comparison →</a></p>
    </div>
    <div v-else-if="view?.mode === 'rule'" class="own-embed"><RuleView :data="ctx.data" :summary="ctx.summary" :route="{...view, catalogId:ctx.id, query:ctx.query}" /></div>
    <div v-else-if="view?.mode === 'tracks'" class="own-embed"><TrackView :data="ctx.data" :summary="ctx.summary" :name="view.name!" /></div>
    <div v-else-if="view?.mode === 'campaign'" class="own-embed"><CampaignView :data="ctx.data" :summary="ctx.summary" :route="view" /></div>
    <div v-else-if="assessmentMode" class="own-embed"><AssessmentView :id="view!.id" :data="ctx.data" :mode="assessmentMode" /></div>

    <template v-else-if="group">
      <OwnRows :rows="group.owned" title="Owns" empty="Nothing in this snapshot names this group as its owner." />
      <p v-if="group.byDefault" class="sub">It also answers for {{ fmt(group.byDefault) }} {{ group.byDefault === 1 ? "thing" : "things" }} in the catalog that {{ group.byDefault === 1 ? "names" : "name" }} no owner of {{ group.byDefault === 1 ? "its" : "their" }} own.</p>
      <OwnRows v-if="group.subgroups.length" :rows="group.subgroups" title="Groups within it" />
      <OwnRows v-if="group.memberGroups.length" :rows="group.memberGroups" title="Member groups" />
      <OwnRows :rows="group.members" title="Members" empty="No members listed." />
    </template>

    <template v-else-if="user">
      <OwnRows :rows="user.groups" title="Groups" empty="No group lists this user." />
      <OwnRows :rows="user.owned" title="Owned through those groups" empty="Their groups own nothing in this snapshot." />
    </template>

    <p v-else-if="['Kind', 'Field', 'Portal'].includes(ctx.kind) && !inThisReport(ctx)">Described from another portal: its entities are in that portal's own report.</p>

    <template v-else-if="kind">
      <OwnRows :rows="kind.rows" title="Its entities" :more="kindListPath(kind.name, undefined, ctx.data.kinds)" empty="No entities of this kind in this snapshot." />
    </template>

    <template v-else-if="field">
      <p>{{ fmt(field.total - field.missing) + " of " + fmt(field.total) + " " }}<a :href="hrefTo(kindListPath(field.kind, undefined, ctx.data.kinds))">{{ field.kind }}</a>{{ " entities set " }}<code>{{ field.name }}</code>.</p>
      <p v-if="field.values.length > 1 && field.values.every(v => v.n === 1)" class="sub">Each of them holds a value of its own.</p>
      <table v-else-if="field.values.length" class="own-values">
        <thead><tr><th scope="col">Value</th><th scope="col">Entities</th></tr></thead>
        <tbody><tr v-for="v in field.values.slice(0, 12)" :key="v.value"><td><code>{{ v.value.length > 80 ? v.value.slice(0, 79) + "…" : v.value }}</code></td><td>{{ fmt(v.n) }}</td></tr></tbody>
      </table>
    </template>

    <template v-else-if="portal">
      <p>{{ "Its catalog holds " + fmt(portal.reduce((n, k) => n + k.n, 0)) + " entities of " + portal.length + " kinds. " }}<a :href="hrefTo('overview')">Open the overview →</a></p>
      <ul class="own-kinds"><li v-for="k in portal" :key="k.kind"><a :href="hrefTo(kindListPath(k.kind, undefined, ctx.data.kinds))">{{ k.kind }}</a> <small>{{ fmt(k.n) }}</small></li></ul>
    </template>

    <template v-else-if="ctx.kind === 'Action'">
      <dl class="own-facts">
        <template v-if="str(f.kind)"><dt>Acts on</dt><dd><a :href="hrefTo(kindListPath(String(f.kind), undefined, ctx.data.kinds))">{{ f.kind }}</a>{{ str(f.scope) ? " · " + f.scope : "" }}</dd></template>
        <template v-if="str(f.permission)"><dt>Who may run it</dt><dd><code>{{ f.permission }}</code></dd></template>
        <template v-if="str(f.approval)"><dt>Approval</dt><dd>{{ f.approval }}</dd></template>
        <template v-if="str(f.executor)"><dt>Runs on</dt><dd>{{ f.executor }}</dd></template>
        <template v-if="list(f.inputs).length"><dt>Inputs</dt><dd><code v-for="(i, n) in list(f.inputs)" :key="i">{{ (n ? ", " : "") + i }}</code></dd></template>
        <dt>Verified</dt><dd>{{ f.verified ? "Yes: a postcondition checks the result" + (str(f.postcondition) ? " (" + f.postcondition + ")" : "") + "." : "No postcondition checks the result." }}</dd>
      </dl>
      <p v-if="ctx.data.actions?.some(a => a.catalogId === ctx.id)"><a :href="hrefTo('action/' + encodeURIComponent(ctx.id))">Preview this action →</a></p>
      <p v-else>This definition is unavailable for requests here. <a :href="hrefTo('actions')">Check action availability →</a></p>
    </template>

    <template v-else-if="ctx.kind === 'Language' && language">
      <ShareBar v-if="language.parts.length && language.share" :parts="language.parts" label="Share of the code by language" :max="8"
        :emphasis="language.label" rest-label="Other languages" :rest-href="language.all" />
      <dl class="own-facts">
        <dt>Share of code</dt>
        <dd>{{ language.share ? formatShare(language.share) + " of programming and markup bytes" : (["programming", "markup"].includes(str(f.type) ?? "") ? "Not counted: all its files are generated, vendored or documentation" : "Not counted: Linguist classes it as " + (str(f.type) ?? "neither programming nor markup") + ", and only programming and markup count") }}<template v-if="language.lines !== undefined">{{ " · " + formatShare(language.lines) + " of lines of code, as tokei counts them" }}</template></dd>
        <dt>Files</dt><dd>{{ fmt(Number(f.files ?? 0)) }}{{ list(f.units).length ? " in " + list(f.units).length + (list(f.units).length === 1 ? " unit" : " units") : "" }}</dd>
        <template v-if="leftOutText"><dt>Files left out</dt><dd>{{ leftOutText }}</dd></template>
        <template v-if="classesText"><dt>Linguist marks</dt><dd>{{ classesText }}</dd></template>
        <dt>Profile</dt><dd>{{ profileText }}</dd>
        <template v-if="list(f.tools).length"><dt>Checked by</dt><dd class="own-tags"><span v-for="t in language.tools" :key="t.text" class="own-tag" :title="t.detail">{{ t.name }}<small v-if="t.role">{{ " " + t.role }}</small></span></dd></template>
        <template v-if="language.standards.length"><dt>Standards</dt><dd class="own-tags"><template v-for="sc in language.standards" :key="sc.text"><a v-if="sc.href" :href="sc.href" class="own-tag">{{ sc.label }}<small>{{ " " + sc.via }}</small></a><span v-else class="own-tag">{{ sc.text }}</span></template></dd></template>
        <template v-if="list(f.dialects).length"><dt>Dialects</dt><dd>{{ list(f.dialects).join(", ") }}</dd></template>
        <template v-if="str(f.skill)"><dt>Agent skill</dt><dd><code>{{ f.skill }}</code></dd></template>
      </dl>
    </template>

    <template v-else-if="ctx.kind === 'Unit'">
      <dl class="own-facts">
        <dt>Ecosystem</dt><dd>{{ f.ecosystem }}{{ f.workspaceRoot ? " (workspace root)" : "" }}</dd>
        <dt>Directory</dt><dd><code>{{ f.path }}</code>{{ str(f.manifest) && f.manifest !== f.path ? " · " : "" }}<code v-if="str(f.manifest) && f.manifest !== f.path">{{ f.manifest }}</code></dd>
        <template v-if="str(f.subject)"><dt>Is</dt><dd><a :href="hrefTo(catalogEntityPath(ctx.data, String(f.subject)))">{{ f.subject }}</a></dd></template>
        <dt>Files</dt><dd>{{ fmt(Number(f.files ?? 0)) }}</dd>
        <template v-if="unitLanguages.length"><dt>Languages</dt><dd class="own-tags"><a v-for="l in unitLanguages" :key="l.id" :href="l.href" class="own-language"><Badge :swatch="l.color" :tone="l.id === f.primaryLanguage ? 'accent' : 'neutral'">{{ l.label + (l.id === f.primaryLanguage ? " · primary" : "") }}</Badge></a></dd></template>
      </dl>
    </template>

    <template v-else-if="ctx.kind === 'PortalConnector'">
      <dl class="own-facts">
        <template v-for="key in ['package', 'runtime', 'records', 'freshness']" :key="key">
          <template v-if="f[key] !== undefined"><dt>{{ key }}</dt><dd><code>{{ typeof f[key] === "string" ? f[key] : JSON.stringify(f[key]) }}</code></dd></template>
        </template>
      </dl>
    </template>
  </div>
</template>

<style scoped>
.own-embed :deep(nav.crumb), .own-embed :deep(.assessment-breadcrumb), .own-embed :deep(.ehead h2) { display: none; }
.own-embed :deep(section[data-focus]) { padding-top: 0; }
.own-facts { display: grid; grid-template-columns: max-content 1fr; gap: 4px 16px; margin: 8px 0; }
.own-facts dt { color: var(--muted); }
.own-facts dd { margin: 0; }
.own-tags { display: flex; flex-wrap: wrap; gap: 4px 6px; }
.own-tag { display: inline-flex; align-items: center; gap: 0.3em; min-height: 24px; padding: 0 6px; border-radius: var(--radius-sm); background: var(--color-tint); }
.own-tag small { color: var(--muted); }
.own-language { display: inline-flex; align-items: center; min-height: 24px; min-width: 24px; text-decoration: none; }
.own-language:hover .sk-badge, .own-language:focus-visible .sk-badge { text-decoration: underline; }
.own-values { border-collapse: collapse; margin-top: 8px; }
.own-values th, .own-values td { text-align: left; padding: 3px 12px 3px 0; border-bottom: 1px solid var(--line, #e5e5e5); }
.own-kinds { list-style: none; padding: 0; columns: 3 12rem; }
.own-kinds small { color: var(--muted); }
</style>
