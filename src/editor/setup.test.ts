import { describe, expect, it } from 'vitest';
import { baseKeys } from './setup';

describe('baseKeys', () => {
  it('leaves ⌘↵ to the window, so it never edits the note', () => {
    expect(baseKeys.some((k) => k.key === 'Mod-Enter')).toBe(false);
  });
  it('leaves the window its other keys', () => {
    for (const key of ['Mod-[', 'Mod-]', 'Mod-i', 'Mod-/']) expect(baseKeys.some((k) => k.key === key)).toBe(false);
  });
});
