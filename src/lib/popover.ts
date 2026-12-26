// Where a small card opens under its button, in the window's top layer
// (`TablePicker.svelte`): its right edge in line with the button's, as
// before, then moved so it stays inside the window. Above the rails and
// drawers, since the top layer is above everything.

type Anchor = { left: number; right: number; bottom: number };
type Size = { width: number; height: number };

export function placeBelow(anchor: Anchor, card: Size, view: Size, margin = 8, gap = 8): { left: number; top: number } {
  const most = view.width - card.width - margin;
  const left = Math.max(margin, Math.min(anchor.right - card.width, most));
  return { left, top: anchor.bottom + gap };
}
