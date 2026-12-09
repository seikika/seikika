import type { ProvenanceNode, ProvenanceTrace } from "@seikika/ui/components/ValueProvenance.vue";
import type { CatalogReport, KindField, ReportEntity, ViewNamespace } from "../types";
import { factText, fieldLabel, fieldValue, type ShownField } from "./kind-display";

export function isRedacted(value: unknown): boolean {
  return Boolean(value && typeof value === "object" && "redacted" in value && value.redacted);
}

type Field = Pick<ShownField, "field" | "label" | "type" | "description" | "unit">;

function text(field: Field, value: unknown): string {
  if (typeof value === "number") {
    const number = value.toLocaleString("en", { maximumSignificantDigits: 21 });
    return field.unit ? number + (field.unit === "%" ? "%" : " " + field.unit) : number;
  }
  if (Array.isArray(value)) return `${value.length.toLocaleString("en")} items`;
  if (value && typeof value === "object") return "Record";
  return factText({ ...field, featured: false }, value);
}

function connector(source: string): string {
  return source.startsWith("connector:") ? `${fieldLabel(source.slice("connector:".length))} connector` : source;
}

function definition(field: Field, meta?: KindField): ProvenanceNode | undefined {
  if (!meta) return undefined;
  const origin = meta.definitionSource;
  return {
    label: field.label,
    value: [origin?.package, origin?.version].filter(Boolean).join(" ") || origin?.file || meta.owner || meta.type,
    detail: [field.description, meta.owner && `Definition owner · ${meta.owner}`, origin?.package && origin.file].filter(Boolean).join(" · "),
  };
}

/** Trace the value in this publication using only its own definition and visible field values. */
export function fieldTrace(
  data: CatalogReport, detail: ReportEntity, field: Field, raw: unknown,
  metadata?: Record<string, KindField>, sourceKey?: string,
): ProvenanceTrace | undefined {
  if (raw == null || raw === "" || isRedacted(raw)) return undefined;
  const name = field.field;
  const source = detail.provenance?.[name];
  const meta = metadata?.[name];
  const declared = definition(field, meta);
  if (!source && !declared) return undefined;
  const publication = sourceKey ? data.sources?.[sourceKey] : undefined;
  const report = publication?.title ?? data.portalName ?? data.portal;
  const snapshot = publication?.snapshot ?? (publication && !publication.local && !publication.repository ? undefined : data.snapshot);
  const sourceContext = [report, snapshot == null ? publication?.commit : `Snapshot ${snapshot}`].filter(Boolean).join(" · ");
  const result = { label: field.label, value: text(field, raw), detail: sourceContext };
  if (source === "computed") {
    const inputs = (Array.isArray(meta?.computedInputs) ? meta.computedInputs : []).flatMap(input => {
      if (typeof input !== "string" || input === name) return [];
      const value = fieldValue(detail.fields, input);
      if (value === undefined || isRedacted(value)) return [];
      const label = fieldLabel(input);
      const source = detail.provenance?.[input];
      return [{
        label, value: text({ field: input, label, type: metadata?.[input]?.type ?? typeof value }, value),
        detail: source ? connector(source) : undefined,
      }];
    });
    return {
      sources: inputs,
      operation: { label: "Catalog calculation", detail: inputs.length ? "The calculation references these recorded fields." : "Calculation inputs are unavailable in this snapshot." },
      definition: declared, result,
    };
  }
  return {
    sources: source ? [{
      label: connector(source),
      detail: [source, sourceContext].join(" · "),
    }] : [],
    operation: publication && !publication.local && source ? { label: report, detail: "Reporting publication" } : undefined,
    definition: declared, result,
  };
}

/** An extension value in the composed view, whose provenance names the reporting portal and its version. */
export function namespaceTrace(
  data: CatalogReport, id: string, namespace: ViewNamespace, fact: ViewNamespace["facts"][number],
): ProvenanceTrace | undefined {
  if (fact.value == null || isRedacted(fact.value)) return undefined;
  const name = `${namespace.namespace}.${fact.field}`;
  const field = { field: name, label: fact.label, unit: fact.unit ?? undefined, type: typeof fact.value };
  const view = data.views?.[id];
  const reports = view?.reported?.[name];
  const title = (portal: string) => view?.sources?.find(source => source.portal === portal)?.title || portal;
  const comparisons = Object.entries(reports?.values ?? {}).flatMap(([portal, value]) => portal === fact.from || isRedacted(value) ? [] : [{
    label: title(portal), value: text(field, value),
    detail: reports?.conflict ? "Another visible report." : "This report agrees with the displayed value.",
  }]);
  const version = namespace.definedBy && namespace.versions?.[namespace.definedBy];
  return {
    sources: [{ label: title(fact.from), value: text(field, fact.value), detail: "Report used for the displayed value." }],
    comparisons,
    operation: {
      label: data.portalName ?? data.portal,
      detail: reports?.conflict ? `Reports differ. The view uses ${title(fact.from)}.` : `The view uses ${title(fact.from)}.`,
    },
    definition: {
      label: name,
      value: [namespace.package, version].filter(Boolean).join(" ") || undefined,
      detail: [namespace.definedBy && `Defined by ${title(namespace.definedBy)}`,
        namespace.owner && `Definition owner · ${namespace.owner}`].filter(Boolean).join(" · "),
    },
    result: { label: fact.label, value: text(field, fact.value) },
  };
}
