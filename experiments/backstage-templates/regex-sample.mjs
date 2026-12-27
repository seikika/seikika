// Strings that match a regular expression, for the `pattern` of a form field. It covers the syntax
// that form authors use; the caller checks each sample against the real pattern, so an unsupported
// construct (a lookahead, a backreference) costs a sample, never a wrong value.

const DIGITS = "0123456789";
const LOWER = "abcdefghijklmnopqrstuvwxyz";
const WORD = `${LOWER}${LOWER.toUpperCase()}${DIGITS}_`;
const PRINTABLE = `${LOWER}${LOWER.toUpperCase()}${DIGITS} -_.,:;/@#%&*+=!?()[]{}<>|'"\`~^$\\`;
const PREFERRED = `s${LOWER}1${DIGITS}`;

const CLASSES = { d: DIGITS, w: WORD, s: " \t\n" };

const without = (chars) => [...PRINTABLE].filter((c) => !chars.includes(c)).join("");

function parse(source) {
  let at = 0;
  const peek = () => source[at];
  const take = () => source[at++];

  function escape(inClass) {
    const c = take();
    if (c in CLASSES) return { chars: CLASSES[c] };
    if (c === "D" || c === "W" || c === "S") return { chars: without(CLASSES[c.toLowerCase()]) };
    if (!inClass && (c === "b" || c === "B")) return { empty: true };
    if (c === "n") return { chars: "\n" };
    if (c === "t") return { chars: "\t" };
    if (c === "r") return { chars: "\r" };
    if (c === "p" || c === "P") {
      while (take() !== "}" && at < source.length);
      return { chars: c === "p" ? LOWER : DIGITS };
    }
    if (c === "x" || c === "u") {
      const width = c === "x" ? 2 : 4;
      const code = source.slice(at, at + width);
      at += width;
      return { chars: String.fromCharCode(parseInt(code, 16)) };
    }
    return { chars: c };
  }

  function charClass() {
    const negated = peek() === "^" && !!take();
    let chars = "";
    let first = true;
    while (at < source.length && (first || peek() !== "]")) {
      first = false;
      const c = take();
      const item = c === "\\" ? escape(true).chars : c;
      if (peek() === "-" && source[at + 1] !== "]" && at + 1 < source.length && item.length === 1) {
        take();
        const next = take();
        const end = next === "\\" ? escape(true).chars : next;
        for (let code = item.charCodeAt(0); code <= end.charCodeAt(0); code++) chars += String.fromCharCode(code);
      } else chars += item;
    }
    take();
    return { chars: negated ? without(chars) : chars };
  }

  function atom() {
    const c = take();
    if (c === "(") {
      let ignored = false;
      if (peek() === "?") {
        take();
        const kind = take();
        if (kind === "=" || kind === "!") ignored = true;
        else if (kind === "<") {
          if (peek() === "=" || peek() === "!") ignored = !!take();
          else while (take() !== ">" && at < source.length);
        }
      }
      const body = alternation();
      take();
      return ignored ? { empty: true } : body;
    }
    if (c === "[") return charClass();
    if (c === "\\") return escape(false);
    if (c === ".") return { chars: PRINTABLE };
    if (c === "^" || c === "$") return { empty: true };
    return { chars: c };
  }

  function quantified() {
    const node = atom();
    let min = 1;
    let max = 1;
    const c = peek();
    const counted = c === "{" && /^\{(\d+)(,(\d*))?\}/.exec(source.slice(at));
    if (c === "*") [min, max] = [0, Infinity];
    else if (c === "+") [min, max] = [1, Infinity];
    else if (c === "?") [min, max] = [0, 1];
    else if (counted) {
      min = Number(counted[1]);
      max = counted[2] === undefined ? min : counted[3] ? Number(counted[3]) : Infinity;
      at += counted[0].length - 1;
    } else return node;
    take();
    if (peek() === "?") take();
    return { repeat: node, min, max };
  }

  function alternation() {
    const branches = [[]];
    while (at < source.length && peek() !== ")") {
      if (peek() === "|") {
        take();
        branches.push([]);
      } else branches.at(-1).push(quantified());
    }
    return { branches };
  }
  return alternation();
}

function render(node, options) {
  if (node.empty) return "";
  if (node.branches) return node.branches[options.branch % node.branches.length].map((n) => render(n, options)).join("");
  if (node.repeat) {
    const count = Math.min(node.max, Math.max(node.min, options.repeat));
    let out = "";
    for (let i = 0; i < count; i++) out += render(node.repeat, { ...options, position: options.position + i });
    return out;
  }
  if (node.chars.length <= 1) return node.chars;
  const preferred = [...PREFERRED].filter((c) => node.chars.includes(c));
  const pool = preferred.length ? preferred : [...node.chars];
  return pool[options.position % pool.length];
}

/** Yield samples from short to long. Each is a candidate: test it against the pattern. */
export function* samples(pattern) {
  const tree = parse(pattern);
  for (const repeat of [1, 3, 6, 0, 2, 4, 5, 8, 10, 12, 16, 20, 24, 32, 40, 64])
    for (let branch = 0; branch < 4; branch++)
      for (const position of [0, 1, 27]) yield render(tree, { repeat, branch, position });
}
