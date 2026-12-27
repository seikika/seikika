// Turn a Backstage template into a Seikika action: the form, the connector's settings, and what a person
// has to look at. The template itself is not changed and still runs in Backstage.
//
// The form is written in the JSON Schema that every Seikika form can show (docs/design/minimal-ui.md §4).

import * as yaml from "yaml";

const isObject = (value) => typeof value === "object" && value !== null && !Array.isArray(value);
const list = (value) => (value === undefined || value === null ? [] : [value].flat());
const SCALARS = new Set(["string", "integer", "number", "boolean"]);
const FORMATS = new Set(["email", "uri", "date", "date-time", "time", "hostname", "ipv4", "ipv6", "uuid"]);
const COPIED = ["title", "description", "examples", "minLength", "maxLength", "pattern", "minimum", "maximum", "minItems", "maxItems", "uniqueItems"];
/** Rules that the form does not show. The preview checks them, because it reads the template's own form. */
const CHECKED_LATER = ["exclusiveMinimum", "exclusiveMaximum", "multipleOf", "not", "contains", "minProperties", "maxProperties", "patternProperties", "propertyNames", "additionalItems"];
const SHORT = 70;
const NAME = "^[A-Za-z0-9._-]{1,100}$";
const REPOSITORY = new Set(["RepoUrlPicker", "RepoBranchPicker"]);
const PICKERS = { OwnerPicker: ["Group", "User"], MyGroupsPicker: ["Group"], EntityPicker: [], OwnedEntityPicker: [], MultiEntityPicker: [] };
const PLAIN = new Set([undefined, "EntityNamePicker", "EntityTagsPicker"]);

const typeOf = (value) => (typeof value === "number" ? (Number.isInteger(value) ? "integer" : "number") : typeof value);
const fits = (value, type) => (type === "number" ? typeof value === "number" : typeOf(value) === type);

/** Whether nobody can change the field in Backstage's form. */
export function fixed(field) {
  const options = isObject(field["ui:options"]) ? field["ui:options"] : {};
  return (field["ui:widget"] ?? options.widget) === "hidden" || field["ui:field"] === "hidden"
    || [field["ui:readonly"], field["ui:disabled"], options.readonly, options.disabled, field.readOnly].includes(true);
}

/** The fields of an object, with the parts of the object's own default. */
export function seeded(field) {
  const whole = isObject(field.default) ? field.default : {};
  return Object.fromEntries(Object.entries(field.properties ?? {}).map(([name, inner]) => [name, isObject(inner) && Object.hasOwn(whole, name) ? { ...inner, default: whole[name] } : inner]));
}

/** The kinds that an entity picker offers, from its catalog filters. */
function pickedKinds(options) {
  const filters = list(options.catalogFilter ?? options.allowedKinds?.map((kind) => ({ kind })));
  return [...new Set(filters.flatMap((filter) => list(filter?.kind)).filter((kind) => typeof kind === "string"))];
}

class Form {
  constructor({ org, host, second, kinds, note }) {
    this.org = org;
    this.host = host;
    this.second = second;
    this.owners = new Set();
    this.passwords = new Set();
    this.kinds = new Map(kinds.map((kind) => [kind.toLowerCase(), kind]));
    this.note = note;
    this.properties = Object.create(null);
    this.required = new Set();
    this.rules = [];
    this.sections = [];
    this.hidden = new Map();
  }

  /** One field, or undefined when the form leaves it out. */
  field(name, source, depth = 0) {
    const options = isObject(source["ui:options"]) ? source["ui:options"] : {};
    const picker = source["ui:field"];
    const widget = source["ui:widget"] ?? options.widget;
    if (fixed(source)) {
      const value = source.default ?? source.const;
      const why = widget === "hidden" || picker === "hidden" ? "is hidden" : "cannot be changed";
      if (value === undefined) this.note("note", name, `${why} in Backstage and has no default, so the template gets no value for it`);
      else if (why !== "is hidden") this.note("note", name, `${why} in Backstage. The form leaves it out, and the template always gets ${JSON.stringify(value)}`);
      this.hidden.set(name, value);
      return undefined;
    }
    if (widget === "password" && picker !== "Secret") {
      if (depth || name.endsWith("[]")) this.note("unsupported", name, "asks for a password inside another field, which a Seikika form never does");
      else {
        this.passwords.add(name);
        this.note("edit", name, "asks for a password, which a Seikika form never does. Store one for the connector, and set it under the template's `passwords`. Every run then uses it");
      }
      this.hidden.set(name);
      return undefined;
    }
    if (picker === "Secret") {
      this.note("edit", name, "asks for a secret, which a Seikika form never does. Store the secret for the connector, and set it under the template's `secrets`");
      this.hidden.set(name);
      return undefined;
    }
    let type = Array.isArray(source.type) ? source.type.find((t) => t !== "null") : source.type;
    if (type === "null") return undefined;
    const choices = [source.oneOf, source.anyOf].find((c) => Array.isArray(c) && c.length && c.every((o) => isObject(o) && ("const" in o || o.enum?.length === 1)));
    let values = source.enum ?? choices?.map((o) => o.const ?? o.enum[0]);
    let labels = source.enumNames ?? source["ui:enumNames"] ?? options.enumNames ?? (choices?.some((o) => o.title) ? choices.map((o) => String(o.title ?? o.const)) : undefined);
    type ??= isObject(source.properties) ? "object" : source.items ? "array" : values?.length ? typeOf(values[0]) : source.default !== undefined && source.default !== null ? typeOf(source.default) : "string";
    if (type === "object" && Array.isArray(source.default)) type = "array";
    const out = { type };
    if (values === undefined && source.const !== undefined) values = [source.const];
    const later = CHECKED_LATER.filter((key) => source[key] !== undefined);
    if (later.length) this.note("note", name, `has the rule ${later.join(", ")}. The preview checks it, not the form`);
    for (const key of COPIED) if (source[key] !== undefined && source[key] !== null) out[key] = source[key];
    for (const key of ["title", "description"]) if (key in out) out[key] = String(out[key]);
    const help = source["ui:help"] ?? options.help;
    if (typeof help === "string") out.description = out.description ? `${out.description.trimEnd()} ${help}` : help;
    if (FORMATS.has(source.format)) out.format = source.format;
    const placeholder = source["ui:placeholder"] ?? options.placeholder;
    if (typeof placeholder === "string" && placeholder) out["x-seikika-placeholder"] = placeholder;
    if (widget === "textarea" && type === "string") out["x-seikika-widget"] = "textarea";
    if (values) {
      if (labels && labels.length !== values.length) labels = undefined;
      const kept = values.map((value, at) => [value, labels?.[at]]).filter(([value]) => fits(value, type));
      if (kept.length) {
        out.enum = kept.map(([value]) => value);
        if (labels) out.enumNames = kept.map(([, label]) => String(label));
      } else if (values.length) this.note("edit", name, `offers choices that are not of its type, ${type}`);
    }
    if (type === "object") {
      if (!isObject(source.properties) || depth > 0) return this.asYaml(name, out, "an object");
      out.properties = {};
      for (const [inner, field] of Object.entries(seeded(source))) {
        const made = isObject(field) ? this.field(`${name}.${inner}`, field, depth + 1) : undefined;
        if (made) out.properties[inner] = made;
      }
      const required = list(source.required).filter((inner) => inner in out.properties);
      if (required.length) out.required = required;
      if (["dependencies", "allOf", "oneOf", "if"].some((key) => key in source)) this.note("edit", name, "has conditions between its own fields, which are always shown here");
      return out;
    }
    if (type === "array") {
      const items = isObject(source.items) ? source.items : { type: isObject(source.default?.[0]) ? "object" : "string" };
      if (items.properties || ["object", "array"].includes(items.type)) return this.asYaml(name, out, "a list of objects");
      const item = this.field(`${name}[]`, { ...items, ...(picker && { "ui:field": picker, "ui:options": options }) }, depth);
      if (!item) return this.asYaml(name, out, "a list of objects");
      delete item.title;
      delete item.description;
      delete item["x-seikika-widget"];
      out.items = item;
    } else if (!SCALARS.has(type)) {
      this.note("edit", name, `has the type ${type}, which became text`);
      out.type = "string";
    } else this.picker(name, out, picker, options);
    if (source.default !== undefined && source.default !== null && source.default !== "") {
      const good = type === "array" ? Array.isArray(source.default) && source.default.every((v) => fits(v, out.items.type)) : fits(source.default, out.type) && (!out.enum || out.enum.includes(source.default));
      if (good) {
        if (!Array.isArray(source.default) || source.default.length) out.default = source.default;
      } else this.note("edit", name, `has a default that is not one of its values: ${JSON.stringify(source.default)}`);
    }
    return out;
  }

  /** The template gets the list or object that a person writes here as YAML. */
  asYaml(name, field, what) {
    this.note("edit", name, `is ${what}, so people type it as YAML. Consider separate inputs`);
    const { title, description } = field;
    return { type: "string", ...(title && { title }), description: `${description ? `${description.trimEnd()} ` : ""}Write ${what} in YAML.`, "x-seikika-widget": "textarea" };
  }

  picker(name, out, picker, options) {
    if (REPOSITORY.has(picker)) {
      // The template's own pattern is for the address that Backstage's field makes.
      for (const key of ["minLength", "maxLength", "examples", "x-seikika-placeholder"]) delete out[key];
      out.pattern = NAME;
      delete out.format;
      const owners = list(options.allowedOwners).filter((owner) => typeof owner === "string");
      const hosts = list(options.allowedHosts).filter((host) => typeof host === "string");
      // The host that the connector completes a bare name with.
      const { second } = this;
      const elsewhere = second && (hosts.length ? !hosts.includes(this.host) && hosts.includes(second.host) : second.only);
      const org = elsewhere ? second.account : this.org;
      const owner = owners.length === 1 ? owners[0] : org;
      out.description = `${out.description ? `${out.description.trimEnd()} ` : ""}The repository's name in ${owner}.`;
      const names = list(options.allowedRepos).filter((repo) => typeof repo === "string");
      if (names.length) out.enum = names;
      if (owners.length === 1 && !inside(owner, org, second?.nested)) this.owners.add(elsewhere ? `${second.host}/${owner}` : owner);
      if (owners.length > 1) this.note("edit", name, `lets people choose between ${owners.join(", ")}. A name goes to ${org}`);
      if (hosts.length && !elsewhere && !hosts.includes(this.host)) this.note("unsupported", name, `is for ${hosts.join(", ")}`);
      if (options.requestUserCredentials) this.note("note", name, "asks for the person's own access in Backstage. Here the connector's access is used, and the run records who asked");
    } else if (Object.hasOwn(PICKERS, picker ?? "")) {
      const wanted = pickedKinds(options).length ? pickedKinds(options) : PICKERS[picker];
      const kinds = wanted.map((kind) => this.kinds.get(kind.toLowerCase())).filter(Boolean);
      if (kinds.length) out["x-seikika-entities"] = kinds;
      else this.note("note", name, `picks a catalog entity${wanted.length ? ` (${wanted.join(", ")})` : ""}. People type its reference, such as group:platform, until the portal has that kind`);
    } else if (!PLAIN.has(picker)) this.note("edit", name, `uses the custom field ${picker}, which became a plain ${out.enum ? "choice" : out.type} field`);
  }

  /** A condition in the subset that a form can decide, or undefined. With `present`, a comparison also needs the answer to be there. */
  condition(source, present = false) {
    if (!isObject(source)) return undefined;
    const out = {};
    const required = new Set(list(source.required));
    for (const [name, test] of Object.entries(source.properties ?? {})) {
      const negated = isObject(test?.not);
      const inner = negated ? test.not : test;
      let made = "const" in (inner ?? {}) ? { const: inner.const } : Array.isArray(inner?.enum) ? { enum: inner.enum } : undefined;
      if (!made && !negated && inner?.minLength === 1) made = { not: { const: "" } };
      if (!made || this.hidden.has(name)) return undefined;
      (out.properties ??= {})[name] = negated ? { not: made } : made;
      if (present) required.add(name);
    }
    if ([...required].some((name) => this.hidden.has(name))) return undefined;
    if (required.size) out.required = [...required];
    for (const key of ["allOf", "anyOf"]) {
      if (!Array.isArray(source[key])) continue;
      out[key] = source[key].map((part) => this.condition(part, present));
      if (out[key].includes(undefined)) return undefined;
    }
    if (source.not) {
      out.not = this.condition(source.not, present);
      if (!out.not) return undefined;
    }
    return Object.keys(out).length ? out : undefined;
  }

  /** Fields that apply under `when`, or always when it is undefined. */
  part(schema, when, names) {
    const [properties, tests] = [{}, []];
    for (const [name, field] of Object.entries(schema.properties ?? {})) {
      if (!isObject(field)) continue;
      const compared = Object.keys(field).length <= 2 && ("const" in field || "enum" in field) && !field.type && !field.title;
      if (compared && (name in this.properties || when || this.hidden.has(name))) {
        tests.push(name);
        if (name in this.properties) this.note("note", name, "accepts fewer values for some answers. The preview checks that, not the form");
        continue;
      }
      const made = this.field(name, field);
      if (!made && when && this.hidden.get(name) !== undefined) this.note("edit", name, "has a value that people cannot change and that applies only for some answers. The template gets no value for it here");
      if (!made) continue;
      if (when) properties[name] = made;
      else if (name in this.properties) this.note("note", name, "is on two pages of the form. The first is kept");
      else this.properties[name] = made;
      names.add(name);
    }
    const required = list(schema.required).filter((name) => typeof name === "string" && !this.hidden.has(name) && !tests.includes(name));
    if (!when) for (const name of required) this.required.add(name);
    else if (Object.keys(properties).length || required.length)
      this.rules.push({ if: when, then: { ...(Object.keys(properties).length && { properties }), ...(required.length && { required }) } });
    this.conditions(schema, when, names);
  }

  conditions(schema, when, names) {
    const under = (more) => (when ? { allOf: [when, more] } : more);
    const always = (part, why) => {
      this.note("edit", Object.keys(part.properties ?? {}).join(", ") || "the form", `${why}, so these fields are always shown here`);
      this.part({ ...part, required: [] }, when, names);
    };
    const rules = [schema, ...list(schema.allOf)].filter(isObject);
    for (const rule of rules) {
      if (rule !== schema && !rule.if && (rule.properties || rule.required)) this.part(rule, when, names);
      if (!isObject(rule.if)) continue;
      const test = this.condition(rule.if);
      if (!test) {
        for (const part of [rule.then, rule.else]) if (isObject(part)) always(part, "a condition compares more than fixed values");
        continue;
      }
      if (isObject(rule.then)) this.part(rule.then, under(test), names);
      if (isObject(rule.else)) this.part(rule.else, under({ not: test }), names);
    }
    for (const [name, needs] of Object.entries(schema.dependencies ?? {})) {
      if (this.hidden.get(name) !== undefined && isObject(needs)) {
        // The value never changes, so the branch is known.
        const value = this.hidden.get(name);
        const holds = ({ const: one, enum: some }) => (one === undefined && !some) || one === value || some?.includes(value);
        for (const part of [needs, ...list(needs.oneOf ?? needs.anyOf).filter((b) => isObject(b) && holds(b.properties?.[name] ?? {}))]) this.part({ ...part, oneOf: undefined, anyOf: undefined }, when, names);
        continue;
      }
      if (this.hidden.has(name)) {
        for (const part of [needs, ...list(needs?.oneOf)]) if (isObject(part) && part.properties) always(part, `they depend on ${name}, which is hidden`);
        continue;
      }
      if (Array.isArray(needs)) this.part({ required: needs }, under({ required: [name] }), names);
      if (!isObject(needs)) continue;
      const { oneOf, anyOf, ...rest } = needs;
      if (rest.properties || rest.required) this.part(rest, under({ required: [name] }), names);
      for (const branch of list(oneOf ?? anyOf)) {
        if (!isObject(branch)) continue;
        const { [name]: chosen, ...others } = branch.properties ?? {};
        const test = isObject(chosen) ? this.condition({ properties: { [name]: chosen } }, true) : { required: [name] };
        if (test) this.part({ ...branch, properties: others }, under(test), names);
        else always({ ...branch, properties: others }, `they depend on ${name} in a way that a form cannot decide`);
      }
    }
    for (const key of ["oneOf", "anyOf"]) for (const part of list(schema[key])) if (isObject(part) && part.properties) always(part, `the form offers alternatives with \`${key}\``);
  }

  section(schema) {
    const names = new Set();
    this.part(schema, undefined, names);
    const placed = new Set(this.sections.flatMap((s) => s.inputs));
    const inputs = [...names].filter((name) => !placed.has(name));
    if (inputs.length) this.sections.push({ title: String(schema.title ?? "Details"), ...(typeof schema.description === "string" && { description: schema.description }), inputs });
    if (schema.when !== undefined) this.note("edit", String(schema.title ?? "a page"), "is a page that Backstage shows under a condition (`when`). It is always shown here");
  }

  inputs() {
    const known = new Set([...Object.keys(this.properties), ...this.rules.flatMap((r) => Object.keys(r.then.properties ?? {}))]);
    const named = (node) => [...Object.keys(node.properties ?? {}), ...(node.required ?? []), ...[node.allOf, node.anyOf, node.not].flat().filter(Boolean).flatMap(named)];
    const rules = [];
    for (const rule of this.rules) {
      const required = rule.then.required?.filter((name) => known.has(name));
      const then = { ...rule.then, ...(required && { required }) };
      if (required && !required.length) delete then.required;
      if (named(rule.if).every((name) => known.has(name)) && Object.keys(then).length) rules.push({ if: rule.if, then });
      else if (then.properties) {
        this.note("edit", Object.keys(then.properties).join(", "), "depends on a field that the form does not have, so it is always shown here");
        for (const [name, field] of Object.entries(then.properties)) this.properties[name] ??= field;
      }
    }
    const required = [...this.required].filter((name) => name in this.properties);
    return {
      type: "object",
      ...(required.length && { required }),
      properties: this.properties,
      ...(rules.length && { allOf: rules }),
      ...(this.sections.length > 1 && { "x-seikika-sections": this.sections }),
    };
  }
}

/** Whether `owner` is what `org` already allows. A GitLab group allows the groups in it. */
const inside = (owner, org, nested) => {
  const [a, b] = [owner.toLowerCase(), org.toLowerCase()];
  return a === b || (nested && a.startsWith(`${b}/`));
};

/** The host and the parts that a step's `repoUrl` names, as far as it is written out. */
function named(step) {
  const [, written, query] = /^([^?]+)\??(.*)$/.exec(String(step.input?.repoUrl ?? "")) ?? [];
  const open = written?.includes("${{");
  const host = open ? undefined : written;
  let owner = /(?:^|&)owner=([^&$]+)(?:&|$)/.exec(query ?? "")?.[1];
  try {
    owner &&= decodeURIComponent(owner);
  } catch {
    // It stays as it is written.
  }
  // An expression alone is the answer of a repository picker.
  return { host, owner, open: open && !written.startsWith("${{") };
}

/** The repository pickers of a form, wherever they are in it. */
function* pickers(value) {
  if (Array.isArray(value)) for (const item of value) yield* pickers(item);
  else if (isObject(value)) {
    if (REPOSITORY.has(value["ui:field"])) yield isObject(value["ui:options"]) ? value["ui:options"] : {};
    for (const item of Object.values(value)) yield* pickers(item);
  }
}

/** Hosts in a form that are certainly not of a kind, and the host that it has when nothing names one. */
const OTHERS = { gitlab: /github|bitbucket|azure|gitea|gerrit/, gitea: /github|bitbucket|azure|gitlab|gerrit/ };
const USUAL = { gitlab: "gitlab.com", gitea: "gitea.com" };

/** What people call each kind of host. */
export const NAMES = { gitlab: "GitLab", gitea: "Gitea" };

/** What a connector calls the account in each, and what its token needs. */
const ACCOUNTS = { gitlab: "group", gitea: "org" };
const SCOPES = { gitlab: "with the scope `api`", gitea: "that may write to repositories and organizations" };

/** The kind of host that an action changes. */
const kindOf = (action, options) => ["github", "gitlab", "gitea"].find((kind) => options[kind].includes(action));

/** The GitLab or Gitea that a template changes: its host, the account it goes to, and whether it is the only host. */
function secondOf(entity, options) {
  const { host, org, kind: home } = options;
  const kinds = entity.spec.steps.map((step) => kindOf(step.action, options));
  const kind = ["gitea", "gitlab"].find((one) => one !== home && kinds.includes(one));
  if (!kind) return home === "gitlab" ? { kind: home, host, account: org, home: true, nested: true, only: false } : undefined;
  const steps = entity.spec.steps.filter((step, index) => kinds[index] === kind);
  const choices = [...pickers(entity.spec.parameters)];
  const written = steps.map(named).filter((at) => at.host);
  const offered = choices.flatMap((o) => list(o.allowedHosts)).filter((h) => typeof h === "string" && h !== host && !OTHERS[kind].test(h));
  const owners = choices.map((o) => list(o.allowedOwners)).filter((o) => o.length === 1).flat();
  const only = !kinds.includes(home);
  const group = written.map((at) => at.owner).find(Boolean) ?? (only ? owners[0] : undefined);
  const known = kind === "gitlab" ? /^[\w.-]+(\/[\w.-]+)*$/ : /^[\w.-]+$/;
  return { kind, host: written[0]?.host ?? offered[0] ?? USUAL[kind], account: known.test(group ?? "") ? group : org, home: false, nested: kind === "gitlab", only };
}

/** Every step's strings, and the repositories and owners that they name. */
function* strings(value) {
  if (typeof value === "string") yield value;
  else if (Array.isArray(value)) for (const item of value) yield* strings(item);
  else if (isObject(value)) for (const item of Object.values(value)) yield* strings(item);
}

/** What the connector has to know to run the steps, and what it cannot run. */
function settings(entity, options) {
  const { repository, ref, path, org, host: own, kind, local, second, secrets, picked, note } = options;
  const out = { repository, ref, template: path };
  const [sources, owners, actions, endpoints, places] = [new Set(), new Set(picked), {}, {}, {}];
  const fill = "https://FILL-IN.example";
  for (const step of entity.spec.steps) {
    const { action } = step;
    if (action.startsWith("fetch:")) {
      const url = step.input?.url;
      const at = typeof url === "string" ? /^https?:\/\/([^/]+)\/([^?#]+?)\/([^/?#]+?)(?:\.git)?(?=\/-\/|\/(?:tree|blob|raw|edit)\/|\/?(?:[?#]|$))/.exec(url) : undefined;
      const other = at && at[1] !== own && at[1] === second?.host && second.kind !== "gitea";
      if (at && at[0].includes("${{")) note("edit", step.id ?? action, `reads ${url}. List the repositories it may read under the template's \`sources\``);
      else if (at && at[1] !== own && !other) note("unsupported", step.id ?? action, `reads from ${at[1]}`);
      else if (at && `${at[2]}/${at[3]}` !== repository) sources.add(`${other ? `${at[1]}/` : ""}${at[2]}/${at[3]}`);
    }
    const to = kindOf(action, options);
    const published = to === kind || (to && to === second?.kind);
    if (published) {
      const { host, owner, open } = named(step);
      const [home, allowed, prefix] = to === kind ? [own, org, ""] : [second.host, second.account, `${second.host}/`];
      if (open) note("edit", step.id ?? action, `takes the host of the repository from an answer. The connector has access to ${home}`);
      if (host && host !== home) note("unsupported", step.id ?? action, `changes a repository on ${host}`);
      else if (owner && /^[\w./-]+$/.test(owner) && !inside(owner, allowed, to === "gitlab")) owners.add(`${prefix}${owner}`);
    }
    const place = ["argocd", "kubernetes"].find((one) => options[one].includes(action));
    if (place === "argocd" && !step.input?.argoInstance) {
      note("unsupported", step.id ?? action, "does not say which Argo CD it means (`argoInstance`)");
      continue;
    }
    if (place) {
      const key = place === "argocd" ? "argoInstance" : "clusterName";
      const written = step.input?.[key];
      const name = written === undefined || written === "" ? "main" : String(written);
      const [what, needs] = place === "argocd" ? ["Argo CD", "a token that may create applications"] : ["the cluster", "the token of a service account with only the access that the template needs"];
      if (name.includes("${{")) note("edit", step.id ?? action, `takes the name of ${what} from an answer. Add each one under \`${place}\`, by that name`);
      else note("edit", step.id ?? action, `changes ${what} ${name}. Under \`${place}\`, say where it is, and store ${needs}`);
      places[place] ??= {};
      if (!name.includes("${{")) places[place][name] = { url: fill, token: `\${secret:${place}-${slug(name)}-token}` };
      const known = ["manifest", "manifestString", "manifestObject", "manifestPath", "namespaced", "clusterName"];
      const strange = place === "kubernetes" && Object.keys(step.input ?? {}).find((one) => !known.includes(one));
      if (strange) note("unsupported", step.id ?? action, `uses the input ${strange}`);
      continue;
    }
    if (step.input?.copyWithoutRender) note("edit", step.id ?? action, "uses `copyWithoutRender`, which Backstage has removed and now ignores. Rename it to `copyWithoutTemplating`");
    if (action === "http:backstage:request") {
      const path = String(step.input?.path ?? "").replace(/^\/*(?:api\/)?/, "");
      const place = /^(proxy\/[\w.-]+|(?!proxy\b)[\w.-]+)/.exec(path)?.[1] ?? "PATH";
      endpoints[`/api/${place}`] = { url: fill };
      note("edit", step.id ?? action, `sends a request to /api/${place} of the Backstage backend. Under \`endpoints\`, say where that is, and the headers it needs`);
      continue;
    }
    if (action === "catalog:fetch") {
      endpoints["/api/catalog"] = { url: `${fill}/api/catalog` };
      note("edit", step.id ?? action, "reads the catalog. Under `endpoints`, name a catalog that answers as Backstage's does, such as Backstage or a portal with the Backstage API");
      continue;
    }
    if (local.includes(action) || published) {
      if (step.input?.signCommit === true && to !== "github") note("unsupported", step.id ?? action, "signs its commit (`signCommit`)");
      if (step.input?.forceFork) note("unsupported", step.id ?? action, "opens its pull request from a fork (`forceFork`)");
      continue;
    }
    if (action === "notification:send") {
      actions[action] = "skip";
      note("note", step.id ?? action, "sends a Backstage notification. Seikika tells people how their run ended, so the step is skipped");
    } else {
      const [what, stand] = kind === "gitlab" ? ["pipeline", `${org}/PROJECT@main`] : ["workflow", `${org}/REPOSITORY/.github/workflows/WORKFLOW.yml@main`];
      if (!(action in actions)) note("unsupported", step.id ?? action, `uses ${action}. Map it to a ${what} that does the same, or to "skip"`);
      actions[action] = { [what]: stand };
    }
  }
  if (sources.size) out.sources = [...sources];
  if (owners.size) {
    out.owners = [...owners];
    note("edit", "owners", `changes repositories of ${[...owners].join(", ")}. The connector's access must reach them`);
  }
  if (Object.keys(endpoints).length) out.endpoints = endpoints;
  if (Object.keys(actions).length) out.actions = actions;
  if (secrets.length) {
    out.secrets = Object.fromEntries(secrets.map((name) => [name, ""]));
    note("edit", "secrets", `reads ${secrets.join(", ")}. Store each one for the connector`);
  }
  for (const text of strings(entity.spec))
    if (/\buser\.entity\.(?!metadata\.name\b)/.test(text)) {
      note("edit", "user.entity", "reads the person's entity from Backstage's catalog. Here only their name is known");
      break;
    }
  return { template: out, places };
}

const slug = (text) => text.toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^[^a-z]+|-+$/g, "") || "template";

/** One template: its action, its entry under the connector's `templates`, and the notes. */
export function importOne(entity, options) {
  const notes = [];
  const note = (level, at, message) => {
    if (!notes.some((n) => n.at === at && n.message === message)) notes.push({ level, at, message });
  };
  const second = secondOf(entity, options);
  const form = new Form({ org: options.org, host: options.host, second, kinds: options.kinds, note });
  for (const section of list(entity.spec.parameters)) if (isObject(section)) form.section(section);
  const { template, places } = settings(entity, { ...options, second, picked: form.owners, note });
  if (form.passwords.size) template.passwords = Object.fromEntries([...form.passwords].map((name) => [name, ""]));
  if (second && !second.home) note("edit", second.kind, `publishes to ${second.host}. Store a ${NAMES[second.kind]} token ${SCOPES[second.kind]} for the connector, and check the address and the ${ACCOUNTS[second.kind] === "org" ? "organization" : "group"} under \`${second.kind}\``);
  const name = slug(entity.metadata.name);
  // A project without a first commit does not say which template made it.
  const creates = entity.spec.steps.some(({ action, input }) => ["publish:github", "github:repo:push", "publish:gitea"].includes(action) || (action === "publish:gitlab" && input?.sourcePath !== false && !input?.skipExisting));
  const written = [entity.metadata.title, entity.metadata.description].filter((s) => typeof s === "string" && s.trim()).map((s) => s.trim().replace(/\s+/g, " ").replace(/\.$/, "")).join(". ");
  const action = {
    name,
    kind: options.templateKind,
    scope: "create",
    description: written.length < 20 ? `Run the Backstage template ${written || entity.metadata.name}.` : `${written}.`,
    inputs: form.inputs(),
    executor: { type: "connector", connector: options.connector, identity: "service" },
    ...(creates
      ? { expect: { postcondition: options.portal?.templateKind ? "has(outputs.repository)" : "has(outputs.repository) && outputs.repository in entity.repositories", refresh: [{ connector: options.connector, kind: "generated-repository", ids: "[outputs.generatedId]" }], within: "5m" } }
      : { unverified: true }),
    annotations: { destructive: false, idempotent: false, openWorld: true },
  };
  const worst = ["unsupported", "edit"].find((level) => notes.some((n) => n.level === level));
  return { name, template, action, notes, status: worst ?? "unchanged", places, ...(second && !second.home && { second }) };
}

/** Where each secret of a template is stored. Its author chose the names, so each says which template it is for: none may lead to the connector's own access. */
export function stored({ name, template }) {
  for (const given of [template.secrets, template.passwords]) for (const key of Object.keys(given ?? {})) given[key] = `\${secret:template-${name}-${slug(key)}}`;
}

const KINDS = [
  {
    name: "SoftwareTemplate",
    fields: { title: { type: "string" }, repository: { type: "string" }, version: { type: "string" }, commit: { type: "string" },
      repositories: { type: "list", items: "string", description: "Each repository created from this template.", computed: "inbound.template.map(r, r.repository)" },
    },
    map: [{ from: "github/repository-template", id: "'template:' + record.name", set: "{'title': record.name, 'repository': record.repository, 'version': record.ref, 'commit': record.commit}" }],
  },
  {
    name: "GeneratedRepository",
    fields: { title: { type: "string" }, repository: { type: "string" }, url: { type: "string" }, templateVersion: { type: "string" }, templateCommit: { type: "string" } },
    relations: { template: { to: "SoftwareTemplate" } },
    map: [{
      from: "github/generated-repository", id: "'repository:' + record.name",
      set: "{'title': record.name, 'repository': record.path, 'url': record.web_url, 'templateVersion': record.template.ref, 'templateCommit': record.template.commit}",
      relations: { template: "['template:' + record.template.name]" },
    }],
  },
];

/** The manifest for the imported templates: a whole portal, or what an existing one needs besides. */
export function manifest(imported, { org, host, kind: source, connector, portal }) {
  const templates = Object.fromEntries(imported.map(({ name, template }) => [name, template]));
  const records = ["repository-template", "generated-repository"];
  const kinds = KINDS.map((kind) => ({
    name: kind.name, identityFrom: [`connector:${connector}`], fields: kind.fields, ...(kind.relations && { relations: kind.relations }),
    sources: { default: [`connector:${connector}`] }, map: kind.map.map((m) => ({ ...m, from: m.from.replace(/^github\//, `${connector}/`) })),
  }));
  const actions = imported.map(({ action }) => action);
  const read = { records, refresh: Object.fromEntries(records.map((r) => [r, ["external_ids"]])), freshness: Object.fromEntries(records.map((r) => [r, "15m"])) };
  const address = (at) => at !== "gitlab.com" && { url: `https://${at}` };
  const more = {};
  for (const { second } of imported) if (second) more[second.kind] ??= { ...address(second.host), [ACCOUNTS[second.kind]]: second.account, token: `\${secret:${second.kind}-token}` };
  for (const { places } of imported) for (const [place, entries] of Object.entries(places)) more[place] = { ...entries, ...more[place] };
  const access = source === "gitlab"
    ? { group: org, ...address(host), token: "${secret:gitlab-token}", kinds: [], ...more }
    : { org, ...(host !== "github.com" && { apiUrl: `https://${host}/api/v3` }), token: "${secret:github-token}", inventory: false, ...more };
  const out = portal
    ? { connectors: [{ name: connector, config: { ...more, templates }, ...read }], ...(portal.templateKind ? {} : { kinds }), actions }
    : {
      apiVersion: "seikika.com/v1alpha1",
      portal: { name: "software-templates", title: "Software templates", owner: "group:platform", seikika: "0.1" },
      connectors: [{
        name: connector, package: `builtin:${source}`, runtime: "in-image",
        config: { ...access, templates },
        ...read,
      }],
      kinds, actions,
    };
  const document = new yaml.Document(out, { aliasDuplicateObjects: false });
  // Short lists and objects on one line, as people write them.
  yaml.visit(document, {
    Collection(key, node, path) {
      const holdsOne = path.length < 3;
      if (!holdsOne && node.items.length && JSON.stringify(node.toJSON()).length <= SHORT) {
        node.flow = true;
        return yaml.visit.SKIP;
      }
    },
  });
  return document.toString({ lineWidth: 100, flowCollectionPadding: false });
}
