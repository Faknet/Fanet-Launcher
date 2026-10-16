<script>
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { profiles, modSearchQuery, view } from '../stores.js';
  import Icon from '../components/Icon.svelte';
  import ModDetail from '../components/ModDetail.svelte';
  import { t } from '../i18n/index.js';

  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  const kinds = ['modpack', 'mod', 'resourcepack', 'datapack', 'shader'];
  const sorts = ['relevance', 'downloads', 'updated'];
  const PAGE = 20;

  let kind = 'mod';
  let sort = 'relevance';
  let page = 0;
  let total = 0;
  let results = [];
  let searching = false;
  let searched = false;
  let error = '';
  let busyId = '';  // "platform:id" indiriliyor
  let addedId = ''; // "platform:id" indirildi
  let addMsg = '';
  let pendingMod = null; // kurulum icin ornek secilen mod
  let pendingFile = null; // surum listesinden secili dosya {url, name}
  let detailMod = null; // detay ekrani acik olan mod
  let instQuery = '';

  $: pages = Math.max(1, Math.ceil(total / PAGE));
  $: pageList = (() => {
    const s = new Set([0, page - 1, page, page + 1, pages - 1]);
    return [...s].filter((n) => n >= 0 && n < pages).sort((a, b) => a - b);
  })();

  function fmt(n) {
    if (n >= 1_000_000) return (n / 1_000_000).toFixed(1) + 'M';
    if (n >= 1_000) return (n / 1_000).toFixed(1) + 'K';
    return String(n);
  }

  function shortDate(iso) {
    if (!iso) return '';
    const d = new Date(iso);
    if (isNaN(d)) return '';
    return d.toLocaleDateString(undefined, { day: 'numeric', month: 'short' });
  }

  async function search(newPage = 0) {
    if (searching) return;
    searching = true;
    page = newPage;
    error = '';
    try {
      const res = await invoke('search_mods', {
        query: $modSearchQuery.trim(),
        kind,
        sort,
        page
      });
      results = res.items;
      total = res.total;
      searched = true;
    } catch (e) {
      error = String(e);
      results = [];
      total = 0;
    } finally {
      searching = false;
    }
  }

  // Keşfet: acilista populer modlari yukle
  onMount(() => { if (isTauri) search(); });

  // Olusturma modalindan gelen sorguyu otomatik arat (bir kez)
  let lastAuto = '';
  $: if ($view === 'mods' && $modSearchQuery.trim() && $modSearchQuery !== lastAuto && !searching) {
    lastAuto = $modSearchQuery;
    search();
  }

  $: filteredInst = ($profiles || []).filter((p) =>
    p.name.toLowerCase().includes(instQuery.trim().toLowerCase())
  );

  function openInstall(r, file = null) {
    pendingMod = r;
    pendingFile = file;
    detailMod = null;
    instQuery = '';
  }

  async function installTo(p) {
    if (!pendingMod || busyId) return;
    busyId = `${pendingMod.platform}:${pendingMod.id}`;
    addMsg = '';
    try {
      const fname = pendingFile
        ? await invoke('install_mod_file', {
            profileId: p.id,
            fileUrl: pendingFile.url,
            fileName: pendingFile.name
          })
        : await invoke('download_mod', {
            profileId: p.id,
            platform: pendingMod.platform,
            projectId: pendingMod.id,
            gameVersion: p.version
          });
      addedId = `${pendingMod.platform}:${pendingMod.id}`;
      addMsg = `${$t('mods.added')} ${fname}`;
      pendingMod = null;
      pendingFile = null;
    } catch (e) {
      addMsg = String(e);
    } finally {
      busyId = '';
    }
  }
</script>

{#if detailMod}
  <ModDetail
    mod={detailMod}
    onClose={() => (detailMod = null)}
    onInstall={(m, f) => openInstall(m, f)}
  />
{:else}
<div class="p-6">
  <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-3 mb-4">
    <div class="flex gap-1 flex-wrap mb-3">
      {#each kinds as k}
        <button
          class="px-3.5 py-1.5 rounded-lg text-sm font-semibold
            {kind === k ? 'bg-[#00ff88]/15 text-[#00ff88]' : 'text-gray-400 hover:text-white'}"
          on:click={() => { if (kind !== k) { kind = k; search(0); } }}
        >
          {$t(`kind.${k}`)}
        </button>
      {/each}
    </div>
    <div class="relative mb-3">
      <span class="absolute left-3 top-1/2 -translate-y-1/2 text-gray-500 flex"><Icon name="search" size={15} /></span>
      <input
        class="w-full pl-9 pr-3 py-2.5 bg-[#0a0a0a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
        placeholder={$t('mods.search')}
        bind:value={$modSearchQuery}
        on:keydown={(e) => e.key === 'Enter' && search(0)}
      />
    </div>
    <div class="flex items-center gap-2 flex-wrap">
      <select
        class="px-3 py-1.5 bg-[#0a0a0a] border border-[#2a2a2a] rounded-lg text-white text-sm outline-none focus:border-[#00ff88]"
        bind:value={sort}
        on:change={() => search(0)}
      >
        {#each sorts as s}<option value={s}>{$t('mods.sortBy')} {$t(`sort.${s}`)}</option>{/each}
      </select>
      <div class="flex-1"></div>
      {#if pages > 1}
        <div class="flex items-center gap-1">
          <button
            class="w-7 h-7 rounded-full text-gray-400 hover:text-white hover:bg-[#2a2a2a] flex items-center justify-center disabled:opacity-30"
            disabled={page === 0 || searching}
            on:click={() => search(page - 1)}
            aria-label="Prev"
          >
            <Icon name="chevL" size={14} />
          </button>
          {#each pageList as n, i}
            {#if i > 0 && n - pageList[i - 1] > 1}<span class="text-gray-600 text-xs px-0.5">…</span>{/if}
            <button
              class="min-w-7 h-7 px-1 rounded-full text-sm font-semibold
                {n === page ? 'bg-[#00ff88]/15 text-[#00ff88]' : 'text-gray-400 hover:text-white'}"
              on:click={() => search(n)}
            >
              {n + 1}
            </button>
          {/each}
          <button
            class="w-7 h-7 rounded-full text-gray-400 hover:text-white hover:bg-[#2a2a2a] flex items-center justify-center disabled:opacity-30"
            disabled={page >= pages - 1 || searching}
            on:click={() => search(page + 1)}
            aria-label="Next"
          >
            <Icon name="chevR" size={14} />
          </button>
        </div>
      {/if}
    </div>
  </div>

  {#if error}
    <p class="text-red-400 text-sm mb-4">{error}</p>
  {/if}
  {#if addMsg}
    <p class="text-xs mb-4 {addedId ? 'text-[#00ff88]' : 'text-red-400'}">{addMsg}</p>
  {/if}

  {#if !searched && !error}
    <p class="text-gray-500 text-center py-12">{$t('instance.searchMods')}</p>
  {:else if results.length === 0}
    <p class="text-gray-500 text-center py-12">{$t('mods.empty')}</p>
  {:else}
    <div class="grid grid-cols-1 xl:grid-cols-2 gap-3">
      {#each results as r, i (r.platform + ':' + r.id)}
        {@const key = r.platform + ':' + r.id}
        <div class="anim-rise bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-3.5 flex gap-3.5" style="--d: {Math.min(i, 11) * 30}ms">
          {#if r.icon_url}
            <img src={r.icon_url} alt="" class="w-16 h-16 rounded-xl shrink-0 object-cover" loading="lazy" />
          {:else}
            <div class="w-16 h-16 rounded-xl shrink-0 bg-[#2a2a2a] flex items-center justify-center text-gray-500">
              <Icon name="package" size={28} />
            </div>
          {/if}
          <div class="min-w-0 flex-1">
            <div class="flex items-baseline gap-1.5 flex-wrap">
              <button class="font-bold text-white hover:underline text-left" on:click={() => (detailMod = r)}>{r.name}</button>
              {#if r.author}<span class="text-xs text-gray-500">• {r.author}</span>{/if}
            </div>
            <p class="text-xs text-gray-400 mt-1 line-clamp-2">{r.description}</p>
            {#if r.categories?.length}
              <div class="flex gap-1.5 mt-2 flex-wrap">
                {#each r.categories as c}
                  <span class="text-[10px] px-2 py-0.5 rounded-full bg-[#2a2a2a] text-gray-300">{c}</span>
                {/each}
              </div>
            {/if}
          </div>
          <div class="shrink-0 flex flex-col items-end justify-between gap-2">
            <button
              class="btn-press px-3 py-1.5 border border-[#00ff88] text-[#00ff88] rounded-xl text-xs font-bold hover:bg-[#00ff88] hover:text-black disabled:opacity-50 whitespace-nowrap"
              disabled={busyId === key || addedId === key}
              on:click={() => openInstall(r)}
            >
              {addedId === key ? '✓' : busyId === key ? $t('mods.adding') : `+ ${$t('mods.install')}`}
            </button>
            <div class="text-[11px] text-gray-500 text-right space-y-0.5">
              <div class="flex items-center justify-end gap-1"><Icon name="download" size={11} /> {fmt(r.downloads)}</div>
              {#if r.likes}<div class="flex items-center justify-end gap-1"><span>♡</span> {fmt(r.likes)}</div>{/if}
              {#if shortDate(r.updated)}<div>{shortDate(r.updated)}</div>{/if}
            </div>
          </div>
        </div>
      {/each}
    </div>
  {/if}
</div>
{/if}

{#if pendingMod}
  <div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade" on:click={() => (pendingMod = null)}>
    <div class="anim-modal bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl w-[28rem] max-w-[92vw] max-h-[80vh] flex flex-col shadow-2xl" on:click|stopPropagation>
      <div class="flex items-center justify-between px-5 py-4 border-b border-[#2a2a2a]">
        <h3 class="text-white font-bold">{$t('mods.installTitle')}</h3>
        <button class="btn-press w-8 h-8 rounded-full bg-[#0a0a0a] text-gray-400 hover:text-white flex items-center justify-center" on:click={() => (pendingMod = null)} aria-label="Close">
          <Icon name="x" size={14} />
        </button>
      </div>
      <div class="px-5 pt-4">
        <div class="relative">
          <span class="absolute left-3 top-1/2 -translate-y-1/2 text-gray-500 flex"><Icon name="search" size={14} /></span>
          <input
            class="w-full pl-9 pr-3 py-2 bg-[#0a0a0a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
            placeholder={$t('mods.searchInstance')}
            bind:value={instQuery}
          />
        </div>
        {#if addMsg}<p class="text-xs mt-2 {addedId ? 'text-[#00ff88]' : 'text-red-400'}">{addMsg}</p>{/if}
      </div>
      <div class="overflow-y-auto px-3 py-3 flex-1">
        {#if filteredInst.length === 0}
          <p class="text-gray-500 text-sm text-center py-8">{$t('mods.empty')}</p>
        {:else}
          {#each filteredInst as p (p.id)}
            <div class="flex items-center gap-3 px-2 py-2 rounded-xl hover:bg-[#222]">
              <span class="w-9 h-9 rounded-lg bg-[#2a2a2a] text-gray-400 flex items-center justify-center shrink-0">
                <Icon name="gamepad" size={18} />
              </span>
              <div class="min-w-0 flex-1">
                <div class="text-white text-sm font-semibold truncate">{p.name}</div>
                <div class="text-[11px] {p.loader === 'vanilla' ? 'text-yellow-300/80' : 'text-gray-500'}">{p.version} • {p.loader}</div>
              </div>
              <button
                class="btn-press px-3 py-1.5 bg-white text-black rounded-lg text-xs font-bold hover:bg-[#00ff88] disabled:opacity-50 shrink-0"
                disabled={!!busyId}
                on:click={() => installTo(p)}
              >
                {$t('mods.install')}
              </button>
            </div>
          {/each}
        {/if}
      </div>
      <div class="flex items-center justify-between px-5 py-3 border-t border-[#2a2a2a]">
        <span class="text-xs text-gray-500">{filteredInst.length} {$t('mods.instances')}</span>
        <button
          class="btn-press px-4 py-1.5 border border-[#2a2a2a] rounded-xl text-xs text-white hover:border-white"
          on:click={() => (pendingMod = null)}
        >
          {$t('library.cancel')}
        </button>
      </div>
    </div>
  </div>
{/if}
