// Focus (⌘\) as it was left: this computer's preference, kept in
// localStorage like the rails and zoom, so Mandala opens the same way.
const KEY = 'mandala.focus';

type Store = Pick<Storage, 'getItem' | 'setItem'>;

export function loadFocus(store: Store = localStorage): boolean {
  return store.getItem(KEY) === 'on';
}

export function saveFocus(on: boolean, store: Store = localStorage) {
  store.setItem(KEY, on ? 'on' : 'off');
}
