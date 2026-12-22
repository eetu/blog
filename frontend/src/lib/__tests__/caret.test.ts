import { expect, test } from "vitest";

import { movedCaret } from "../caret.ts";

const moved = (before: string, after: string): string => {
  const at = before.indexOf("|");
  const caret = movedCaret(before.replace("|", ""), after, at);
  return `${after.slice(0, caret)}|${after.slice(caret)}`;
};

test("the caret stays beside its text when another passage changes", () => {
  expect(moved("one two| three", "one two three four")).toBe("one two| three four");
  expect(moved("one two| three", "zero one two three")).toBe("zero one two| three");
});

test("a caret in a removed passage goes to where the passage was", () => {
  expect(moved("one tw|o three", "one three")).toBe("one t|hree");
  expect(moved("gone|", "")).toBe("|");
});
