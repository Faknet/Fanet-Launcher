<script>
  import { onMount } from 'svelte';
  import { invoke, convertFileSrc } from '@tauri-apps/api/core';
  import { t } from '../i18n/index.js';
  import Icon from '../components/Icon.svelte';

  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  let shots = [];
  let dataDir = '';
  let query = '';
  let newest = true;
  let big = null;

  async function load() {
    if (!isTauri) return;
    try {
      if (!dataDir) dataDir = await invoke('get_data_dir');
      shots = await invoke('list_all_screenshots');
    } catch {
      shots = [];
    }
  }

  onMount(() => { load(); });

  $: q = query.trim().toLowerCase();
  $: filtered = (q
    ? shots.filter((s) => s.name.toLowerCase().includes(q) || s.profile.toLowerCase().includes(q))
    : shots
  ).slice().sort((a, b) => (newest ? b.date - a.date : a.date - b.date));

  // Ay gruplari: [{ key, title, items }] (sirali korunur)
  $: groups = (() => {
    const out = [];
    const at = {};
    for (const s of filtered) {
      const d = new Date(s.date * 1000);
      const key = `${d.getFullYear()}-${d.getMonth()}`;
      if (!at[key]) {
        at[key] = {
          key,
          title: d.toLocaleDateString(undefined, { month: 'long', year: 'numeric' }),
          items: []
        };
        out.push(at[key]);
      }
      at[key].items.push(s);
    }
    return out;
  })();

  function srcOf(s) {
    return convertFileSrc(`${dataDir}/instances/${s.profile_id}/screenshots/${s.name}`);
  }
</script>

<div class="p-6">
  <h2 class="text-xl font-bold text-white mb-4">{$t('nav.shots')}</h2>
  <div class="relative mb-3">
    <span class="absolute left-3 top-1/2 -translate-y-1/2 text-gray-500 flex"><Icon name="search" size={15} /></span>
    <input
      class="w-full pl-9 pr-3 py-2.5 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
      placeholder={$t('library.search')}
      bind:value={query}
    />
  </div>
  <div class="flex items-center gap-2 mb-5">
    <select
      class="px-3 py-1.5 bg-[#1a1a1a] border border-[#2a2a2a] rounded-lg text-white text-sm outline-none focus:border-[#00ff88]"
      bind:value={newest}
    >
      <option value={true}>{$t('shots.newest')}</option>
      <option value={false}>{$t('shots.oldest')}</option>
    </select>
    <span class="text-xs text-gray-500">{filtered.length} {$t('shots.count')}</span>
  </div>

  {#if filtered.length === 0}
    <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-10 text-center">
      <div class="mx-auto w-14 h-14 rounded bg-[#2a2a2a] text-gray-500 flex items-center justify-center mb-4">
        <Icon name="camera" size={26} />
      </div>
      <p class="text-gray-400 text-sm">{$t('shots.empty')}</p>
    </div>
  {:else}
    {#each groups as g}
      <div class="flex items-center gap-2 mt-6 mb-3 first:mt-0">
        <h3 class="text-white text-sm font-bold">{g.title}</h3>
        <span class="text-[11px] px-2 py-0.5 rounded-full bg-[#2a2a2a] text-gray-300 font-bold">{g.items.length}</span>
        <div class="flex-1 h-px bg-[#222]"></div>
      </div>
      <div class="grid grid-cols-2 md:grid-cols-3 2xl:grid-cols-4 gap-3">
        {#each g.items as s, i (s.profile_id + '/' + s.name)}
          <button
            class="anim-rise card-lift bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden hover:border-[#3a3a3a] text-left"
            style="--d: {Math.min(i, 11) * 30}ms"
            on:click={() => (big = s)}
            title={s.profile}
          >
            <img src={srcOf(s)} alt={s.name} class="w-full aspect-video object-cover" loading="lazy" />
            <div class="px-3 py-2">
              <div class="text-[11px] text-gray-400 font-mono truncate">{s.name}</div>
              <div class="text-[10px] text-gray-600 truncate">{s.profile}</div>
            </div>
          </button>
        {/each}
      </div>
    {/each}
  {/if}
</div>

{#if big}
  <div class="fixed inset-0 bg-black/85 backdrop-blur-sm flex items-center justify-center z-50 anim-fade p-6" on:click={() => (big = null)}>
    <img src={srcOf(big)} alt={big.name} class="anim-modal max-w-full max-h-full rounded-xl object-contain" on:click|stopPropagation />
  </div>
{/if}
