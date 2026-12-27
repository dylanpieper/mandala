// The stone rail's date view: off (the hand order), or newest first by when
// each note was created or last updated, with the date beside it. A view
// setting of this computer, so it lives in localStorage, as zoom does.
import type { Note } from './types';

export type DateView = 'off' | 'created' | 'updated';

const KEY = 'mandala.dates';
type Store = Pick<Storage, 'getItem' | 'setItem'>;

export function loadDates(store: Store = localStorage): DateView {
  const v = store.getItem(KEY);
  return v === 'created' || v === 'updated' ? v : 'off';
}

export function saveDates(view: DateView, store: Store = localStorage) {
  store.setItem(KEY, view);
}

// In the date view, the folders stay by default; hidden, every note is in one list.
const FOLDERS = 'mandala.dates.folders';

export function loadFolders(store: Store = localStorage): boolean {
  return store.getItem(FOLDERS) !== 'hidden';
}

export function saveFolders(shown: boolean, store: Store = localStorage) {
  store.setItem(FOLDERS, shown ? 'shown' : 'hidden');
}

/** The notes newest first by the chosen date, or as they came when the view is off. */
export function byDate(notes: Note[], view: DateView): Note[] {
  if (view === 'off') return notes;
  const t = (n: Note) => new Date(n[view]).getTime();
  return [...notes].sort((a, b) => t(b) - t(a));
}
