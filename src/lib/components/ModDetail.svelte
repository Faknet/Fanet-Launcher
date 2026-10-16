<script>
  // Mod/proje detay ekrani: aciklama (markdown) + surumler + kurulum.
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { marked } from 'marked';
  import DOMPurify from 'dompurify';
  import { t } from '../i18n/index.js';
  import Icon from './Icon.svelte';

  export let mod; // arama sonucu
  export let onClose = () => {};
  export let onInstall = () => {}; // (mod, file?)

  let tab = 'desc';
  let details = null;
  let versions = [];
  let versError = '';
  let loading = true;

  function esc(s) {
    return String(s ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');
  }

  function fmt(n) {
    if (n >= 1_000_000) return (n / 1_000_000).toFixed(1) + 'M';
    if (n >= 1_000) return (n / 1_000).toFixed(1) + 'K';
    return String(n);
  }

  function shortDate(iso) {
    if (!iso) return '';
    const d = new Date(iso);
    if (isNaN(d)) return '';
    return d.toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' });
  }

  async function load() {
    loading = true;
    try {
      details = await invoke('project_details', { platform: mod.platform, id: mod.id });
    } catch {
      // CF / hatali durumda arama sonucu verisiyle devam
      details = {
        name: mod.name,
        icon_url: mod.icon_url,
        author: mod.author ?? null,
        summary: mod.description,
        body: mod.description,
        body_markdown: false,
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

  onMount(() => { load(); });

  $: bodyHtml = details
    ? details.body_markdown
      ? DOMPurify.sanitize(marked.parse(details.body || ''))
      : `<p>${esc(details.body).replace(/\n/g, '<br>')}</p>`
    : '';
</script>

<div class="p-6">
  <button
    class="btn-press flex items-center gap-1 text-xs text-gray-500 hover:text-white mb-4"
    on:click={onClose}
  >
    <Icon name="chevL" size={14} /> {$t('create.back')}
  </button>
  <div class="anim-modal bg-[#141414] border border-[#2a2a2a] rounded-xl max-w-3xl shadow-2xl">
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
          <h3 class="text-white text-xl font-bold truncate">{details?.name ?? mod.name}</h3>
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
    <div class="px-5 sm:px-6 pb-2">
      <div class="flex gap-1 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-1 w-fit">
        {#each [['desc', $t('mods.descTab')], ['versions', $t('mods.versionsTab')]] as [id, label]}
          <button
            class="px-4 py-1.5 rounded-lg text-sm font-semibold {tab === id ? 'bg-[#00ff88]/15 text-[#00ff88]' : 'text-gray-400 hover:text-white'}"
            on:click={() => (tab = id)}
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
        <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-5 mod-desc text-sm text-gray-300">
          {@html bodyHtml}
        </div>
      {:else}
        {#if versError && versions.length === 0}
          <p class="text-gray-500 text-sm py-8 text-center">{versError}</p>
        {:else}
          <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden">
            {#each versions as v}
              <div class="flex items-center gap-3 px-4 py-2.5 border-b border-[#222] last:border-0">
                <div class="min-w-0 flex-1">
                  <div class="text-white text-sm font-semibold truncate">{v.name}</div>
                  <div class="text-[11px] text-gray-500 truncate">{(v.game_versions ?? []).slice(0, 4).join(', ')}{#if v.loaders?.length} • {v.loaders.join(', ')}{/if}</div>
                </div>
                {#if shortDate(v.date)}<span class="text-[11px] text-gray-500 shrink-0">{shortDate(v.date)}</span>{/if}
                <button
                  class="btn-press px-3 py-1.5 bg-white text-black rounded-lg text-xs font-bold hover:bg-[#00ff88] shrink-0"
                  on:click={() => onInstall(mod, { url: v.file_url, name: v.file_name })}
                >
                  {$t('mods.install')}
                </button>
              </div>
            {/each}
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
