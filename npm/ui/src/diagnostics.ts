/** What the server found in a portal's setup, in a sentence, and what to do about it. Its own message has the examples. */
const SAID: Record<string, { what: string; next: string }> = {
  "relation.dropped": { what: "Some items name others that are not in the catalog, so those links are not shown.", next: "Add what is missing where its kind is listed, or correct the names." },
  "relation.wrong-kind": { what: "Some items are linked to a kind of thing that the link does not allow, so those links are not shown.", next: "Correct the names, or allow that kind for the link." },
  "relation.cardinality-conflict": { what: "Some items have several values where the link allows one.", next: "Correct the source, or let the link hold many." },
  "relation.cardinality-unobserved": { what: "A link that every item should have was not seen.", next: "Check that a source reports it." },
  "documents.no-entity": { what: "Some documents belong to nothing in the catalog, so nobody can open them.", next: "Correct which item each document goes to, or add the missing items." },
  "documents.duplicate": { what: "Two documents have the same address, so only one is shown.", next: "Give each its own path." },
  "documents.error": { what: "The rule that places documents failed for some of them.", next: "Correct the rule." },
  "compare.missing": { what: "A comparison names an item that is not in the catalog, so it has nothing to compare.", next: "Correct its name, or add the item." },
  "entity.conflict": { what: "Two kinds claim the same entity.", next: "Give the entities of each kind their own ids." },
  "map.no-match": { what: "Some records fit none of the rules that make items out of them.", next: "Add a rule for them, or leave them out in one." },
  "map.unknown-field": { what: "A rule sets a field that its kind does not have.", next: "Declare the field, or correct its name." },
  "map.id-wrong-prefix": { what: "Some ids have another prefix than the permission model uses for their kind, so the portal hides those items.", next: "Correct the id in the mapping." },
  "map.error": { what: "A rule that makes items out of records failed for some records.", next: "Correct the rule." },
  "computed.error": { what: "A field that is worked out from others failed for some items.", next: "Correct its expression." },
  "rule.error": { what: "A scorecard rule could not be worked out for some items, so it is unknown for them. Their data is there.", next: "Correct its check." },
  "tuples.error": { what: "A permission rule failed for some items, so it grants nothing for them.", next: "Correct the rule." },
  "options.error": { what: "The choices of an action’s form could not be worked out for some items.", next: "Correct the expression." },
};
export const explain = (code: string) => SAID[code]
  ?? { what: "Something in the portal’s setup needs a look.", next: "The details say what was found." };
