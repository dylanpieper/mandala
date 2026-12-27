<script lang="ts">
  import { flip } from 'svelte/animate';
  import { slide } from 'svelte/transition';
  import { draggable, droppable, type DropInfo, type DropOptions, type Lifted } from '../lib/drag.svelte';
  import Icon from './Icon.svelte';
  import type { Note } from '../lib/types';
  import { reveal } from '../lib/reveal';
  import { untrack } from 'svelte';

  let {
    notes,
    folders,
    empty,
    selected,
    onOpen,
    onPlace,
    onKeepInto,
    onCombine,
    onNewFolder,
    onRenameFolder,
    onRemoveFolder,
    onOrderFolders,
  }: {
    notes: Note[];
    /** Folders directly in stone/, empty ones included. */
    folders: string[];
    /** The folders that hold nothing: only these show the remove button. */
    empty: string[];
    selected: string | null;
    onOpen: (rel: string) => void;
    /** A stone note dropped in `folder`, before or after `target` (or at the end). */
    onPlace: (rel: string, folder: string, target: string | null, after: boolean) => void;
    /** A sand note dropped on stone: begin keeping it, into `folder`. */
    onKeepInto: (rel: string, folder: string) => void;
    /** A note held on another note and dropped: combine `dragged` into `into`. */
    onCombine: (into: string, dragged: string) => void;
    /** Make `stone/<name>/`. Gives back why it was refused, or null. */
    onNewFolder: (name: string) => Promise<string | null>;
    /** Rename `stone/<from>/`. Gives back why it was refused, or null. */
    onRenameFolder: (from: string, to: string) => Promise<string | null>;
    /** Take away an empty folder. */
    onRemoveFolder: (name: string) => void;
    /** The folders were dragged into a new order: every folder's name, first to last. */
    onOrderFolders: (names: string[]) => void;
  } = $props();

  const groupOf = (rel: string) => {
    const parts = rel.split('/');
    return parts.length > 2 ? parts[1] : '';
  };

  function dropIn(folder: string, target: string | null) {
    return {
      accepts: (item: Lifted) => item.kind !== 'folder' && item.rel !== target,
      // Resting on a note (not a folder) combines the two.
      onto: target !== null,
      drop: (item: Lifted, { after, onto }: DropInfo) => {
        if (onto && target) onCombine(target, item.rel);
        else if (item.kind === 'stone') onPlace(item.rel, folder, target, after);
        else onKeepInto(item.rel, folder);
      },
    };
  }

  // Grouped by the first folder under stone/.
  const groups = $derived.by(() => {
    const map = new Map<string, Note[]>(folders.map((f) => [f, []]));
    for (const n of notes) {
      const parts = n.rel.split('/');
      const group = parts.length > 2 ? parts[1] : '';
      map.set(group, [...(map.get(group) ?? []), n]);
    }
    // Folders in the order given (the person's own, then by name); loose notes last.
    return [...map.entries()].sort(([a], [b]) => (a === '' ? 1 : b === '' ? -1 : 0));
  });

  // Folders the person closed. A preference of this Mac's window, not of the
  // vault, so it lives in localStorage and never syncs.
  const KEY = 'mandala.stone.closed';
  let closed = $state<string[]>(JSON.parse(localStorage.getItem(KEY) ?? '[]'));
  $effect(() => localStorage.setItem(KEY, JSON.stringify(closed)));
  const named = $derived(groups.map(([g]) => g).filter(Boolean));
  const isClosed = (folder: string) => closed.includes(folder);
  const toggle = (folder: string) => (closed = isClosed(folder) ? closed.filter((f) => f !== folder) : [...closed, folder]);
  const allClosed = $derived(named.length > 0 && named.every(isClosed));
  const noneClosed = $derived(!named.some(isClosed));

  // A new folder: a name field at the top of the folder list, only after a click on +.
  let naming = $state(false);
  let folderName = $state('');
  let refused = $state<string | null>(null);
  function startNaming() {
    folderName = '';
    refused = null;
    naming = true;
  }
  async function nameKey(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      naming = false;
    } else if (e.key === 'Enter' && !e.isComposing) {
      // Enter while composing (Japanese, Chinese) picks the characters; it does not make the folder.
      e.preventDefault();
      if (making || e.repeat) return;
      if (!folderName.trim()) return void (naming = false);
      making = true;
      refused = await onNewFolder(folderName).finally(() => (making = false));
      if (!refused) naming = false;
    }
  }
  // Set while the core makes the folder, so a second Enter does not ask twice.
  let making = false;
  const focusField = (el: HTMLInputElement) => el.focus();

  // A double-click on a folder's name opens a field to rename it in place.
  // The first click of the two has toggled the folder: the second puts it back.
  let renaming = $state<string | null>(null);
  let newName = $state('');
  let renameRefused = $state<string | null>(null);
  let renamingNow = false;
  function startRename(folder: string) {
    toggle(folder);
    newName = folder;
    renameRefused = null;
    renaming = folder;
  }
  async function renameKey(e: KeyboardEvent, folder: string) {
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      renaming = null;
    } else if (e.key === 'Enter' && !e.isComposing) {
      e.preventDefault();
      if (renamingNow || e.repeat) return;
      if (!newName.trim() || newName.trim() === folder) return void (renaming = null);
      renamingNow = true;
      const wasClosed = isClosed(folder);
      renameRefused = await onRenameFolder(folder, newName).finally(() => (renamingNow = false));
      if (renameRefused) return;
      if (wasClosed) closed = [...closed.filter((f) => f !== folder), newName.trim()];
      renaming = null;
    }
  }
  const selectField = (el: HTMLInputElement) => {
    el.focus();
    // After the bound value is in, and after the double-click has placed its own caret.
    requestAnimationFrame(() => el.select());
  };

  // A folder dropped on another folder's block goes before or after it; on the
  // loose notes, it goes last.
  function folderHere(group: string): DropOptions {
    return {
      ...dropIn(group, null),
      accepts: (item) => item.kind !== 'folder' || item.rel !== group,
      list: (item) => item.kind === 'folder' && group !== '',
      drop: (item, info) => {
        if (item.kind !== 'folder') return dropIn(group, null).drop(item, info);
        const names = named.filter((f) => f !== item.rel);
        const at = group ? names.indexOf(group) + (info.after ? 1 : 0) : names.length;
        names.splice(at, 0, item.rel);
        onOrderFolders(names);
      },
    };
  }

  // An empty folder goes, and so does its place in the closed set.
  function remove(folder: string) {
    closed = closed.filter((f) => f !== folder);
    onRemoveFolder(folder);
  }

  // The open note is found in the rail: its folder opens if closed, and its row comes into view.
  let rail = $state<HTMLElement | undefined>();
  $effect(() => {
    const rel = selected;
    if (!rel?.startsWith('stone/')) return;
    const group = groupOf(rel);
    const opened = !!group && untrack(() => isClosed(group));
    if (opened) closed = untrack(() => closed.filter((f) => f !== group));
    // After the folder has opened (its slide is 220 ms) and the row is drawn.
    const wait = opened ? 240 : 0;
    const id = setTimeout(() => requestAnimationFrame(() => reveal(rail, rel, opened)), wait);
    return () => clearTimeout(id);
  });
</script>

<nav class="rail" bind:this={rail} aria-label="Stone, kept notes" use:droppable={{ accepts: (item) => item.kind === 'sand', drop: (item) => onKeepInto(item.rel, '') }}>
  <header>
    <div class="name"><span class="stone-mark"><Icon name="stone" size={15} /></span><h2>Stone</h2></div>
    <div class="end">
      <span class="mono count">{notes.length} kept</span>
      <button class="all" aria-label="New folder" title="New folder" onmousedown={(e) => e.preventDefault()} onclick={startNaming}><Icon name="plus" size={15} /></button>
      {#if named.length}
        <button class="all" aria-label="Collapse all folders" title="Collapse all" disabled={allClosed} onclick={() => (closed = [...named])}><Icon name="collapse" size={15} /></button>
        <button class="all" aria-label="Expand all folders" title="Expand all" disabled={noneClosed} onclick={() => (closed = [])}><Icon name="expand" size={15} /></button>
      {/if}
    </div>
  </header>
  <div class="groups">
    {#if naming}
      <div class="naming" transition:slide={{ duration: 160 }}>
        <label class="field">
          <span class="chev"><Icon name="folder" size={14} /></span>
          <input use:focusField bind:value={folderName} oninput={() => (refused = null)} onkeydown={nameKey} onblur={() => (naming = false)} placeholder="Folder name" aria-label="New folder name" spellcheck="false" />
        </label>
        {#if refused}<p class="refused" role="alert">{refused}</p>{/if}
      </div>
    {/if}
    {#each groups as [group, items] (group)}
      <section class="group" use:droppable={folderHere(group)} animate:flip={{ duration: 260 }} transition:slide={{ duration: 220 }}>
        {#if group}
          {#if renaming === group}
            <div class="naming">
              <label class="field">
                <span class="chev"><Icon name="folder" size={14} /></span>
                <input use:selectField bind:value={newName} oninput={() => (renameRefused = null)} onkeydown={(e) => renameKey(e, group)} onblur={() => (renaming = null)} aria-label="Rename folder {group}" spellcheck="false" />
              </label>
              {#if renameRefused}<p class="refused" role="alert">{renameRefused}</p>{/if}
            </div>
          {:else}
            <h3>
              <button class="folder" class:removable={empty.includes(group)} class:on={isClosed(group) && items.some((n) => n.rel === selected)} aria-expanded={!isClosed(group)} title="Double-click to rename" use:draggable={{ rel: group, title: group, kind: 'folder' }} onclick={(e) => e.detail < 2 && toggle(group)} ondblclick={() => startRename(group)}>
                <span class="chev" class:shut={isClosed(group)}><Icon name="chevron" size={14} /></span>
                <span class="fname">{group}</span>
                {#if isClosed(group) && !empty.includes(group)}<span class="mono n" transition:slide={{ axis: 'x', duration: 160 }}>{items.length}</span>{/if}
              </button>
              {#if empty.includes(group)}
                <button class="remove" aria-label="Remove folder {group}" title="Remove empty folder" onclick={() => remove(group)}><Icon name="close" size={13} /></button>
              {/if}
            </h3>
          {/if}
        {/if}
        {#if !group || !isClosed(group)}
          <div class="items" transition:slide={{ duration: 220 }}>
            {#each items as n (n.rel)}
              <button
                class="note"
                data-rel={n.rel}
                class:on={n.rel === selected}
                class:loose={!group}
                animate:flip={{ duration: 260 }}
                use:draggable={{ rel: n.rel, title: n.title, kind: 'stone' }}
                use:droppable={{ ...dropIn(groupOf(n.rel), n.rel), list: true }}
                onclick={() => onOpen(n.rel)}>{n.title}</button
              >
            {/each}
          </div>
        {/if}
      </section>
    {/each}
  </div>
</nav>

<style>
  .rail {
    width: 260px;
    flex-shrink: 0;
    padding: 20px 16px;
    border-right: 1px solid var(--line);
    --drop: var(--stone);
    background: var(--rail);
    display: flex;
    flex-direction: column;
    gap: 14px;
    overflow-y: auto;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .stone-mark {
    display: inline-flex;
    color: var(--stone);
    /* The stone is drawn low in its box (y 5 to 13 of 16): lift it to the letters. */
    transform: translateY(-1px);
  }
  h2 {
    margin: 0;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--stone);
    /* Trimmed to the capitals, so the stone beside it centres on the letters. */
    text-box: trim-both cap alphabetic;
  }
  .count {
    font-size: 12px;
    color: var(--dust);
  }
  .groups {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .end {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .end .count {
    margin-right: 6px;
  }
  .all {
    width: 22px;
    height: 22px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--dust);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    align-self: center;
    transition: background var(--quick) var(--ease), color var(--quick) var(--ease), opacity var(--quick) var(--ease);
  }
  .all:hover:not(:disabled) {
    background: var(--hover);
    color: var(--bone);
  }
  .all:disabled {
    opacity: 0.35;
    cursor: default;
  }
  .naming {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .field {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 8px 4px 4px;
    border-radius: 6px;
    background: var(--hover);
    font-size: 12px;
  }
  .field input {
    flex: 1;
    min-width: 0;
    border: 0;
    padding: 0;
    background: transparent;
    color: var(--bone);
    font: inherit;
    outline: none;
  }
  .refused {
    margin: 0;
    padding: 0 8px 0 22px;
    font-size: 11px;
    color: var(--dust);
  }
  section,
  .items {
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  h3 {
    position: relative;
    margin: 0;
    font-size: 12px;
    font-weight: 400;
  }
  /* Faint on every empty folder, in the place a count would take; full while its row is hovered. */
  .remove {
    position: absolute;
    top: 50%;
    right: 6px;
    transform: translateY(-50%);
    display: inline-flex;
    padding: 2px;
    border: 0;
    border-radius: 4px;
    background: transparent;
    color: var(--dust);
    opacity: 0.6;
    transition: opacity var(--quick) var(--ease), color var(--quick) var(--ease);
  }
  h3:hover .remove,
  .remove:focus-visible {
    opacity: 1;
  }
  .remove:hover {
    color: var(--bone);
  }
  .folder {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 8px 4px 4px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--ash);
    text-align: left;
    transition: background var(--quick) var(--ease), color var(--quick) var(--ease);
  }
  .folder:hover {
    background: var(--hover);
    color: var(--bone);
  }
  /* Room for the remove button, so it never covers the count. */
  .folder.removable {
    padding-right: 24px;
  }
  .folder.on {
    color: var(--stone);
  }
  .chev {
    display: inline-flex;
    color: var(--dust);
    transition: transform var(--settle) var(--ease);
  }
  .chev.shut {
    transform: rotate(-90deg);
  }
  .fname {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .n {
    font-size: 11px;
    color: var(--dust);
  }
  .note {
    text-align: left;
    border: 0;
    background: transparent;
    color: var(--bone);
    padding: 6px 8px 6px 22px;
    border-radius: 6px;
    transition: background var(--quick) var(--ease);
  }
  .note.loose {
    padding-left: 8px;
  }
  .note:hover {
    background: var(--hover);
  }
  .note.on {
    background: var(--stone-ground);
    color: var(--stone);
  }
</style>
