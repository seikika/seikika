/** Whether every word of a search appears in one of the texts, ignoring case. */
export function matches(query: string, ...texts: (string | null | undefined)[]): boolean {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return true;
  const hay = texts.filter(Boolean).join(" ").toLowerCase();
  return words.every(word => hay.includes(word));
}
