/** V1 host-owned entity regions, in the order used by the standard layout. */
export const catalogRegions = Object.freeze(["context", "scores", "facts", "actions"] as const);

/** Values supplied to every layout and field mount. All refer to the displayed snapshot. */
export interface EntityProps {
  /** Catalog identity, including the source-qualified ID when applicable. */
  readonly entityId: string;
  /** Exact catalog kind as displayed by the host. */
  readonly kind: string;
  /** Browser's resolved date-formatting locale. */
  readonly locale: string;
  /** Browser's resolved IANA time zone. */
  readonly timeZone: string;
}

/** Input for one scalar catalog field. Host-owned null and redaction markers bypass this API. */
export interface FieldProps extends EntityProps {
  /** Exact name used in the field definition list. */
  readonly field: string;
  /** Displayed primitive from this particular observation of the entity. */
  readonly value: string | number | boolean;
}

/** Identifies one trusted component and defines its synchronous browser mount lifecycle. */
interface Registration<Props> {
  /** Contract major. An unknown major disables this registration. */
  readonly apiVersion: 1;
  /** Unique, namespaced identity, for example acme/release-time. */
  readonly id: string;
  /** Exact, case-sensitive entity kind. */
  readonly kind: string;
  /** Mount synchronously into this shadow-root container. Return false to use the standard view.
   * Release framework roots and listeners on abort, including after a partial mount. */
  mount(element: HTMLElement, props: Readonly<Props>, signal: AbortSignal): void | false;
}

/** A display replacement for one (kind, field) pair. */
export interface FieldExtension extends Registration<FieldProps> {
  /** Selects the scalar field extension point. */
  readonly target: "field";
  /** Exact field name. */
  readonly field: string;
}

/** A layout for the catalog detail body of a single kind. Render each native slot in catalogRegions once. */
export interface LayoutExtension extends Registration<EntityProps> {
  /** Selects the entity detail layout extension point. */
  readonly target: "layout";
}

/** A reviewed module's default export is an array of these declarations. */
export type CatalogExtension = FieldExtension | LayoutExtension;

/** An app can supply reviewed declarations directly or load them on first catalog use. */
export type CatalogExtensionSource = readonly CatalogExtension[] | (() => Promise<readonly CatalogExtension[]>);
