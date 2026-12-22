/** Where a caret at `at` belongs once `before` has become `after`: beside the same text. */
export const movedCaret = (before: string, after: string, at: number): number => {
  const shorter = Math.min(before.length, after.length);
  let same = 0;
  while (same < shorter && before[same] === after[same]) {
    same += 1;
  }
  return at <= same ? at : Math.max(same, after.length - (before.length - at));
};
