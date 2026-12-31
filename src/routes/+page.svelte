<script>
  import '../app.css';
  import Sidebar from '$lib/components/Sidebar.svelte';
  import TopBar from '$lib/components/TopBar.svelte';
  import Library from '$lib/views/Library.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import { view, loadProfiles, loadSettings, refreshAuth, settingsOpen, runningIds, mergeProfile, toast, showToast, setupDone, createOpen, serverFocus, serverCache, onDlProgress } from '$lib/stores.js';
  import { t } from '$lib/i18n/index.js';
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';

  // Agir gorunumler ve modallar (Three.js/skinview3d, marked/DOMPurify, Sunucu) yalnizca acilinca yuklenir
  const loaders = {
    instance: () => import('$lib/views/Instance.svelte'),
    mods: () => import('$lib/views/Mods.svelte'),
    skin: () => import('$lib/views/Skin.svelte'),
    shots: () => import('$lib/views/Screenshots.svelte'),
    server: () => import('$lib/views/Server.svelte'),
    settings: () => import('$lib/views/Settings.svelte'),
    create: () => import('$lib/components/CreateInstance.svelte'),
    setup: () => import('$lib/components/SetupWizard.svelte'),
    fallback: () => import('$lib/components/ComingSoon.svelte')
  };

  let loaded = {};
  const pending = {};

  function ensure(key) {
    if (loaded[key] || pending[key] || !loaders[key]) return;
    pending[key] = true;
    loaders[key]()
      .then((mod) => {
        loaded = { ...loaded, [key]: mod.default };
      })
      .catch(() => {
        delete pending[key];
      });
  }

  $: if ($view !== 'library') ensure(loaders[$view] ? $view : 'fallback');
  $: if ($settingsOpen) ensure('settings');
  $: if ($createOpen) ensure('create');
  $: if (!$setupDone) ensure('setup');

  onMount(() => {
    loadProfiles(); loadSettings(); refreshAuth();
    listen('dl-progress', (e) => onDlProgress(e.payload));
    // Oyun kapaninca: "calisiyor" durumunu kaldir, sureyi isle, bildirim goster
    listen('game-exit', (e) => {
      const d = e.payload;
      runningIds.update((r) => {
        const c = { ...r };
        delete c[d.profile_id];
        return c;
      });
      if (d.profile) mergeProfile(d.profile);
      const name = d.profile?.name ?? 'Oyun';
      let text = `${name} — ${$t('game.closed')}`;
      if (d.minutes > 0) text += ` (${d.minutes} dk)`;
      if (d.crash) text += `\n${$t(`crash.${d.crash}`)}`;
      showToast(text, d.crash ? 'crash' : 'ok');
    });
    // Sunucu baska sekmedeyken kapanirsa cache'deki running durumunu guncelle
    listen('server-exit', (e) => {
      const sid = e.payload;
      serverCache.update((c) => c.loaded ? { ...c, running: { ...c.running, [sid]: false } } : c);
    });
  });
</script>

<div class="flex flex-col h-screen bg-[#050505]">
  <TopBar />
  <div class="flex flex-1 min-h-0 {$serverFocus ? '' : 'gap-2 px-2 pb-2'}">
    {#if !$serverFocus}
      <Sidebar />
    {/if}
    <div class="relative z-0 flex-1 flex min-w-0 bg-[#0a0a0a] overflow-hidden {$serverFocus ? 'border-t border-[#222222]' : 'border border-[#222222] rounded-xl'}">
      <main class="flex-1 min-w-0 {$serverFocus ? 'flex flex-col overflow-hidden' : 'overflow-y-auto'}">
      {#if $view === 'library'}
        <Library />
      {:else if $view === 'instance'}
        {#if loaded.instance}<svelte:component this={loaded.instance} />{/if}
      {:else if $view === 'mods'}
        {#if loaded.mods}<svelte:component this={loaded.mods} />{/if}
      {:else if $view === 'skin'}
        {#if loaded.skin}<svelte:component this={loaded.skin} />{/if}
      {:else if $view === 'shots'}
        {#if loaded.shots}<svelte:component this={loaded.shots} />{/if}
      {:else if $view === 'server'}
        {#if loaded.server}<svelte:component this={loaded.server} />{/if}
      {:else}
        {#if loaded.fallback}<svelte:component this={loaded.fallback} />{/if}
      {/if}
      </main>
    </div>
  </div>
</div>

{#if $settingsOpen && loaded.settings}
  <svelte:component this={loaded.settings} />
{/if}

{#if $createOpen && loaded.create}
  <svelte:component this={loaded.create} />
{/if}

{#if !$setupDone && loaded.setup}
  <svelte:component this={loaded.setup} />
{/if}

<!-- Toast bildirimi (oyun kapandi / crash) -->
{#if $toast}
  <div
    class="fixed bottom-4 right-4 z-50 anim-modal max-w-sm px-4 py-3 rounded-xl border shadow-2xl
      {$toast.kind === 'crash' ? 'bg-[#1a1a1a] border-red-500/40' : 'bg-[#141414] border-[#2a2a2a]'}"
  >
    <div class="flex items-start gap-2.5">
      <span class="mt-0.5 shrink-0 {$toast.kind === 'crash' ? 'text-red-400' : 'text-[#00ff88]'}">
        <Icon name={$toast.kind === 'crash' ? 'alert' : 'check'} size={16} />
      </span>
      <div class="text-sm text-gray-200 whitespace-pre-line">{$toast.text}</div>
    </div>
  </div>
{/if}
