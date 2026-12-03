import type { ReportViews } from "../report-view";
import type { Summary } from "../lib/summary";
import type { ReportData } from "../types";
import { badge, barEl, levelLegend, medal, splitUnassessed, unrunIn } from "../lib/bars";
import { lockIcon } from "../lib/basis";
import { campaignStanding, campaignState, checkBar, goalBar, includeProgress, kpiPips, nextMedalEl, scCaption, stuckNote, verifiedMover } from "../lib/campaigns";
import { cardName, num } from "../lib/compare";
import { el, enc, link } from "../lib/dom";
import { kindCount, kindDescription, kindGroupsOf, kindTitle } from "../lib/kinds";
import { fill, ink, known } from "../lib/levels";
import { isTop, ring, shortId, title, topNote } from "../lib/rings";
import { LADDER, floorOf, floorPill, isComparative, ruleTitle } from "../lib/rules";
import { blockers, daysLeft } from "../lib/status";
import { campaignNamesSorted, healthVerdict, noFacts, share as shareOf } from "../lib/summary";
import { furthestTrack, trackStats, trackTitle, tracksSorted } from "../lib/tracks";
import { andList, fmt, plural, scPurpose } from "../lib/words";
import { roleMark, roleNote } from "../lib/role-mark";
import { scorecardRole } from "@seikika/ui/standard-role";

// The entity furthest from its own top level, outside the standards that set the repository medal.
// The overview names it, with the rule that holds it, so a reader does not have to search the catalog.
function furthestOff(D: ReportData, S: Summary): { rank: number; id: string; name: string; rule: string | null; fails: boolean } | null {
  var standards: Record<string, boolean> = {};
  ((S.repo && S.repo.constituents) || []).forEach(function (c) {
    standards[c.name] = true;
  });
  var best: { rank: number; id: string; name: string; rule: string | null; fails: boolean } | null = null;
  Object.keys(D.scorecards || {}).forEach(function (name) {
    if (standards[name] || isComparative(D, name)) return;
    var sc = D.scorecards[name];
    var levels = sc.levels || [];
    var top = levels[levels.length - 1];
    Object.keys((D.scores || {})[name] || {}).forEach(function (id) {
      var score = D.scores[name][id];
      if (!score || score.level === "skipped" || score.level === top) return;
      var unrun = unrunIn(sc, score);
      var idx = levels.indexOf(score.level);
      var gap = idx < 0 ? levels.length : levels.length - 1 - idx;
      if (unrun.length) gap += 1;
      var fails = Object.keys(score.rules || {}).filter(function (k) {
        return score.rules[k] === "fail";
      });
      var next = idx >= 0 ? levels[idx + 1] : top;
      var held = next ? blockers(sc, score, next) : [];
      var rule = (fails.length ? held[0] || fails[0] : unrun[0]) || null;
      var rank = gap * 1000 + fails.length * 10 + unrun.length;
      if (!best || rank > best.rank || (rank === best.rank && (id < best.id || (id === best.id && name < best.name))))
        best = { rank: rank, id: id, name: name, rule: rule, fails: !!(rule && fails.indexOf(rule) >= 0) };
    });
  });
  return best;
}

// Sections the navigation omits. The status card says so, the way a first run says nothing is scored.
function absentSections(D: ReportData, campaignNames) {
  var missing: string[] = [];
  if (!Object.keys(D.tracks || {}).length) missing.push("tracks");
  if (!campaignNames.length) missing.push("campaigns");
  if (!Object.keys(D.comparisons || {}).length) missing.push("a comparison");
  if (!missing.length) return "";
  var list = missing.length === 1 ? missing[0] : missing.slice(0, -1).join(", ") + " or " + missing[missing.length - 1];
  return "This portal has no " + list + ", so " + (missing.length === 1 ? "that section is" : "those sections are") + " not in the navigation.";
}

// The weakest scorecard on these cards, when lifting it does not move the track.
function idleWhy(D: ReportData, cards) {
  var lead = verifiedMover(D, cards);
  var wk = cards[0] && cards[0].floor && !isTop(D, cards[0].row.name, cards[0].floor) ? cards[0] : null;
  var track = wk && ((D.scorecards || {})[wk.row.name] || {}).track;
  if (!lead || !wk || !track || lead.r.name === wk.row.name) return "";
  return " " + title(D, wk.row.name) + " is the lowest level on this track and does not move it until those entities reach its top level.";
}

function standardDecisions(data: ReportData): HTMLElement | null {
  const summary = data.rebellionSummary;
  if (summary?.format !== "seikika-rebellion-summary/v1" || !Array.isArray(summary.standards)) return null;
  const {activeRejections, observedAssignments, unknownAssignments, missingSources, legacySources, staleSources} = summary;
  if (!observedAssignments && !unknownAssignments && !staleSources) return null;
  const section = el("section", {}, el("h2", {textContent: "Standard decisions"}),
    el("p", {textContent: `${activeRejections} active rejections across ${observedAssignments} observed assignments.`}));
  if (unknownAssignments || missingSources || legacySources || staleSources) {
    section.append(el("p", {className: "sub", textContent: `Coverage gaps include ${unknownAssignments} unresolved assignments, ${missingSources} missing sources, ${legacySources} sources without decision reports and ${staleSources} stale publications.`}));
  }
  if (summary.standards.length) {
    const details = el("details", {}, el("summary", {textContent: "Decisions by standard"}));
    const list = el("ul");
    for (const row of summary.standards) {
      if (!row || typeof row.standard !== "string") continue;
      list.append(el("li", {textContent: `${row.issuer} / ${row.standard} @ ${row.revision} — ${row.activeRejections} rejected among ${row.observedAssignments} observed assignments; ${row.unknownAssignments} unresolved.`}));
    }
    details.append(list);
    section.append(details);
  }
  return section;
}

export const overviewViews = {
  hero(D: ReportData, S: Summary, campaignNames) {
    const R = S.repo;
    var verdict = healthVerdict(D, S, campaignNames);
    if (noFacts(S)) {
      var start = el(
        "section",
        { className: "hero first-run" },
        el(
          "div",
          {},
          el("div", { className: "kicker", textContent: "First run" }),
          el("h2", { className: "levelword", textContent: "Not scored yet" }),
          el("p", { className: "verdict", textContent: "No connector has delivered facts, so no entity has a level." }),
          el(
            "div",
            { className: "next" },
            el("b", { textContent: "Next: " }),
            "run ",
            el("code", { textContent: "seikika doctor" }),
            " in the repository to see which connector or tool is missing, then ",
            el("code", { textContent: "seikika report" }),
            " again. Connectors are listed under ",
            el("code", { textContent: "connectors:" }),
            " in the portal's ",
            el("code", { textContent: "seikika.yaml" }),
            ". The " + plural(S.rows.length, "scorecard") + " below will fill in.",
          ),
          absentSections(D, campaignNames) ? el("p", { className: "sub", style: "margin:8px 0 0", textContent: absentSections(D, campaignNames) }) : null,
        ),
      );
      start.setAttribute("aria-label", "Status");
      return start;
    }
    if (!R) {
      var at = verdict.indexOf(": ");
      var needs = at > 0 && verdict.indexOf("Needs") === 0;
      var almost = at > 0 && verdict.indexOf("Almost") === 0;
      var tone = needs ? "none" : almost ? "bronze" : "gold";
      // The furthest track's lowest scorecard, as its track card names it; with no tracks, every scorecard's.
      var far = furthestTrack(D, S);
      var farCards = trackStats(D, S, far || undefined).cards;
      var next = needs || almost ? nextMedalEl(D, farCards, "Next: ", idleWhy(D, farCards)) : null;
      var plain = el("section", { className: "hero plain", style: "--lvl:" + fill(tone) + ";--lvl-ink:" + ink(tone) }, el("div", {}, el("div", { className: "kicker", textContent: "Status" }), el("h2", { className: "levelword", textContent: at > 0 ? verdict.slice(0, at) : verdict }), at > 0 ? el("p", { className: "verdict", textContent: verdict.slice(at + 2).replace(/^./, function (ch) { return ch.toUpperCase(); }) }) : null, next, S.rows.length ? el("p", { className: "sub", style: "margin:8px 0 0", textContent: "No overall level: this portal does not combine its scorecards into one level for the repository, so each scorecard stands on its own." }) : null, absentSections(D, campaignNames) ? el("p", { className: "sub", style: "margin:8px 0 0", textContent: absentSections(D, campaignNames) }) : null));
      plain.setAttribute("aria-label", "Status");
      return plain;
    }
    var level = R.floor;
    var section = el("section", { className: "hero", style: "--lvl:" + fill(level) + ";--lvl-ink:" + ink(level) });
    section.setAttribute("aria-label", "Status");
    var holdingNames = R.holding.map(function (c) {
      return title(D, c.name);
    });
    var rated = " The repository is rated by the weakest of its " + plural(R.constituents.length, "standard") + ".";
    var sentence = R.next ? "Held at " + level + " by " + plural(R.holding.length, "standard") + ", listed below." + rated : "Every one of its " + plural(R.constituents.length, "standard") + " is at the top level.";
    var wins = R.ladder
      .slice()
      .reverse()
      .filter(function (l) {
        return l !== "none" && l !== level;
      })
      .map(function (l) {
        var n = R.constituents.filter(function (c) {
          return c.level === l;
        }).length;
        return n ? plural(n, "standard") + " at " + l : null;
      })
      .filter(Boolean);
    var capped = R.holding.filter(function (c) {
      return c.level === c.top;
    });
    var liftNames = R.holding
      .filter(function (c) {
        return c.level !== c.top;
      })
      .map(function (c) {
        return title(D, c.name);
      });
    if (R.next && capped.length)
      // Lead with the cause: the capping standard is fully met, it just has no higher level to reach.
      sentence =
        "Capped at " +
        level +
        ": " +
        capped
          .map(function (c) {
            return title(D, c.name);
          })
          .join(", ") +
        (capped.length === 1 ? " is fully met, but its top level is " : " are fully met, but their top level is ") +
        level +
        ", so the repository cannot rise until " +
        (capped.length === 1 ? "its owner adds" : "their owners add") +
        " a " +
        R.next +
        " level." +
        (liftNames.length ? " After that, " + plural(liftNames.length, "more standard needs", "more standards need") + " " + R.next + "." : "") +
        rated;
    var nextBox = !R.next
      ? el("div", { className: "next" }, el("b", { textContent: "Top of the ladder. " }), "Every repository standard is at its highest level.")
      : capped.length
        ? null
        : el("div", { className: "next" }, el("b", { textContent: "Next: " }), "reach ", badge(R.next), " by lifting " + plural(holdingNames.length, "standard") + " to " + R.next + ", listed below.");
    var climb: HTMLElement | null = null;
    if (R.next) {
      var rank = function (l) {
        return R.ladder.indexOf(l);
      };
      var there = R.constituents.filter(function (c) {
        return rank(c.level) >= rank(R.next);
      }).length;
      var share = shareOf(there, R.constituents.length);
      var bar = el("div", { className: "climb-bar" }, el("span", { style: "width:" + share + "%;background:" + ink(R.next) }));
      bar.setAttribute("role", "img");
      var blockedBy = capped.length
        ? capped
            .map(function (c) {
              return title(D, c.name);
            })
            .join(", ")
        : "";
      bar.setAttribute("aria-label", there + " of " + R.constituents.length + " repository standards at " + R.next + " or above" + (blockedBy ? "; blocked until " + blockedBy + " gains a " + R.next + " level" : ""));
      climb = el(
        "div",
        { className: "climb" + (blockedBy ? " blocked" : "") },
        el("div", { className: "climb-head" }, el("span", {}, "Toward ", badge(R.next)), el("span", { className: "sub", textContent: there + " of " + R.constituents.length + " standards there (" + share + "%)" })),
        blockedBy ? el("div", { className: "climb-track" }, bar, el("span", { className: "climb-lock", title: "No " + R.next + " level exists yet on " + blockedBy }, lockIcon(), " blocked by a missing level")) : bar,          el(
          "ul",
          {},
          ...R.holding.map(function (c) {
            var stuck = c.level === c.top;
            return el("li", { className: stuck ? "stuck" : "" }, el("span", { className: "mark", ariaHidden: "true", textContent: stuck ? "⊘" : "↑" }), el("span", {}, link("scorecard/" + enc(c.name), "", title(D, c.name)), stuck ? stuckNote(D, c.name, R.next) : el("span", { className: "sub", textContent: " lift from " + c.level + " to " + R.next })));
          }),
        ),
      );
    }
    var left = el(
      "div",
      {},
      el(
        "div",
        { className: "badge-big" },
        medal(level, 72),
        el("div", {}, el("div", { className: "kicker", textContent: "Repository level" }), el("h2", { className: "levelword", textContent: level })),
      ),
      el("p", { className: "verdict", textContent: sentence }),
      wins.length ? el("p", { className: "wins" }, el("b", { textContent: "✓ Already: " }), wins.join(" · ")) : null,
      (function () {
        var off = furthestOff(D, S);
        if (!off) return null;
        return el(
          "p",
          { className: "attn" },
          el("b", { textContent: "One entity, apart from the repository level: " }),
          link("entity/" + enc(off.id), "", shortId(off.id)),
          " on ",
          link("scorecard/" + enc(off.name), "", title(D, off.name)),
          off.rule
            ? el("span", {}, off.fails ? ", held by " : ", waiting on ", link("rule/" + enc(off.name) + "/" + enc(off.rule), "", ruleTitle(off.name, off.rule)), off.fails ? ", which fails." : ", which was not run in this build.")
            : ".",
        );
      })(),
      nextBox,
      climb,
    );
    var ladder = el("div", { className: "ladder", style: "--steps:" + R.ladder.length });
    ladder.setAttribute("aria-label", "Repository standards by lowest level");
    R.ladder.forEach(function (l) {
      var here = R.constituents.filter(function (c) {
        return c.level === l;
      });
      var rung = el(
        "div",
        { className: "rung" + (l === level ? " here" : "") + (here.length ? "" : " vacant"), style: "--lvl:" + fill(l) },
        el("div", { className: "rh" }, medal(l, 22), l, el("span", { className: "n", textContent: String(here.length) })),
      );
      if (!here.length) rung.append(l === "none" ? el("div", { className: "empty good", textContent: "✓ No repository standard at none" }) : el("div", { className: "empty", textContent: "—" }));
      here.forEach(function (c) {
        var done = c.level === c.top;
        var caps = done && R.next && c.level === level;
        var a = link("scorecard/" + enc(c.name), caps ? "capped" : done ? "done" : "", [title(D, c.name), caps ? el("span", { className: "capmark" }, lockIcon(), " at its top level, so it caps the repository") : done ? el("span", { className: "topmark", textContent: "✓ top level" }) : null]);
        a.title = caps ? c.name + ": at its only top level, " + c.level + ", which holds the repository there" : done ? c.name + ": already at its top level, " + c.level : c.name;
        rung.append(a);
      });
      ladder.append(rung);
    });
    var at = verdict.indexOf(": ");
    var needs = at > 0 && verdict.indexOf("Needs") === 0;
    var almost = at > 0 && verdict.indexOf("Almost") === 0;
    var tone = needs ? "none" : almost ? "bronze" : "gold";
    var seeThem = function (this: HTMLElement) {
      var h = this.closest(".seikika-report")?.querySelector("#need-att");
      if (h) h.scrollIntoView({ behavior: "smooth", block: "start" });
    };
    var statusLead = el(
      "div",
      { className: "status-lead" },
      el("div", { className: "kicker", textContent: "Status" }),
      el("h2", { className: "levelword", style: "color:" + ink(tone) }, at > 0 ? verdict.slice(0, at) : verdict),
      at > 0
        ? el(
            "p",
            { className: "verdict" },
            verdict.slice(at + 2).replace(/^./, function (ch) { return ch.toUpperCase(); }) + " ",
            el("button", { className: "link", textContent: "See them ↓", onclick: seeThem }),
          )
        : null,
      absentSections(D, campaignNames) ? el("p", { className: "sub", style: "margin:8px 0 0", textContent: absentSections(D, campaignNames) }) : null,
    );
    section.append(
      statusLead,
      left,
      el(
        "div",
        {},
        el("h3", { style: "margin-top:0", textContent: "Where each repository standard stands" }),
        ladder,
        el(
          "p",
          { className: "sub", style: "margin:10px 0 0" },
          "Only these standards set the repository level. The other scorecards rate single entities, such as one rule or one skill, and are listed below." +
            (R.ceiling !== R.ladder[R.ladder.length - 1] && R.ceiling !== level
              ? " " +
                plural(
                  R.constituents.filter(function (c) {
                    return c.top === R.ceiling;
                  }).length,
                  "standard tops",
                  "standards top",
                ) +
                " out at " +
                R.ceiling +
                ", so " +
                R.ceiling +
                " is the highest level the repository can reach."
              : ""),
        ),
      ),
    );
    return section;
  },

  tiles(D: ReportData, S: Summary, campaignNames) {
    var campaigns = D.campaigns || {};
    var c = S.checks;
    var total = c.pass + c.vacuous + c.fail + c.unknown;
    var pct = shareOf(c.pass, total);
    var checkParts = [
      { cls: "pass", n: c.pass, name: "pass" },
      { cls: "fail", n: c.fail, name: "fail" },
      { cls: "unknown", n: c.unknown, name: "not run" },
      { cls: "vacuous", n: c.vacuous, name: "not assessed" },
    ];
    var checkLine = checkParts.map(function (p) { return fmt(p.n) + " " + p.name; }).join(", ");
    var checkLabel = checkLine + ", of " + fmt(total) + " checks";
    var on = campaignNames.filter(function (n) {
      return campaignStanding(D, campaigns[n]) === "on";
    }).length;
    var debt = S.rows.filter(function (r) {
      return r.none > 0 && !r.compare;
    }).length;
    var scoredEntities = Object.keys(S.worst).length;
    var tops = new Set(
      S.rows
        .filter(function (r) {
          return !r.compare;
        })
        .map(function (r) {
          return known((r.sc.levels || []).slice(-1)[0]) || "gold";
        }),
    );
    var topList = LADDER.filter(function (l) {
      return tops.has(l);
    });
    var topMedal = topList[topList.length - 1] || "gold";
    var goldIds = S.atTop;
    var golden = goldIds.length;
    var unjudged = new Set();
    Object.keys(D.unassessed || {}).forEach(function (card) {
      var rows = (D.scores || {})[card] || {};
      (D.unassessed || {})[card].forEach(function (id) {
        if (rows[id] && rows[id].level !== "skipped") unjudged.add(id);
      });
    });
    var goldUnjudged = goldIds.filter(function (id) {
      return unjudged.has(id);
    }).length;
    // Counted per entity, one numerous kind can carry the figure; say so when it is a large share.
    var perKind: Record<string, number> = {};
    Object.keys(S.worst).forEach(function (id) {
      var k = S.kindOf[id] || "";
      perKind[k] = (perKind[k] || 0) + 1;
    });
    var bigKind = Object.entries(perKind).sort(function (a, b) {
      return b[1] - a[1];
    })[0];
    var kindNote = bigKind && bigKind[0] && bigKind[1] * 3 >= scoredEntities && Object.keys(perKind).length > 1 ? "Counted per entity; the largest group is " + kindCount(D, bigKind[0], bigKind[1]) + "." : null;
    var tile = function (path, cls, lead, big, text) {
      return link(path, "tile " + (cls || ""), [lead, el("div", {}, el("strong", { textContent: big }), el("span", {}, ...[].concat(text)))]);
    };
    var shown = [
      total ? tile("scorecards", "good", checkBar(checkParts, checkLabel), pct + "%", [checkLine, el("small", { className: "tile-note", textContent: "of " + fmt(total) + " checks. The four counts add up to that total." })]) : null,
      scoredEntities ? tile("catalog", "", medal(topMedal, 40), fmt(golden), ["of " + fmt(scoredEntities) + " scored entities are at the top level of every scorecard that rates them", topList.length > 1 ? el("small", { className: "tile-note", textContent: "Top levels differ by scorecard: " + andList(topList) + "." }) : null, goldUnjudged ? el("small", { className: "tile-note", textContent: fmt(goldUnjudged) + " of those still await an agent's assessment" }) : null, kindNote ? el("small", { className: "tile-note", textContent: kindNote }) : null]) : null,
      scoredEntities ? tile("scorecards", debt ? "bad" : "good", medal(debt ? "none" : "gold", 40), String(debt), debt === 1 ? "scorecard has entities at none" : debt ? "scorecards have entities at none" : "scorecards with entities at none") : null,
      campaignNames.length ? tile("campaigns", on === campaignNames.length ? "good" : "", kpiPips(on, campaignNames.length, on + " of " + campaignNames.length + " campaigns on target"), on + " of " + campaignNames.length, "campaigns on target") : null,
    ].filter(Boolean);
    return shown.length ? el("div", { className: "tiles" }, ...shown) : null;
  },

  campaignCard(D: ReportData, name, current?) {
    var c = (D.campaigns || {})[name];
    var state = campaignState(c);
    var pct = c.percent == null ? 0 : c.percent;
    var target = c.targetPercent == null ? 100 : c.targetPercent;
    var days = daysLeft(c.end);
    var each = includeProgress(D, c);
    var toGo = each.reduce(function (n, p) {
      return n + (p.met ? 0 : p.below);
    }, 0);
    // A campaign with no shared scope still has a share. Draw that share like every other card,
    // and keep "on target" for a card that has met the target.
    var rated = each.reduce(function (n, p) {
      return n + (p.known ? p.rated : 0);
    }, 0);
    var meeting = each.reduce(function (n, p) {
      return n + (p.known ? p.rated - p.below : 0);
    }, 0);
    var drawn = state;
    var drawnPct = pct;
    var drawnEach = each;
    const standing = campaignStanding(D, c);
    if (state === "empty" && rated && standing !== "empty") {
      drawnPct = Math.floor((100 * meeting) / rated);
      drawn = standing;
      drawnEach = [];
    }
    var status =
      drawn === "empty"
        ? toGo
          ? el("span", { className: "pill bad", textContent: plural(toGo, "entity", "entities") + " to go" })
          : el("span", { className: "pill", textContent: rated ? "waiting for scorecards" : "not scored yet" })
        : drawn === "on"
          ? el("span", { className: "pill good", textContent: "on target" })
          : el("span", { className: "pill bad", textContent: plural(state === "empty" ? toGo : (c.inScope || 0) - (c.meeting || 0), "entity", "entities") + " to go" });
    var a = link("campaign/" + enc(name), "card", [
      goalBar(drawn, drawnPct, target, false, drawnEach),
      el(
        "div",
        {},
        el("div", { className: "t", textContent: c.title || name }),
        el("div", { className: "s" }, status, days != null && days >= 0 && c.status !== "ended" ? " · " + plural(days, "day") + " left" : c.status === "ended" ? " · ended" : ""),
      ),
    ]);
    if (current) a.setAttribute("aria-current", "true");
    return a;
  },

  scorecardTable(D: ReportData, rows, floors?) {
    var why = function (r, indent) {
      var p = scPurpose(r.sc);
      return p ? el("span", { className: "rp" + (indent ? " in" : ""), textContent: p }) : null;
    };
    var wrap = el("div", { className: "rows" });
    wrap.append(el("div", { className: "rows-head" }, el("span", { textContent: "Scorecard" }), el("span", { className: "dist", textContent: "Entities by level" }), el("span", { textContent: rows.some(function (r) { return r.scored; }) ? "At none" : "Status" })));
    rows.forEach(function (r) {
      wrap.append(
        link("scorecard/" + enc(r.name), "row", [
          floors
            ? el("div", { className: "medal-col" }, medal(floorOf(D, r.name) || "not scored", 30), el("div", {}, ...cardName(D, r.name), roleMark(scorecardRole(r.sc)), el("span", { className: "weakest" }, "weakest ", floorOf(D, r.name) ? floorPill(D, r.name) : "not scored", topNote(D, r.name, floorOf(D, r.name)))))
            : el("div", {}, ...cardName(D, r.name), roleMark(scorecardRole(r.sc))),
          el("div", { className: "dist" }, barEl(splitUnassessed(D, r.name, r.parts)), el("div", { className: "sub", style: "font-size:12px;margin-top:4px" }, ...scCaption(D, r, true))),
          el("div", { className: "num" + (r.none ? " bad" : "") }, el("strong", { textContent: r.scored ? String(r.none) : "—" }), el("span", { textContent: r.scored ? "at none" : "not scored" })),
          why(r, floors),
        ]),
      );
    });
    return wrap;
  },

  overview(D: ReportData, S: Summary) {
    var parts = this.overviewParts(D, S);
    return el("div", {}, ...parts.lead, ...parts.rest);
  },

  // The overview in reading order for its three readers: the verdict and the numbers an executive
  // needs first, then (between lead and rest, drawn by the app) how groups compare, then the work
  // an owner acts on, and last the meta-standards an operator maintains.
  overviewParts(D: ReportData, S: Summary): { lead: (Node | null)[]; rest: (Node | null)[] } {
    var catalog = D.catalog || {};
    var campaignNames = campaignNamesSorted(D);
    var self = this;
    var isMeta = function (r) {
      return scorecardRole(r.sc) === "meta";
    };
    var workRows = S.rows.filter(function (r) {
      return !isMeta(r);
    });
    var metaRows = S.rows.filter(function (r) {
      return isMeta(r) && !r.compare;
    });
    var attention = workRows.filter(function (r) {
      return r.none > 0 && !r.compare;
    });
    var clear = workRows.filter(function (r) {
      return r.none === 0 && !r.compare && r.scored;
    });
    var unscored = workRows.filter(function (r) {
      return !r.compare && !r.scored;
    });
    var clearHollow = clear.filter(function (r) {
      return splitUnassessed(D, r.name, r.parts).some(function (p) {
        return p.hollow;
      });
    });
    var clearBelow = clear.filter(function (r) {
      return clearHollow.indexOf(r) < 0 && r.topShare < 100;
    });
    var accounted = attention.length + clear.length + unscored.length;
    var clean = clear.length - clearHollow.length;
    var named = function (rows) {
      return rows.flatMap(function (r, i) {
        return [i ? ", " : "", link("scorecard/" + enc(r.name), "", title(D, r.name))];
      });
    };
    // Each clause is a part of the scorecard count in the header, so the parts add to it.
    var clearLine = el(
      "span",
      {},
      (attention.length
        ? "Of " + plural(accounted, "scorecard") + ", " + plural(attention.length, "has an entity at the none level", "have an entity at the none level") + ". "
        : "No scorecard has an entity at the none level. "),
      clean && (attention.length || clearBelow.length || clearHollow.length)
        ? el(
            "span",
            {},
            plural(clean, "has no entity at the none level", "have no entity at the none level"),
            clearBelow.length
              ? el("span", {}, " (", plural(clearBelow.length, "of which still has entities below its top level", "of which still have entities below their top level"), ": ", ...named(clearBelow), ")")
              : null,
            ". ",
          )
        : null,
      clearHollow.length
        ? el("span", { className: "unjudged-n" }, plural(clearHollow.length, "has no entity at the none level only because no agent has assessed it yet", "have no entity at the none level only because no agent has assessed them yet"), " (", ...named(clearHollow), "). ")
        : null,
      unscored.length ? plural(unscored.length, "is not scored yet", "are not scored yet") + ". " : null,
    );
    var showAll = false;
    var clearWrap = el("div");
    var drawClear = function () {
      clearWrap.replaceChildren(
        showAll
          ? el(
              "div",
              {},
              el(
                "p",
                { className: "empty good" },
                clearLine,
                el("button", {
                  className: "link",
                  textContent: "Hide them",
                  ariaExpanded: "true",
                  onclick: function () {
                    showAll = false;
                    drawClear();
                    var b = clearWrap.querySelector("button");
                    if (b) b.focus();
                  },
                }),
              ),
              self.scorecardTable(D, clear),
            )
          : el(
              "p",
              { className: "empty good" },
              clearLine,
              el("button", {
                className: "link",
                textContent: "Show them",
                ariaExpanded: "false",
                onclick: function () {
                  showAll = true;
                  drawClear();
                  var b = clearWrap.querySelector("button");
                  if (b) b.focus();
                },
              }),
            ),
      );
    };
    drawClear();
    var attFold = attention.length > 4 ? 3 : attention.length;
    var attTable = attention.length ? this.scorecardTable(D, attention.slice(0, attFold)) : null;
    var attMore =
      attention.length > attFold
        ? el(
            "div",
            { className: "more" },
            el("button", {
              className: "link",
              ariaExpanded: "false",
              textContent: "Show the other " + fmt(attention.length - attFold) + " that need attention",
              onclick: function (this: HTMLElement) {
                var open = this.getAttribute("aria-expanded") !== "true";
                var shown = open ? self.scorecardTable(D, attention) : self.scorecardTable(D, attention.slice(0, attFold));
                (attTable as HTMLElement).replaceWith(shown);
                attTable = shown;
                this.setAttribute("aria-expanded", String(open));
                this.textContent = open ? "Show only the first " + attFold : "Show the other " + fmt(attention.length - attFold) + " that need attention";
                var next = open && shown.querySelectorAll<HTMLElement>("a.row")[attFold];
                if (next) next.focus();
              },
            }),
          )
        : null;
    var metaAttention = metaRows.filter(function (r) {
      return r.none > 0;
    });
    var metaSection = metaRows.length
      ? el(
          "section",
          { className: "meta-standards" },
          el(
            "div",
            { className: "head" },
            el("h2", { id: "meta-att" }, roleMark("meta"), " Meta-standards"),
            link("scorecards?role=meta", "", "All " + plural(metaRows.length, "meta-standard") + " →"),
          ),
          el("p", { className: "lede", textContent: "These rate the standards themselves: whether each rule, scorecard and field is tested, explained and decided. Portal operators act on them. A low level here means a standard may score work wrongly, not that the work failed." }),
          metaAttention.length
            ? this.scorecardTable(D, metaAttention.slice(0, 3))
            : el("p", { className: "empty good", textContent: "No meta-standard has a rule, scorecard or field at the none level." }),
          metaAttention.length > 3
            ? el("p", { className: "more" }, link("scorecards?role=meta", "", "See the other " + fmt(metaAttention.length - 3) + " meta-standards that need attention →"))
            : null,
        )
      : null;
    var lead = [this.hero(D, S, campaignNames), this.tiles(D, S, campaignNames)];
    var rest = [
      standardDecisions(D),
      campaignNames.length
        ? el(
            "section",
            {},
            el("div", { className: "head" }, el("h2", { textContent: "Campaigns" }), el("span", { className: "sub", textContent: "Goals with a target, behind target first; a bar turns green once it passes its target mark" })),
            el(
              "div",
              { className: "cards" },
              ...campaignNames.map(function (n) {
                return self.campaignCard(D, n);
              }),
            ),
          )
        : null,
      tracksSorted(D, S).length
        ? el(
            "section",
            {},
            el("div", { className: "head" }, el("h2", { textContent: "Tracks" }), link("tracks", "", "All tracks →")),
            el("p", { className: "lede", textContent: (furthestTrack(D, S) ? plural(tracksSorted(D, S).length, "long-running line") + " of work. " + trackTitle(D, furthestTrack(D, S)) + " has the lowest share of entities at the top level. " : "") + "Each ring is its scorecards' average share of entities at the top level." + (tracksSorted(D, S).some(function (t) {
                return t.compare;
              })
                ? " The comparison track's ring counts factors ahead of a rival instead."
                : "") + " Open a track for its scorecards and campaigns." }),
            this.trackStrip(D, S, tracksSorted(D, S), "Tracks", true),
          )
        : null,
      el(
        "section",
        {},
        el(
          "div",
          { className: "head" },
          el("h2", { id: "need-att" }, metaRows.length ? roleMark("standard") : null, metaRows.length ? " " : null, attention.length ? (metaRows.length ? "Standards that need attention" : "Scorecards that need attention") : metaRows.length ? "Standards" : "Scorecards"),
          attention.length ? el("span", { className: "sub", textContent: "Most entities at none first" }) : null,
        ),
        el("p", { className: "lede", textContent: noFacts(S) ? "No entity has a level yet, so these scorecards have nothing to show." : "Each scorecard rates every entity of one kind against levels of rules. An entity is at none until it passes every rule of the first level." }),
        metaRows.length ? null : roleNote(workRows.filter(function (r) { return !r.compare; }).map(function (r) { return scorecardRole(r.sc); })),
        unscored.length === workRows.length ? null : levelLegend(D, workRows),
        attTable,
        attMore,
        clear.length ? clearWrap : null,
        unscored.length ? el("div", {}, el("p", { className: "empty", textContent: plural(unscored.length, "scorecard has", "scorecards have") + " no scored entity yet:" }), this.scorecardTable(D, unscored)) : null,
      ),
      metaSection,
      !S.entityCount ? null : el(
        "section",
        {},
        el("div", { className: "head" }, el("h2", { textContent: "What's in the box" }), link("catalog", "", "Browse the catalog →")),
        ...kindGroupsOf(D).map(function (g) {
          return el(
            "div",
            { className: "boxrow" },
            el("div", { className: "bg" }, g.title, el("small", { textContent: plural(g.count, "entity", "entities") })),
            el(
              "div",
              { className: "box" },
              ...g.kinds.map(function (k) {
                var a = link("catalog/" + enc(k), "", [kindTitle(D, k), el("b", { textContent: fmt(catalog[k].length) })]);
                if (kindDescription(D, k)) a.title = kindDescription(D, k).replace(/`/g, "");
                return a;
              }),
            ),
          );
        }),
      ),
    ];
    return { lead: lead, rest: rest };
  },
} satisfies ThisType<ReportViews>;
