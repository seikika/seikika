import assert from "node:assert/strict";
import test from "node:test";
import { formatInstant } from "./src/datetime.mjs";

const format = (value, timeZone = "America/New_York", locale = "en-US") => formatInstant({ value, locale, timeZone });
test("spring DST gap and equivalent offset representation", () => {
  assert.match(format("2024-03-10T06:59:59Z").label, /1:59:59.*EST/);
  assert.match(format("2024-03-10T07:00:00Z").label, /3:00:00.*EDT/);
  assert.deepEqual(format("2024-03-10T03:00:00-04:00"), format("2024-03-10T07:00:00Z"));
});
test("fall DST fold distinguishes the two local occurrences", () => {
  assert.match(format("2024-11-03T05:30:00Z").label, /1:30:00.*EDT/);
  assert.match(format("2024-11-03T06:30:00Z").label, /1:30:00.*EST/);
});
test("localization preserves the instant across a calendar-day boundary", () => {
  const result = format("2024-02-29T23:30:00Z", "Europe/Paris", "fr-FR");
  assert.match(result.label, /1 mars 2024/);
  assert.equal(result.iso, "2024-02-29T23:30:00.000Z");
});
test("declines invalid, ambiguous and non-string fields", () => {
  for (const value of [null, true, 0, {}, [], "2024-02-29", "2024-03-10T02:30:00", "2023-02-29T00:00:00Z",
    "2024-04-31T00:00:00Z", "2024-01-01T24:00:00Z", "2024-01-01T01:60:00Z", "2024-01-01T01:00:00+00:61", "garbage"]) {
    assert.equal(format(value), undefined);
  }
});
