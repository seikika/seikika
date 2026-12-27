---
id: D01M8VXR527GE5PTS62ASQ6D4G9
decided: 2026-12-02T17:44:00Z
---

# A rubric example needs a described case and a reason

## Decision Outcome

The `discriminates` rule counts a criterion's passing or failing example only when its `case`
has at least 8 words and its `reason` at least 3. Before, any non-blank `case` counted, so
two token examples such as `case: good` and `case: bad` reached gold without showing where
the criterion draws its line.

## Decision Drivers

The floors come from the 78 examples in Seikika's rubrics on 2026-12-02, whose cases ran from 8
to 28 words and reasons from 3 to 16: none of them regresses. As with `guided`, a word count
is only a floor. Generic prose of the right length still passes, and the rule's own
`hard-to-game` verdict stays fail until assessors apply rubrics to their examples blind.

## More Information

Narrows [D01M8T3DM5SCP2P655X354E65MY](./D01M8T3DM5SCP2P655X354E65MY.md). See
[thresholds](../design/thresholds.md#2-the-numbers).
