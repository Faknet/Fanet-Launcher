<script>
  // Mod/proje detay ekrani: aciklama + surumler tablosu + kurulum.
  import { onMount, tick } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { marked } from 'marked';
  import DOMPurify from 'dompurify';
  import { t } from '../i18n/index.js';
  import { reducedMotion } from '../stores.js';
  import Icon from './Icon.svelte';

  export let mod; // arama sonucu
  export let kind = 'mod';
  export let onClose = () => {};
  export let onInstall = () => {}; // (mod, file?)

  const VPAGE = 20;

  let tab = 'desc';
  let dvTrack = null;
  let dvBtns = {};
  let dvPill = { left: 0, right: 0, ready: false, dir: 0 };

  function updateDvPill(id, animate = true) {
    const btn = dvBtns[id];
    if (!dvTrack || !btn) return;
    const left = btn.offsetLeft;
    const right = Math.max(0, dvTrack.clientWidth - (btn.offsetLeft + btn.offsetWidth));
    if (dvPill.ready && left === dvPill.left && right === dvPill.right) return;
    const dir = !animate || !dvPill.ready ? 0 : left > dvPill.left ? 1 : left < dvPill.left ? -1 : 0;
    dvPill = { left, right, ready: true, dir };
  }

  async function selectTab(id) {
    if (tab === id) return;
    tab = id;
    await tick();
    updateDvPill(id, true);
  }

  $: dvPillStyle = !dvPill.ready
    ? 'opacity:0;'
    : (() => {
        const fast = '180ms cubic-bezier(0.2, 0.8, 0.2, 1) 0ms';
        const slow = '280ms cubic-bezier(0.4, 0, 0.2, 1) 75ms';
        const tr = $reducedMotion || dvPill.dir === 0
          ? 'none'
          : dvPill.dir > 0
            ? `right ${fast}, left ${slow}`
            : `left ${fast}, right ${slow}`;
        return `left:${dvPill.left}px;right:${dvPill.right}px;transition:${tr};`;
      })();

  $: isLeftDir = sortDir === dirLabels[0];
  $: dirPillStyle = (() => {
    const fast = '180ms cubic-bezier(0.2, 0.8, 0.2, 1) 0ms';
    const slow = '280ms cubic-bezier(0.4, 0, 0.2, 1) 75ms';
    const tr = $reducedMotion
      ? 'none'
      : isLeftDir
        ? `left ${fast}, right ${slow}`
        : `right ${fast}, left ${slow}`;
    return isLeftDir
      ? `left:4px;right:calc(50% + 2px);transition:${tr};`
      : `left:calc(50% + 2px);right:4px;transition:${tr};`;
  })();
  let details = null;
  let versions = [];
  let versError = '';
  let loading = true;

  // Versions toolbar state
  let vq = '';
  let sortKey = 'date'; // 'date' | 'downloads' | 'version'
  let sortDir = 'desc'; // 'desc' | 'asc'
  let channelFilter = 'all'; // 'all' | 'release' | 'beta' | 'alpha'
  let gvFilter = 'all';
  let vPage = 0;

  // Open popovers
  let sortMenuOpen = false;
  let chanMenuOpen = false;
  let gvMenuOpen = false;
  let rowMenuId = null;
  let copiedId = null;

  function closeMenus() {
    sortMenuOpen = false;
    chanMenuOpen = false;
    gvMenuOpen = false;
    rowMenuId = null;
  }

  function esc(s) {
    return String(s ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');
  }

  function fmt(n) {
    if (n >= 1_000_000) return (n / 1_000_000).toFixed(2).replace(/\.?0+$/, '') + 'M';
    if (n >= 1_000) return (n / 1_000).toFixed(1).replace(/\.0$/, '') + 'K';
    return String(n ?? 0);
  }

  function shortDate(iso) {
    if (!iso) return '';
    const d = new Date(iso);
    if (isNaN(d)) return '';
    return d.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' });
  }

  function relDate(iso) {
    if (!iso) return '—';
    const d = new Date(iso);
    if (isNaN(d)) return '—';
    const diffSec = Math.max(0, Math.floor((Date.now() - d.getTime()) / 1000));
    const mins = Math.floor(diffSec / 60);
    if (mins < 60) return `${Math.max(1, mins)}m ago`;
    const hrs = Math.floor(mins / 60);
    if (hrs < 24) return `${hrs}h ago`;
    const days = Math.floor(hrs / 24);
    if (days < 30) return `${days}d ago`;
    const months = Math.floor(days / 30);
    if (months < 24) return `${months}mo ago`;
    return `${Math.floor(days / 365)}y ago`;
  }

  function chMeta(ch) {
    const c = (ch || 'release').toLowerCase();
    if (c === 'beta') return { letter: 'B', cls: 'bg-amber-500/20 text-amber-400' };
    if (c === 'alpha') return { letter: 'A', cls: 'bg-red-500/20 text-red-400' };
    return { letter: 'R', cls: 'bg-[#00ff88]/15 text-[#00ff88]' };
  }

  function projectPageUrl(v) {
    const slug = mod.slug || mod.id;
    if (mod.platform === 'modrinth') {
      const seg = kind === 'shader' ? 'shader' : kind === 'resourcepack' ? 'resourcepack' : kind === 'datapack' ? 'datapack' : kind === 'modpack' ? 'modpack' : 'mod';
      return v ? `https://modrinth.com/${seg}/${slug}/version/${v.vid}` : `https://modrinth.com/${seg}/${slug}`;
    }
    const seg = kind === 'shader' ? 'shaders' : kind === 'resourcepack' ? 'texture-packs' : kind === 'modpack' ? 'modpacks' : 'mc-mods';
    return v ? `https://www.curseforge.com/minecraft/${seg}/${slug}/files/${v.vid}` : `https://www.curseforge.com/minecraft/${seg}/${slug}`;
  }

  function onDescClick(e) {
    const a = e.target?.closest?.('a[href]');
    if (!a) return;
    const href = a.getAttribute('href') || '';
    e.preventDefault();
    if (/^https?:\/\//i.test(href)) {
      openUrl(href).catch(() => {});
    }
  }

  async function copyLink(v) {
    const url = projectPageUrl(v);
    try { await navigator.clipboard.writeText(url); } catch {}
    copiedId = v.vid;
    setTimeout(() => { if (copiedId === v.vid) copiedId = null; }, 1400);
    rowMenuId = null;
  }

  function openExt(v) {
    rowMenuId = null;
    openUrl(projectPageUrl(v)).catch(() => {});
  }

  function pickSort(key) {
    sortKey = key;
    if (key === 'version') sortDir = 'asc';
    else sortDir = 'desc';
    vPage = 0;
  }

  $: sortLabel = sortKey === 'date' ? 'Date published' : sortKey === 'downloads' ? 'Downloads' : 'Version number';
  $: dirLabels = sortKey === 'date'
    ? ['desc', 'Newest first', 'asc', 'Oldest first']
    : sortKey === 'downloads'
      ? ['desc', 'Highest first', 'asc', 'Lowest first']
      : ['asc', 'A-Z', 'desc', 'Z-A'];

  $: gameVersionOpts = (() => {
    const seen = new Set();
    const out = [];
    for (const v of versions) {
      for (const gv of v.game_versions ?? []) {
        if (!seen.has(gv)) { seen.add(gv); out.push(gv); }
      }
    }
    return out;
  })();

  $: filteredVersions = (() => {
    const q = vq.trim().toLowerCase();
    let list = versions.filter((v) => {
      if (channelFilter !== 'all' && (v.channel || 'release').toLowerCase() !== channelFilter) return false;
      if (gvFilter !== 'all' && !(v.game_versions ?? []).includes(gvFilter)) return false;
      if (q) {
        const hay = [v.name, v.file_name, ...(v.game_versions ?? []), ...(v.loaders ?? [])].join(' ').toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    });
    const mul = sortDir === 'asc' ? 1 : -1;
    list = [...list].sort((a, b) => {
      if (sortKey === 'downloads') return ((a.downloads ?? 0) - (b.downloads ?? 0)) * mul;
      if (sortKey === 'version') return a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' }) * mul;
      const ta = a.date ? Date.parse(a.date) || 0 : 0;
      const tb = b.date ? Date.parse(b.date) || 0 : 0;
      return (ta - tb) * mul;
    });
    return list;
  })();

  $: vPages = Math.max(1, Math.ceil(filteredVersions.length / VPAGE));
  $: if (vPage >= vPages) vPage = Math.max(0, vPages - 1);
  $: pagedVersions = filteredVersions.slice(vPage * VPAGE, (vPage + 1) * VPAGE);
  $: vPageList = (() => {
    const s = new Set([0, vPage - 1, vPage, vPage + 1, vPages - 1]);
    return [...s].filter((n) => n >= 0 && n < vPages).sort((a, b) => a - b);
  })();

  async function load() {
    loading = true;
    versError = '';
    try {
      details = await invoke('project_details', { platform: mod.platform, id: mod.id });
    } catch {
      details = {
        name: mod.name,
        icon_url: mod.icon_url,
        author: mod.author ?? null,
        summary: mod.description,
        body: mod.description,
        body_markdown: false,
        body_html: false,
        downloads: mod.downloads,
        likes: mod.likes ?? null,
        updated: mod.updated ?? null,
        categories: mod.categories ?? [],
        side: mod.side ?? ''
      };
    }
    try {
      versions = await invoke('project_versions', { platform: mod.platform, id: mod.id });
    } catch (e) {
      versions = [];
      versError = String(e);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    load();
    tick().then(() => updateDvPill(tab, false));
    const onResize = () => updateDvPill(tab, false);
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  });

  $: bodyHtml = details
    ? details.body_html
      ? DOMPurify.sanitize(details.body || '')
      : details.body_markdown
        ? DOMPurify.sanitize(marked.parse(details.body || ''))
        : `<p>${esc(details.body).replace(/\n/g, '<br>')}</p>`
    : '';
</script>

<svelte:window on:click={closeMenus} />

<div class="p-6">
  <button
    class="btn-press flex items-center gap-1 text-xs text-gray-500 hover:text-white mb-4"
    on:click={onClose}
  >
    <Icon name="chevL" size={14} /> {$t('create.back')}
  </button>
  <div class="anim-modal bg-[#141414] border border-[#2a2a2a] rounded-xl shadow-2xl">
    <div class="p-5 sm:p-6">
      <div class="flex gap-4">
        {#if details?.icon_url}
          <img src={details.icon_url} alt="" class="w-20 h-20 rounded-xl shrink-0 object-cover" />
        {:else}
          <div class="w-20 h-20 rounded-xl shrink-0 bg-[#2a2a2a] flex items-center justify-center text-gray-500">
            <Icon name="package" size={34} />
          </div>
        {/if}
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-2 min-w-0">
            <h3 class="text-white text-xl font-bold truncate">{details?.name ?? mod.name}</h3>
            <span class="text-[11px] font-bold px-2 py-0.5 rounded-md shrink-0 {mod.platform === 'curseforge' ? 'bg-orange-500/15 text-orange-400' : 'bg-[#00ff88]/15 text-[#00ff88]'}">
              {mod.platform === 'curseforge' ? 'CurseForge' : 'Modrinth'}
            </span>
          </div>
          <p class="text-xs text-gray-400 mt-1 line-clamp-2">{details?.summary ?? mod.description}</p>
          <div class="flex items-center gap-3 mt-2 text-xs text-gray-400 flex-wrap">
            <span class="flex items-center gap-1"><Icon name="download" size={12} /> {fmt(details?.downloads ?? mod.downloads)}</span>
            {#if details?.likes}<span>♡ {fmt(details.likes)}</span>{/if}
            {#if shortDate(details?.updated)}<span>{shortDate(details.updated)}</span>{/if}
            {#each details?.categories ?? [] as c}
              <span class="text-[10px] px-2 py-0.5 rounded-full bg-[#2a2a2a] text-gray-300">{c}</span>
            {/each}
          </div>
        </div>
        <div class="shrink-0 flex flex-col items-end gap-2">
          <button
            class="btn-press px-5 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 flex items-center gap-1.5"
            on:click={() => onInstall(mod, null)}
          >
            <Icon name="download" size={14} /> {$t('mods.install')}
          </button>
        </div>
      </div>
    </div>

    <div class="px-5 sm:px-6 pb-3">
      <div bind:this={dvTrack} class="relative flex gap-1 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-1 w-fit">
        <span
          class="pointer-events-none absolute top-1 bottom-1 rounded-lg bg-[#00ff88]/15"
          style={dvPillStyle}
        ></span>
        {#each [['desc', $t('mods.descTab')], ['versions', $t('mods.versionsTab')]] as [id, label]}
          <button
            bind:this={dvBtns[id]}
            class="relative z-10 px-4 py-1.5 rounded-lg text-sm font-semibold transition-colors duration-150 {tab === id ? 'text-[#00ff88]' : 'text-gray-400 hover:text-white hover:bg-white/5'}"
            on:click={() => selectTab(id)}
          >
            {label}
          </button>
        {/each}
      </div>
    </div>

    <div class="px-5 sm:px-6 pb-6">
      {#if loading}
        <p class="text-gray-500 text-sm py-8 text-center">{$t('picker.loading')}</p>
      {:else if tab === 'desc'}
        <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-5 mod-desc text-sm text-gray-300" on:click={onDescClick}>
          {@html bodyHtml}
        </div>
      {:else}
        {#if versError && versions.length === 0}
          <p class="text-gray-500 text-sm py-8 text-center">{versError}</p>
        {:else}
          <!-- Top search + sort + refresh -->
          <div class="flex items-center gap-2 mb-3 flex-wrap">
            <div class="relative flex-1 min-w-56">
              <span class="absolute left-3 top-1/2 -translate-y-1/2 text-gray-500 flex"><Icon name="search" size={15} /></span>
              <input
                class="w-full pl-9 pr-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-500"
                placeholder="Search {versions.length.toLocaleString()} versions…"
                bind:value={vq}
                on:input={() => (vPage = 0)}
              />
            </div>

            <!-- Sort dropdown -->
            <div class="relative" on:click|stopPropagation>
              <button
                class="btn-press px-3.5 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-sm font-semibold text-white hover:border-[#3a3a3a] flex items-center gap-2"
                on:click={() => { sortMenuOpen = !sortMenuOpen; chanMenuOpen = false; gvMenuOpen = false; rowMenuId = null; }}
              >
                <Icon name="clock" size={14} />
                <span>{sortLabel}</span>
                <span class="text-gray-500 text-xs">↕</span>
              </button>
              {#if sortMenuOpen}
                <div class="anim-modal absolute right-0 mt-2 w-60 bg-[#1c1c1c] border border-[#333] rounded-xl shadow-2xl z-30 p-1.5">
                  {#each [['date', 'Date published'], ['downloads', 'Downloads'], ['version', 'Version number']] as [k, lbl]}
                    <button
                      class="w-full flex items-center justify-between px-3 py-2 rounded-lg text-sm hover:bg-[#2a2a2a] {sortKey === k ? 'text-white font-semibold' : 'text-gray-300'}"
                      on:click={() => pickSort(k)}
                    >
                      <span>{lbl}</span>
                      {#if sortKey === k}<span class="text-[#00ff88]"><Icon name="check" size={14} /></span>{/if}
                    </button>
                  {/each}
                  <div class="border-t border-[#2a2a2a] my-1.5"></div>
                  <div class="relative grid grid-cols-2 gap-1 bg-[#141414] border border-[#2a2a2a] rounded-lg p-1">
                    <span
                      class="pointer-events-none absolute top-1 bottom-1 rounded-md bg-[#00ff88]/20"
                      style={dirPillStyle}
                    ></span>
                    <button
                      class="relative z-10 px-2 py-1.5 rounded-md text-xs font-semibold transition-colors duration-150 {sortDir === dirLabels[0] ? 'text-[#00ff88]' : 'text-gray-400 hover:text-white'}"
                      on:click={() => { sortDir = dirLabels[0]; vPage = 0; }}
                    >
                      {dirLabels[1]}
                    </button>
                    <button
                      class="relative z-10 px-2 py-1.5 rounded-md text-xs font-semibold transition-colors duration-150 {sortDir === dirLabels[2] ? 'text-[#00ff88]' : 'text-gray-400 hover:text-white'}"
                      on:click={() => { sortDir = dirLabels[2]; vPage = 0; }}
                    >
                      {dirLabels[3]}
                    </button>
                  </div>
                </div>
              {/if}
            </div>

            <button
              class="btn-press w-9 h-9 rounded-full bg-[#1a1a1a] border border-[#2a2a2a] text-gray-300 hover:text-white hover:border-[#3a3a3a] flex items-center justify-center shrink-0"
              on:click={load}
              title={$t('instance.refresh')}
              aria-label={$t('instance.refresh')}
            >
              <Icon name="refresh" size={15} />
            </button>
          </div>

          <!-- Filter pills + pagination -->
          <div class="flex items-center gap-2 mb-3 flex-wrap">
            <!-- Channel filter -->
            <div class="relative" on:click|stopPropagation>
              <button
                class="btn-press px-3 py-1.5 rounded-full border text-xs font-semibold flex items-center gap-1.5
                  {channelFilter !== 'all' ? 'border-[#00ff88]/50 bg-[#00ff88]/10 text-[#00ff88]' : 'border-[#2a2a2a] bg-[#1a1a1a] text-gray-300 hover:border-[#3a3a3a]'}"
                on:click={() => { chanMenuOpen = !chanMenuOpen; sortMenuOpen = false; gvMenuOpen = false; rowMenuId = null; }}
              >
                <span>{channelFilter === 'all' ? 'Channel' : channelFilter[0].toUpperCase() + channelFilter.slice(1)}</span>
                <Icon name="chevron" size={12} />
              </button>
              {#if chanMenuOpen}
                <div class="anim-modal absolute left-0 mt-1.5 w-36 bg-[#1c1c1c] border border-[#333] rounded-xl shadow-2xl z-30 p-1">
                  {#each [['all', 'All'], ['release', 'Release'], ['beta', 'Beta'], ['alpha', 'Alpha']] as [c, lbl]}
                    <button
                      class="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-xs hover:bg-[#2a2a2a] {channelFilter === c ? 'text-[#00ff88] font-semibold' : 'text-gray-300'}"
                      on:click={() => { channelFilter = c; vPage = 0; chanMenuOpen = false; }}
                    >
                      <span>{lbl}</span>
                      {#if channelFilter === c}<Icon name="check" size={12} />{/if}
                    </button>
                  {/each}
                </div>
              {/if}
            </div>

            <!-- Game version filter -->
            <div class="relative" on:click|stopPropagation>
              <button
                class="btn-press px-3 py-1.5 rounded-full border text-xs font-semibold flex items-center gap-1.5
                  {gvFilter !== 'all' ? 'border-[#00ff88]/50 bg-[#00ff88]/10 text-[#00ff88]' : 'border-[#2a2a2a] bg-[#1a1a1a] text-gray-300 hover:border-[#3a3a3a]'}"
                on:click={() => { gvMenuOpen = !gvMenuOpen; sortMenuOpen = false; chanMenuOpen = false; rowMenuId = null; }}
              >
                <span>{gvFilter === 'all' ? 'Game version' : gvFilter}</span>
                <Icon name="chevron" size={12} />
              </button>
              {#if gvMenuOpen}
                <div class="anim-modal absolute left-0 mt-1.5 w-44 max-h-60 overflow-y-auto bg-[#1c1c1c] border border-[#333] rounded-xl shadow-2xl z-30 p-1">
                  <button
                    class="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-xs hover:bg-[#2a2a2a] {gvFilter === 'all' ? 'text-[#00ff88] font-semibold' : 'text-gray-300'}"
                    on:click={() => { gvFilter = 'all'; vPage = 0; gvMenuOpen = false; }}
                  >
                    <span>All</span>
                    {#if gvFilter === 'all'}<Icon name="check" size={12} />{/if}
                  </button>
                  {#each gameVersionOpts as gv}
                    <button
                      class="w-full flex items-center justify-between px-2.5 py-1.5 rounded-lg text-xs hover:bg-[#2a2a2a] {gvFilter === gv ? 'text-[#00ff88] font-semibold' : 'text-gray-300'}"
                      on:click={() => { gvFilter = gv; vPage = 0; gvMenuOpen = false; }}
                    >
                      <span class="truncate">{gv}</span>
                      {#if gvFilter === gv}<Icon name="check" size={12} />{/if}
                    </button>
                  {/each}
                </div>
              {/if}
            </div>

            <div class="flex-1"></div>

            {#if vPages > 1}
              <div class="flex items-center gap-1">
                {#if vPage > 0}
                  <button
                    class="w-7 h-7 rounded-full text-gray-400 hover:text-white hover:bg-[#2a2a2a] flex items-center justify-center"
                    on:click={() => (vPage -= 1)}
                    aria-label="Prev"
                  >
                    <Icon name="chevL" size={14} />
                  </button>
                {/if}
                {#each vPageList as n, i}
                  {#if i > 0 && n - vPageList[i - 1] > 1}<span class="text-gray-600 text-xs px-0.5">…</span>{/if}
                  <button
                    class="min-w-7 h-7 px-1.5 rounded-full text-xs font-bold transition-colors
                      {n === vPage ? 'bg-[#00ff88]/20 text-[#00ff88]' : 'text-gray-400 hover:text-white'}"
                    on:click={() => (vPage = n)}
                  >
                    {n + 1}
                  </button>
                {/each}
                {#if vPage < vPages - 1}
                  <button
                    class="w-7 h-7 rounded-full text-gray-400 hover:text-white hover:bg-[#2a2a2a] flex items-center justify-center"
                    on:click={() => (vPage += 1)}
                    aria-label="Next"
                  >
                    <Icon name="chevR" size={14} />
                  </button>
                {/if}
              </div>
            {/if}
          </div>

          <!-- Versions table -->
          <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-visible">
            <div class="grid grid-cols-[2.25rem_minmax(0,1.5fr)_minmax(0,1.1fr)_minmax(0,0.9fr)_5.5rem_5.5rem_4.25rem] items-center gap-3 px-4 py-2.5 text-xs font-semibold text-gray-400 border-b border-[#262626] bg-[#161616] rounded-t-xl">
              <span></span>
              <span>Version</span>
              <span>Game version</span>
              <span>Platform</span>
              <span>Published</span>
              <span>Downloads</span>
              <span></span>
            </div>

            {#if pagedVersions.length === 0}
              <p class="text-gray-500 text-sm py-8 text-center">{$t('mods.empty')}</p>
            {:else}
              {#each pagedVersions as v (v.vid)}
                {@const cm = chMeta(v.channel)}
                {@const gvs = v.game_versions ?? []}
                {@const lds = v.loaders ?? []}
                <div class="grid grid-cols-[2.25rem_minmax(0,1.5fr)_minmax(0,1.1fr)_minmax(0,0.9fr)_5.5rem_5.5rem_4.25rem] items-center gap-3 px-4 py-3 border-b border-[#242424] last:border-0 hover:bg-[#1f1f1f]/60 transition-colors">
                  <span class="w-8 h-8 rounded-full text-xs font-bold flex items-center justify-center shrink-0 {cm.cls}">
                    {cm.letter}
                  </span>
                  <div class="min-w-0">
                    <div class="text-white text-sm font-semibold truncate" title={v.name}>{v.name}</div>
                  </div>
                  <div class="flex items-center gap-1 flex-wrap min-w-0">
                    {#each gvs.slice(0, 2) as gv}
                      <span class="text-[11px] px-2 py-0.5 rounded-full bg-[#2a2a2a] text-gray-300 font-medium truncate max-w-full">{gv}</span>
                    {/each}
                    {#if gvs.length > 2}
                      <span class="text-[11px] px-1.5 py-0.5 rounded-full bg-[#222] text-gray-500">+{gvs.length - 2}</span>
                    {/if}
                  </div>
                  <div class="flex items-center gap-1 flex-wrap min-w-0">
                    {#each lds.slice(0, 2) as ld}
                      <span class="text-[11px] px-2.5 py-0.5 rounded-full bg-[#2a2a2a] text-gray-300 font-medium capitalize truncate">{ld}</span>
                    {/each}
                  </div>
                  <span class="text-xs text-gray-400 whitespace-nowrap" title={shortDate(v.date)}>{relDate(v.date)}</span>
                  <span class="text-xs text-gray-300 font-medium whitespace-nowrap">{fmt(v.downloads)}</span>
                  <div class="flex items-center justify-end gap-1 relative" on:click|stopPropagation>
                    <button
                      class="btn-press w-7 h-7 rounded-lg text-[#00ff88] hover:bg-[#00ff88]/15 disabled:opacity-35 flex items-center justify-center"
                      disabled={!v.file_url}
                      on:click={() => v.file_url && onInstall(mod, { url: v.file_url, name: v.file_name })}
                      title={$t('mods.install')}
                      aria-label={$t('mods.install')}
                    >
                      <Icon name="download" size={15} />
                    </button>
                    <button
                      class="btn-press w-7 h-7 rounded-lg text-gray-400 hover:text-white hover:bg-[#2a2a2a] flex items-center justify-center text-base leading-none"
                      on:click={() => { rowMenuId = rowMenuId === v.vid ? null : v.vid; sortMenuOpen = false; chanMenuOpen = false; gvMenuOpen = false; }}
                      aria-label="More"
                    >
                      ⋮
                    </button>
                    {#if rowMenuId === v.vid}
                      <div class="anim-modal absolute right-0 top-8 w-44 bg-[#1c1c1c] border border-[#333] rounded-xl shadow-2xl z-30 p-1">
                        <button
                          class="w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-xs font-semibold text-[#00ff88] hover:bg-[#2a2a2a] disabled:opacity-40"
                          disabled={!v.file_url}
                          on:click={() => { rowMenuId = null; if (v.file_url) onInstall(mod, { url: v.file_url, name: v.file_name }); }}
                        >
                          <Icon name="download" size={14} /> Download
                        </button>
                        <button
                          class="w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-xs text-gray-200 hover:bg-[#2a2a2a]"
                          on:click={() => openExt(v)}
                        >
                          <Icon name="upload" size={14} /> Open in browser
                        </button>
                        <button
                          class="w-full flex items-center gap-2.5 px-3 py-2 rounded-lg text-xs text-gray-200 hover:bg-[#2a2a2a]"
                          on:click={() => copyLink(v)}
                        >
                          <Icon name="copy" size={14} /> {copiedId === v.vid ? 'Copied!' : 'Copy link'}
                        </button>
                      </div>
                    {/if}
                  </div>
                </div>
              {/each}
            {/if}
          </div>
        {/if}
      {/if}
    </div>
  </div>
</div>

<style>
  .mod-desc :global(h1), .mod-desc :global(h2), .mod-desc :global(h3) {
    color: #fff;
    font-weight: 700;
    margin: 0.8em 0 0.4em;
  }
  .mod-desc :global(h1) { font-size: 1.3em; }
  .mod-desc :global(h2) { font-size: 1.15em; }
  .mod-desc :global(p) { margin: 0.5em 0; line-height: 1.6; }
  .mod-desc :global(ul) { list-style: disc; padding-left: 1.4em; margin: 0.5em 0; }
  .mod-desc :global(a) { color: #4da3ff; }
  .mod-desc :global(code) { background: #2a2a2a; padding: 0.1em 0.35em; border-radius: 6px; font-size: 0.9em; }
  .mod-desc :global(pre) { background: #0a0a0a; padding: 0.8em; border-radius: 10px; overflow-x: auto; }
  .mod-desc :global(img) { max-width: 100%; border-radius: 10px; }
</style>
