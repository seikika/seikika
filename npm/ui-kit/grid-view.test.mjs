import assert from "node:assert/strict";
import test from "node:test";
import { readGridView, writeGridView } from "./src/grid-view.ts";

function memoryStorage(initial = {}) {
  const values = new Map(Object.entries(initial));
  return {
    getItem(key) {
      return values.has(key) ? values.get(key) : null;
    },
    setItem(key, value) {
      values.set(key, String(value));
    },
  };
}

test("corrupt storage does not throw or return a layout", () => {
  globalThis.localStorage = memoryStorage({ view: "{", empty: "null" });
  assert.equal(readGridView("view"), undefined);
  assert.equal(readGridView("empty"), undefined);
  assert.equal(readGridView("missing"), undefined);
});

test("a partial payload keeps only strings and booleans", () => {
  globalThis.localStorage = memoryStorage({
    view: JSON.stringify({
      grouping: ["owner", 3, null, "publisher"],
      columnOrder: "entity",
      pinned: [false, "entity"],
      columnVisibility: { title: true, owner: "yes", source: false },
      extra: ["nope"],
    }),
  });
  assert.deepEqual(readGridView("view"), {
    grouping: ["owner", "publisher"],
    pinned: ["entity"],
    columnVisibility: { title: true, source: false },
  });
});

test("a storage failure while writing does not throw", () => {
  globalThis.localStorage = {
    getItem() {
      return null;
    },
    setItem() {
      throw new Error("blocked");
    },
  };
  assert.doesNotThrow(() => writeGridView("view", {
    grouping: ["owner"],
    columnOrder: [],
    columnVisibility: { title: true },
    pinned: [],
  }));
});
