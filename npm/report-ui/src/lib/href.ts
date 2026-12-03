/** Encodes one segment of a report hash path, such as an entity id in `#entity/<id>`. */
export function enc(s: string | number): string {
  return encodeURIComponent(s);
}

/** The `href` for a report path: `"#" + path`. */
export function hashHref(path: string): string {
  return "#" + path;
}
