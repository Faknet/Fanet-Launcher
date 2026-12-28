<script context="module">
  let latestReleaseCache = null;
  let latestReleaseReq = null;
</script>

<script>
  // Native select yerine ozel acilir liste: surumler (arama + snapshot rozeti)
  // veya statik secenekler. Panel fixed konumlanir (overflow-hidden kartlarda kesilmez).
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { showSnapshots } from '../stores.js';
  import { t } from '../i18n/index.js';
  import Icon from './Icon.svelte';

  export let value = '';
  export let onPick = () => {};
  export let mode = 'versions'; // | 'options'
  export let options = []; // options modu: [{ v, label }]
  export let fallback = []; // versions modu yedegi: ['1.21', ...]
  export let autoLatest = false;

  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  let open = false;
  let q = '';
  let items = []; // [{ id, kind }]
  let loading = false;
  let loadedFor = '';
  let userPicked = false;
  let btn = null;
  let pos = { top: 0, left: 0, width: 200 };

  onMount(async () => {
    if (!autoLatest || mode !== 'versions' || !isTauri) return;
    try {
      if (!latestReleaseCache) {
        latestReleaseReq = latestReleaseReq || invoke('list_minecraft_versions', { kind: 'release' });
        const list = await latestReleaseReq;
        if (list?.length) latestReleaseCache = list[0].id;
      }
      if (latestReleaseCache && !userPicked) onPick(latestReleaseCache);
    } catch {
      latestReleaseReq = null;
    }
  });

  async function load() {
    if (mode !== 'versions' || !isTauri) return;
    loading = true;
    try {
      items = await invoke('list_minecraft_versions', { kind: $showSnapshots ? 'all' : 'release' });
    } catch {
      items = [];
    }
    loading = false;
  }

  // Snapshot ayari kapaliyken degistiyse listeyi eskit (sonraki acilista taze yuklenir)
  $: if ($showSnapshots !== undefined && !open) loadedFor = '';

  function place() {
    const r = btn?.getBoundingClientRect();
    if (!r) return;
    const w = Math.max(r.width, 200);
    pos = {
      top: r.bottom + 6,
      left: Math.max(8, Math.min(r.left, window.innerWidth - w - 8)),
      width: w
    };
  }

  function toggle() {
    open = !open;
    if (!open) return;
    q = '';
    place();
    const k = $showSnapshots ? 'all' : 'release';
    if (mode === 'versions' && loadedFor !== k) {
      loadedFor = k;
      load();
    }
  }

  function pick(v) {
    userPicked = true;
    onPick(v);
    open = false;
  }

  $: list = mode === 'versions'
    ? (items.length ? items : fallback.map((id) => ({ id, kind: 'release' })))
    : options.map((o) => ({ id: o.v, kind: '', label: o.label }));
  $: query = q.trim().toLowerCase();
  $: shown = (query ? list.filter((x) => x.id.toLowerCase().includes(query)) : list).slice(0, 120);
  $: btnLabel = mode === 'versions'
    ? value
    : (options.find((o) => o.v === value)?.label ?? value);
</script>

<button
  bind:this={btn}
  class="btn-press w-full px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm flex items-center gap-2 hover:border-[#3a3a3a] focus:border-[#00ff88] outline-none"
  on:click={toggle}
>
  <span class="truncate flex-1 text-left">{btnLabel}</span>
  <span class="text-gray-500 shrink-0"><Icon name="chevron" size={14} /></span>
</button>

{#if open}
  <div class="fixed inset-0 z-40" on:click={() => (open = false)}></div>
  <div
    class="fixed z-50 bg-[#161616] border border-[#333] rounded-xl shadow-2xl overflow-hidden flex flex-col"
    style="top: {pos.top}px; left: {pos.left}px; width: {pos.width}px; max-height: 260px;"
  >
    {#if mode === 'versions'}
      <div class="p-2 border-b border-[#2a2a2a]">
        <input
          class="w-full px-2.5 py-1.5 bg-[#0a0a0a] border border-[#2a2a2a] rounded text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
          placeholder={$t('picker.search')}
          bind:value={q}
        />
      </div>
    {/if}
    <div class="overflow-y-auto py-1">
      {#if loading}
        <div class="px-3 py-2.5 text-sm text-gray-500">{$t('picker.loading')}</div>
      {:else if shown.length === 0}
        <div class="px-3 py-2.5 text-sm text-gray-500">{$t('picker.empty')}</div>
      {:else}
        {#each shown as x (mode + x.id)}
          <button
            class="w-full px-3 py-2 text-sm flex items-center gap-2 hover:bg-[#00ff88]/10
              {value === x.id ? 'text-[#00ff88]' : 'text-gray-200'}"
            on:click={() => pick(x.id)}
          >
            <span class="truncate flex-1 text-left">{x.label ?? x.id}</span>
            {#if x.kind && x.kind !== 'release'}
              <span class="text-[10px] px-1.5 py-0.5 rounded bg-yellow-400/15 text-yellow-300 shrink-0">{x.kind}</span>
            {/if}
            {#if value === x.id}
              <span class="shrink-0"><Icon name="check" size={13} /></span>
            {/if}
          </button>
        {/each}
      {/if}
    </div>
  </div>
{/if}
