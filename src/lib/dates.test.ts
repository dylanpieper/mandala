import { describe, expect, it } from 'vitest';
import { byDate, loadDates, loadFolders, saveDates, saveFolders } from './dates';
import type { Note } from './types';

const note = (rel: string, created: string, updated: string): Note => ({ rel, title: rel, place: { kind: 'stone' }, created, updated });
const notes = [note('a', '2026-01-01T00:00:00Z', '2026-06-01T00:00:00Z'), note('b', '2026-03-01T00:00:00Z', '2026-02-01T00:00:00Z'), note('c', '2025-01-01T00:00:00Z', '2026-12-01T00:00:00Z')];
const rels = (ns: Note[]) => ns.map((n) => n.rel);

describe('byDate', () => {
  it('keeps the hand order when the view is off', () => {
    expect(rels(byDate(notes, 'off'))).toEqual(['a', 'b', 'c']);
  });
  it('puts the newest first, by the date chosen', () => {
    expect(rels(byDate(notes, 'created'))).toEqual(['b', 'a', 'c']);
    expect(rels(byDate(notes, 'updated'))).toEqual(['c', 'a', 'b']);
  });
  it('leaves the list it was given as it was', () => {
    byDate(notes, 'created');
    expect(rels(notes)).toEqual(['a', 'b', 'c']);
  });
});

describe('loadDates and saveDates', () => {
  const store = () => {
    const m = new Map<string, string>();
    return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
  };
  it('is off until a view is chosen, then remembers it', () => {
    const s = store();
    expect(loadDates(s)).toBe('off');
    saveDates('updated', s);
    expect(loadDates(s)).toBe('updated');
  });
  it('is off for anything it does not know', () => {
    const s = store();
    s.setItem('mandala.dates', 'sideways');
    expect(loadDates(s)).toBe('off');
  });
});

describe('loadFolders and saveFolders', () => {
  const store = () => {
    const m = new Map<string, string>();
    return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) };
  };
  it('keeps the folders until they are hidden, then remembers it', () => {
    const s = store();
    expect(loadFolders(s)).toBe(true);
    saveFolders(false, s);
    expect(loadFolders(s)).toBe(false);
    saveFolders(true, s);
    expect(loadFolders(s)).toBe(true);
  });
  it('keeps the folders for anything it does not know', () => {
    const s = store();
    s.setItem('mandala.dates.folders', 'maybe');
    expect(loadFolders(s)).toBe(true);
  });
});
