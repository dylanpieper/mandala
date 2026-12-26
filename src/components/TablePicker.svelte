<script lang="ts">
  // The table button's card: a small grid, as in a word processor. Hover to
  // choose the size (columns by rows below the header), click to put an empty
  // table at the caret. Esc, a click outside, a ⌘ key or a scroll closes it.
  // The card opens in the window's top layer (a popover), so no rail or
  // drawer covers it, and it stays inside the window (`lib/popover.ts`).
  import { onMount } from 'svelte';
  import { fly } from 'svelte/transition';
  import { placeBelow } from '../lib/popover';
  import { modHeld } from '../lib/keys';

  let { anchor, onPick, onClose }: { anchor: HTMLElement; onPick: (cols: number, rows: number) => void; onClose: () => void } = $props();

  const MAX = 6;
  let cols = $state(2);
  let rows = $state(2);
  let card: HTMLDivElement;
  let at = $state({ left: 0, top: 0 });

  function place() {
    at = placeBelow(anchor.getBoundingClientRect(), card.getBoundingClientRect(), { width: innerWidth, height: innerHeight });
  }

  onMount(() => {
    // An older WebKit has no popover: the card still opens, fixed, only not in the top layer.
    card.showPopover?.();
    place();
    // Wait a frame, so the click that opened the card does not close it. A
    // press on the table button is left to the button, which closes the card.
    const away = (e: PointerEvent) => !card.contains(e.target as Node) && !anchor.contains(e.target as Node) && onClose();
    const id = requestAnimationFrame(() => window.addEventListener('pointerdown', away));
    // The card is fixed, so a scroll would leave it behind its button: it closes instead.
    const scrolled = () => onClose();
    window.addEventListener('scroll', scrolled, { capture: true, passive: true });
    return () => {
      cancelAnimationFrame(id);
      window.removeEventListener('pointerdown', away);
      window.removeEventListener('scroll', scrolled, { capture: true });
    };
  });
</script>

<!-- A ⌘ key opens a sheet or moves a rail: the card makes way, so it never covers one. -->
<svelte:window onkeydown={(e) => (e.key === 'Escape' || (modHeld(e) && !['Meta', 'Control'].includes(e.key))) && onClose()} onresize={place} />

<div class="card" bind:this={card} popover="manual" role="dialog" aria-label="Insert a table" style:left="{at.left}px" style:top="{at.top}px" transition:fly={{ y: -6, duration: 180 }}>
  <div class="grid" role="grid" aria-label="Table size">
    {#each Array(MAX) as _, r}
      {#each Array(MAX) as _, c}
        <button
          class="cell"
          class:on={c < cols && r < rows + 1}
          class:head={r === 0}
          aria-label="{c + 1} columns, {Math.max(1, r)} rows"
          onpointerenter={() => ((cols = c + 1), (rows = Math.max(1, r)))}
          onfocus={() => ((cols = c + 1), (rows = Math.max(1, r)))}
          onclick={() => onPick(cols, rows)}
        ></button>
      {/each}
    {/each}
  </div>
  <span class="mono size">{cols} × {rows}</span>
</div>

<style>
  /* A popover: fixed in the top layer. Its own place, not the browser's centre. */
  .card {
    position: fixed;
    inset: auto;
    margin: 0;
    overflow: visible;
    color: inherit;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 12px;
    background: var(--raised);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: 0 12px 32px rgb(0 0 0 / 0.35);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(6, 18px);
    gap: 4px;
  }
  .cell {
    width: 18px;
    height: 18px;
    padding: 0;
    border: 1px solid var(--line);
    border-radius: 3px;
    background: transparent;
    transition:
      background var(--quick) var(--ease),
      border-color var(--quick) var(--ease);
  }
  .cell.on {
    border-color: var(--sand-line);
    background: var(--sand-ground);
  }
  /* The first row of the grid is the header row, in stone: a size of 3 × 2
     is a header and two rows below it. */
  .cell.head {
    border-color: var(--stone-line);
  }
  .cell.head.on {
    border-color: var(--stone);
    background: var(--stone-ground);
  }
  .size {
    font-size: 12px;
    color: var(--ash);
  }
</style>
