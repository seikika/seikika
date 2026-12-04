// Where a story probe failed, in a few lines a reader can act on.

/**
 * Summarise a thrown probe error: its first line, the line of `file` (a script's base name) that
 * threw, and the last steps of Playwright's call log, which say what the locator was waiting for.
 */
export function failureDetail(error, file) {
  // Playwright dims its call log with ANSI escapes; strip them for logs and the JSON output.
  const [message, ...rest] = String(error?.message ?? error).replace(/\u001b\[[0-9;]*m/g, "").split("\n");
  const frame = String(error?.stack ?? "").split("\n")
    .map(line => line.match(/([^/\s(]+\.mjs):(\d+):\d+/))
    .find(match => match?.[1] === file);
  const callLog = rest.findIndex(line => line.trim() === "Call log:");
  const steps = callLog < 0 ? [] : rest.slice(callLog + 1).map(line => line.trim()).filter(line => line.startsWith("- "));
  return { message, detail: [...(frame ? [`at ${frame[1]}:${frame[2]}`] : []), ...steps.slice(-6)] };
}
