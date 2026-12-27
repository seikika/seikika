import assert from "node:assert/strict";
import test from "node:test";
import { litCount, unknownBlocks } from "./src/layer-map.ts";

const layer = { id: "core", label: "Core", blocks: [{ id: "a", label: "A" }, { id: "b", label: "B" }] };

test("the count says how much of a layer is used, and stays silent when nothing is picked", () => {
  assert.equal(litCount(layer, []), "");
  assert.equal(litCount(layer, ["a", "elsewhere"]), "1 of 2 used");
  assert.equal(litCount(layer, ["elsewhere"]), "none used");
});

test("ids that no layer has are reported", () => {
  assert.deepEqual(unknownBlocks([layer], ["a", "gone"]), ["gone"]);
});
