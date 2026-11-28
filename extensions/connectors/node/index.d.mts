/** JSON object supplied to the portal's record mapping. */
export type Data = { [key: string]: Json };
/** A value representable on the v1 JSON wire. Numbers must be finite. */
export type Json = null | boolean | number | string | Data | Json[];

/** A command failure whose diagnostic is safe to expose to portal users. */
export class ConnectorError extends Error {
  /** Machine-readable error code. */
  readonly code: string;
  constructor(code: string, message: string);
}

/** Registers the pull records available from a connector. */
export interface Source {
  /** Connector identity used for registration. */
  name: string;
  /** Connector implementation version. */
  version: string;
  /** Map each lowercase alphanumeric or hyphenated record kind to its reader. */
  kinds: Record<string, RecordKind>;
}

/** Reads one complete kind and optionally implements targeted refresh. */
export interface RecordKind {
  /** Yield stable external IDs and their JSON objects. Throw on an incomplete scan. */
  scan(): Iterable<readonly [string, Data]> | AsyncIterable<readonly [string, Data]>;
  /** Return null for a confirmed absence. Reject on upstream failures. */
  lookup?(id: string): Data | null | Promise<Data | null>;
}

/** Register on stdout and serve serially until stdin closes. Bound upstream I/O in your callbacks. */
export function serve(source: Source): Promise<void>;
