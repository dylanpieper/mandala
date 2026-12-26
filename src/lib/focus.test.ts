import { describe, expect, it } from 'vitest';
import { loadFocus, saveFocus } from './focus';

function store(): Pick<Storage, 'getItem' | 'setItem'> {
  const m = new Map<string, string>();
  return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => void m.set(k, v) };
}

describe('focus, kept for this computer', () => {
  it('is off the first time', () => {
    expect(loadFocus(store())).toBe(false);
  });
  it('opens as it was left', () => {
    const s = store();
    saveFocus(true, s);
    expect(loadFocus(s)).toBe(true);
    saveFocus(false, s);
    expect(loadFocus(s)).toBe(false);
  });
});
