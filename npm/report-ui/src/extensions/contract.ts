/**
 * The catalog extension contract (entity-pages.md §5). Version 1 replaces a scalar field's display
 * or arranges four host regions; version 2 adds blocks a page spec places, whole entity pages, and
 * pages of the portal's own menu. All but the last mount into a shadow root. Any framework will do.
 */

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

/** What a version 2 block or page reads about its entity: the core's view facts and its fields. */
export interface EntityViewProps extends EntityProps {
  /** The entity's fields as the report carries them (all observations merged, the first wins). */
  readonly fields: Readonly<Record<string, unknown>>;
  /** Who owns it and where its source lives, as the core computed them (`view/v1`). */
  readonly view: Readonly<{ owner?: unknown; location?: { url: string; path?: string | null } }>;
  /** A number as the page writes it: grouped digits, one decimal place. */
  num(value: unknown): string;
  /** Ask this portal, a surface's `/x/<name>/…` included, as the signed-in reader. It takes what the
   * browser's `fetch` takes, and refuses an address outside the portal. A report file has no portal
   * behind it, so it is absent there. */
  readonly fetch?: typeof globalThis.fetch;
}

/** Input for one block placed in a kind's page spec: its YAML parameters, `${…}` already filled in. */
export interface BlockProps extends EntityViewProps {
  /** The block's parameters from the page spec, each `${…}` evaluated for this entity; `when` removed. */
  readonly params: Readonly<Record<string, unknown>>;
  /** Leave the block out after `mount`, when an answer says that this reader has nothing to see. A
   * section with no other block goes with it. The block's signal aborts. */
  hide(): void;
}

/** Input for a page: the ids of the sections it must place, one native `<slot name="id">` each. */
export interface PageProps extends EntityViewProps {
  /** The resolved page's section ids in order; render exactly one native slot named after each. */
  readonly sections: readonly string[];
}

/** A version 2 declaration: a block a page spec places by its `id`, or a whole entity page. */
interface RegistrationV2<Props> {
  /** Contract major. */
  readonly apiVersion: 2;
  /** Unique, namespaced identity, for example acme/function-treemap. A block is placed by it. */
  readonly id: string;
  /** Mount into this element before returning. What a framework draws a moment later, as React does, is
   * accepted in a block and in a page of the portal's own. Return false to leave the block out, with its section if
   * that holds no other, to use the standard entity page, or to say that a page of the portal's own
   * cannot be shown. Release framework roots and listeners on abort. */
  mount(element: HTMLElement, props: Readonly<Props>, signal: AbortSignal): void | false;
}

/** A block a kind's `display.page` places as `{acme/name: params}`. Its text form for agents is its
 * `text` parameter, which the core evaluates like any `${…}`. */
export interface BlockExtension extends RegistrationV2<BlockProps> {
  /** Extension point: a block inside a section of the entity page. */
  readonly target: "block";
  /** Restrict the block to one exact kind; any kind when left out. */
  readonly kind?: string;
  /** Field paths the block needs, as `fields.name`: the host leaves it out of an entity without them. */
  readonly requires?: readonly string[];
}

/** A kind's whole entity body. Render one native slot for each of `sections`; the host draws each
 * section into its slot, so the page arranges the YAML page without redrawing it. */
export interface PageExtension extends RegistrationV2<PageProps> {
  /** Extension point: the whole entity body, arranged around the host's sections. */
  readonly target: "page";
  /** Exact, case-sensitive entity kind. A kind takes a page or a v1 layout, not both. */
  readonly kind: string;
}

/** Input for a page of the portal's own, at `#page/<name>`. */
export interface PortalPageProps {
  /** The page's name in its address. */
  readonly name: string;
  /** The page's title in the menu. The portal writes it above the page as its heading. */
  readonly title: string;
  /** The settings that the manifest's mount gives under `with`. */
  readonly with: Readonly<Record<string, unknown>>;
  /** What the page's address carries after `?`: `#page/costs?team=web` gives `{team: "web"}`. Anyone can send a reader a link: show these texts as text, never as HTML. */
  readonly query: Readonly<Record<string, string>>;
  /** Browser's resolved date-formatting locale. */
  readonly locale: string;
  /** Browser's resolved IANA time zone. */
  readonly timeZone: string;
  /** A number as the portal writes it, for people to read. How it looks can change, so read no number
   * back from it. */
  num(value: unknown): string;
  /** Ask this portal, a surface's `/x/<name>/…` included, as the signed-in reader. */
  readonly fetch: typeof globalThis.fetch;
  /** Keep a choice, such as a filter, in the page's address, so that a link and a reload bring it back.
   * An empty value is left out. The page is not mounted again. */
  setQuery(query: Readonly<Record<string, string | undefined>>): void;
}

/** A page of the portal's own, opened from its menu. The manifest places it with a `page:<name>` mount
 * that names this `id`. It mounts in the document itself, without a shadow root, so headings, tables
 * and fields look as they do on the portal's other pages, and change with them. Of the portal's styles
 * only the classes `sk-button` and `sk-badge` and the variables `--fg`, `--muted`, `--card`, `--line`
 * and `--accent` are for components to name. Nothing outside the mounted element is.
 *
 * A preview: it can change in a minor release, and the changelog says so. */
export interface PortalPageExtension extends RegistrationV2<PortalPageProps> {
  /** Extension point: a page with its own address and menu entry. */
  readonly target: "portal-page";
}

/** A reviewed module's default export is an array of these declarations, of either version. */
export type CatalogExtension = FieldExtension | LayoutExtension | BlockExtension | PageExtension | PortalPageExtension;

/** An app can supply reviewed declarations directly or load them on first catalog use. */
export type CatalogExtensionSource = readonly CatalogExtension[] | (() => Promise<readonly CatalogExtension[]>);
