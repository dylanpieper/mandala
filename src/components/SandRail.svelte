<script lang="ts">
  import { flip } from 'svelte/animate';
  import { fly } from 'svelte/transition';
  import { drag, draggable, droppable, type Lifted } from '../lib/drag.svelte';
  import { leavingSoon, timeLeft, timeShare } from '../lib/time';
  import { LIVES } from '../lib/lives';
  import { newLife, setNewLife } from '../lib/newlife.svelte';
  import Hourglass from './Hourglass.svelte';
  import Icon from './Icon.svelte';
  import LifeMark from './LifeMark.svelte';
  import type { Life, SandItem } from '../lib/types';
  import { reveal } from '../lib/reveal';

  let {
    sand,
    selected,
    now,
    onOpen,
    onNew,
    onReturn,
    onCombine,
  }: {
    sand: SandItem[];
    selected: string | null;
    now: Date;
    onOpen: (rel: string) => void;
    onNew: (life: Life) => void;
    /** A stone note dropped anywhere on the rail: it returns to sand, once a lifespan is chosen. */
    onReturn: (rel: string) => void;
    /** A note held on a sand note and dropped: combine `dragged` into `into`. */
    onCombine: (into: string, dragged: string) => void;
  } = $props();

  // New note: one click makes a note with the default lifespan, whose icon it
  // shows. The chevron opens the five lifespans for a note with another one;
  // the menu's Default row sets the default and leaves the menu open.
  let menu = $state(false);
  let anchor = $state<HTMLElement | undefined>();
  const chosen = $derived(LIVES.find((l) => l.life === newLife.life) ?? LIVES[0]);
  function pick(life: Life) {
    menu = false;
    onNew(life);
  }
  function outside(e: PointerEvent) {
    if (menu && anchor && !anchor.contains(e.target as Node)) menu = false;
  }
  function menuKey(e: KeyboardEvent) {
    if (menu && e.key === 'Escape') {
      e.stopPropagation();
      menu = false;
    }
  }

  // Sand is always soonest-to-leave first, so it is not reordered by hand; it
  // drags onto stone, or onto another note to combine. Stone dropped anywhere
  // here comes back to sand.
  const stoneHere = { accepts: (item: Lifted) => item.kind === 'stone', drop: (item: Lifted) => onReturn(item.rel) };
  const stoneLifted = $derived(drag.item?.kind === 'stone');

  // The open note is found in the rail: its row comes into view.
  let rail = $state<HTMLElement | undefined>();
  $effect(() => {
    const rel = selected;
    if (!rel?.startsWith('sand/')) return;
    const id = requestAnimationFrame(() => reveal(rail, rel));
    return () => cancelAnimationFrame(id);
  });
</script>

<svelte:window onpointerdown={outside} onkeydowncapture={menuKey} />

<aside class="rail" class:taking={stoneLifted} bind:this={rail} aria-label="Sand, notes that will dissolve" use:droppable={stoneHere}>
  <header>
    <!-- The hourglass keeps time beside the sand: ⌘T turns it even when the rail is hidden. -->
    <div class="lead">
      <Hourglass />
    </div>
    <div class="name">
      <h2>Sand</h2>
      <span class="mark"><span class="grains" aria-hidden="true"><i></i><i></i><i></i></span><span class="count" aria-label="{sand.length} drifting">{sand.length}</span></span>
    </div>
  </header>

  <div class="new" bind:this={anchor}>
    <div class="split">
      <button class="make" aria-label="New {chosen.name.toLowerCase()} note, {chosen.long}" onclick={() => pick(chosen.life)}>
        <Icon name="plus" />New note<span class="icon" style="color: var(--life-{chosen.tone})"><Icon name={chosen.life} size={14} /></span>
      </button>
      <button class="more" aria-label="Other lifespans" aria-haspopup="menu" aria-expanded={menu} onclick={() => (menu = !menu)}>
        <span class="chev" class:open={menu}><Icon name="next" size={14} /></span>
      </button>
    </div>
    {#if menu}
      <div class="menu" role="menu" aria-label="Lifespan for the new note" transition:fly={{ y: -4, duration: 160 }}>
        {#each LIVES as l (l.life)}
          <button role="menuitem" aria-label="New {l.name.toLowerCase()} note, {l.long}" onclick={() => pick(l.life)}>
            <span class="icon" style="color: var(--life-{l.tone})"><Icon name={l.life} size={16} /></span>
            <span class="name">{l.name}</span>
            <span class="mono time">{l.time}</span>
          </button>
        {/each}
        <div class="default" role="group" aria-label="Default lifespan for one click">
          <span class="mono label">Default</span>
          <div class="lives">
            {#each LIVES as l (l.life)}
              <button class:on={l.life === newLife.life} aria-pressed={l.life === newLife.life} title={l.name} onclick={() => setNewLife(l.life)}>
                <span class="icon" style="color: var(--life-{l.tone})"><Icon name={l.life} size={16} /></span>
              </button>
            {/each}
          </div>
        </div>
      </div>
    {/if}
  </div>
  {#if stoneLifted}<p class="hint mono" transition:fly={{ y: -4, duration: 160 }}>Drop to return to sand</p>{/if}

  <div class="list">
    {#each sand as s (s.rel)}
      <button
        class="grain"
        data-rel={s.rel}
        class:on={s.rel === selected}
        class:low={leavingSoon(s.dissolves, now)}
        animate:flip={{ duration: 600 }}
        use:draggable={{ rel: s.rel, title: s.title, kind: 'sand', life: s.life }}
        use:droppable={{ accepts: (item: Lifted) => item.kind !== 'folder' && item.rel !== s.rel, onto: true, ontoOnly: true, drop: (item: Lifted) => onCombine(s.rel, item.rel) }}
        onclick={() => onOpen(s.rel)}
      >
        <span class="title">{s.title}</span>
        <span class="meta mono"><span><LifeMark life={s.life} /></span><span>{timeLeft(s.dissolves, now)}</span></span>
        <span class="bar" aria-hidden="true"><span style="width: {(timeShare(s.dissolves, now) * 100).toFixed(1)}%"></span></span>
      </button>
    {/each}
  </div>
</aside>

<style>
  .rail {
    width: 260px;
    flex-shrink: 0;
    padding: 20px 16px;
    border-left: 1px solid var(--line);
    --drop: var(--sand);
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
  .lead,
  .name {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  h2 {
    margin: 0;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--sand);
    /* Trimmed to the capitals, so the grains beside it centre on the letters. */
    text-box: trim-both cap alphabetic;
  }
  .grains {
    display: flex;
    gap: 2px;
  }
  .grains i {
    width: 3px;
    height: 3px;
    border-radius: 50%;
    background: var(--sand);
  }
  .grains i:nth-child(2) {
    opacity: 0.6;
  }
  .grains i:nth-child(3) {
    opacity: 0.3;
  }
  /* The count takes the mark's place while the name is hovered, centred on it. */
  .mark {
    position: relative;
    display: inline-flex;
    align-items: center;
  }
  .mark > :first-child,
  .count {
    transition: opacity var(--quick) var(--ease);
  }
  .count {
    position: absolute;
    left: 50%;
    top: 50%;
    transform: translate(-50%, -50%);
    opacity: 0;
    pointer-events: none;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.12em;
    color: var(--sand);
    text-box: trim-both cap alphabetic;
  }
  .name:hover .mark > :first-child {
    opacity: 0;
  }
  .name:hover .count {
    opacity: 1;
  }
  .rail {
    transition: background var(--quick) var(--ease);
  }
  .rail.taking {
    background: var(--sand-ground);
  }
  .new {
    position: relative;
  }
  /* One sand pill in two parts: the note, and the chevron for the menu. */
  .split {
    display: flex;
    height: 36px;
    border: 1px solid var(--sand-line);
    border-radius: var(--pill);
    background: var(--sand-ground);
    overflow: hidden;
  }
  .split button {
    border: 0;
    background: transparent;
    color: var(--sand);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    transition: background var(--quick) var(--ease);
  }
  .split button:hover,
  .split button:focus-visible {
    background: var(--hover);
    outline: none;
  }
  .split .make {
    flex: 1;
    padding-left: 10px;
  }
  .split .make .icon {
    display: inline-flex;
  }
  .split .more {
    width: 40px;
    border-left: 1px solid var(--sand-line);
  }
  .chev {
    display: inline-flex;
    transform: rotate(90deg);
    transition: transform var(--quick) var(--ease);
  }
  .chev.open {
    transform: rotate(-90deg);
  }
  .menu {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    right: 0;
    z-index: 5;
    padding: 6px;
    background: var(--raised);
    border: 1px solid var(--line);
    border-radius: 14px;
    box-shadow: 0 14px 36px rgb(0 0 0 / 0.4);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .menu button {
    height: 34px;
    padding: 0 10px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--ash);
    display: flex;
    align-items: center;
    gap: 10px;
    transition: background var(--quick) var(--ease), color var(--quick) var(--ease);
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--hover);
    color: var(--bone);
    outline: none;
  }
  /* The Default row: the lifespan one click gives, lit in sand. */
  .default {
    margin-top: 4px;
    padding: 8px 4px 2px;
    border-top: 1px solid var(--line);
  }
  .default .label {
    display: block;
    padding: 0 6px 6px;
    font-size: 11px;
    color: var(--dust);
  }
  .default .lives {
    display: flex;
    gap: 4px;
  }
  .menu .default button {
    flex: 1;
    height: 30px;
    padding: 0;
    justify-content: center;
    border: 1px solid transparent;
  }
  .menu .default button.on {
    border-color: var(--sand-line);
    background: var(--sand-ground);
  }
  .menu .icon {
    display: inline-flex;
  }
  .menu .name {
    flex: 1;
    text-align: left;
  }
  .menu .time {
    font-size: 11px;
    color: var(--dust);
  }
  .hint {
    margin: 0;
    text-align: center;
    font-size: 11px;
    color: var(--sand);
  }
  .list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .grain {
    text-align: left;
    border: 0;
    background: transparent;
    color: var(--bone);
    padding: 10px;
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    transition: background var(--quick) var(--ease);
  }
  .grain:hover {
    background: var(--hover);
  }
  .grain.on {
    background: var(--sand-ground);
  }
  .title {
    line-height: 1.35;
  }
  .meta {
    display: flex;
    justify-content: space-between;
    font-size: 11px;
    color: var(--ash);
  }
  .bar {
    display: block;
    height: 2px;
    background: var(--line);
    border-radius: 2px;
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 2px;
    margin-left: auto;
    background: var(--sand);
    transition: width var(--settle) var(--ease);
  }
  .low .bar span {
    background: var(--vermilion);
  }
</style>
