/** A plain JSON object supplied to the portal's record mapping. */
export type Data = { [key: string]: Json };
/** A v1 wire value. Use finite numbers and strings for IDs that need full integer precision. */
export type Json = null | boolean | number | string | Data | Json[];

/** A command failure whose code and diagnostic are safe to expose to portal users. */
export class ConnectorError extends Error {
  /** Machine-readable error code reported to the portal. */
  readonly code: string;
  /** Requested redelivery delay in whole seconds when the portal supports retry. */
  readonly retryAfter?: number;
  /**
   * Build a public diagnostic. Keep upstream response bodies and credentials out of the message.
   * @param options - Set retryAfter to 0–86400 seconds for a transient failure. The host schedules the retry.
   */
  constructor(code: string, message: string, options?: { retryAfter?: number });
}

/**
 * Read the host's resolved configuration from SEIKIKA_CONNECTOR_CONFIG.
 * @returns A fresh JSON object, or an empty object when the variable is absent.
 * @throws A {@link ConnectorError} with code configuration for invalid input.
 */
export function readConfig(): Data;

/** Registers the pull records available from a connector. */
export interface Source {
  /** Nonempty connector implementation name reported at registration. */
  name: string;
  /** Version of the connector implementation reported at registration. */
  version: string;
  /** Map each lowercase alphanumeric or hyphenated record kind to its reader. */
  kinds: Record<string, RecordKind>;
}

/** Reads one complete kind and optionally implements targeted refresh. */
export interface RecordKind {
  /** Yield stable, namespaced external IDs and their JSON objects. Throw on an incomplete scan. */
  scan(): Iterable<readonly [string, Data]> | AsyncIterable<readonly [string, Data]>;
  /** Return null for a confirmed absence. Throw or reject on upstream failures. */
  lookup?(id: string): Data | null | Promise<Data | null>;
}

/**
 * Register a pull connector on stdout and serve one command at a time until stdin closes.
 * Bound upstream I/O in callbacks. Only a fully consumed scan emits a snapshot marker.
 * @throws Rejects on invalid startup configuration, a fatal input frame or a transport failure.
 */
export function serve(source: Source): Promise<void>;
