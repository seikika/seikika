/**
 * Strip slashes from the end of a path, or from both ends, in linear time. A `/+$` pattern backtracks
 * on a long run of slashes that is not at the end, and these paths can come from a URL or a config.
 * @param {string} path
 * @param {boolean} [leading] also strip slashes from the start
 * @returns {string}
 */
export function trimSlashes(path, leading = false) {
  let start = 0;
  let end = path.length;
  if (leading) while (start < end && path[start] === "/") start++;
  while (end > start && path[end - 1] === "/") end--;
  return path.slice(start, end);
}
