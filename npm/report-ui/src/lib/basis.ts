
export var BASIS = {
  measured: {
    label: "Tool-checked",
    desc: "A tool, connector or script decides it from the facts it reads. The same input gives the same result.",
  },
  judged: {
    label: "Agent-judged",
    desc: "Passes on an agent's written assessment against a rubric, reviewed by a second agent; whether that assessment exists and holds counts too. It changes when a verdict does.",
  },
};

export function basisOf(rule) {
  return (rule || {}).basis === "judged" ? "judged" : "measured";
}

export function basisCounts(rules) {
  var n = { measured: 0, judged: 0 };
  Object.keys(rules || {}).forEach(function (r) {
    n[basisOf(rules[r])]++;
  });
  return n;
}
