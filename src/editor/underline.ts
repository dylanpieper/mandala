// Underline, as `<u>text</u>`: markdown has none, and Obsidian shows this
// tag with no plugin. Found by pattern, as wikilinks are, on one line only;
// live preview hides the tags off the caret and underlines the text.

const SPAN = /<u>([^\n]+?)<\/u>/g;

/** Each whole `<u>…</u>` span in `text`, by offset. */
export function underlines(text: string): { from: number; to: number }[] {
  return [...text.matchAll(SPAN)].map((m) => ({ from: m.index!, to: m.index! + m[0].length }));
}
