<script>
  import '../app.css';
  import Sidebar from '$lib/components/Sidebar.svelte';
  import TopBar from '$lib/components/TopBar.svelte';
  import AccountPanel from '$lib/components/AccountPanel.svelte';
  import Library from '$lib/views/Library.svelte';
  import Instance from '$lib/views/Instance.svelte';
  import Profiles from '$lib/views/Profiles.svelte';
  import Settings from '$lib/views/Settings.svelte';
  import ComingSoon from '$lib/components/ComingSoon.svelte';
  import SetupWizard from '$lib/components/SetupWizard.svelte';
  import CreateInstance from '$lib/components/CreateInstance.svelte';
  import Mods from '$lib/views/Mods.svelte';
  import Skin from '$lib/views/Skin.svelte';
  import Screenshots from '$lib/views/Screenshots.svelte';
  import Server from '$lib/views/Server.svelte';
  import Icon from '$lib/components/Icon.svelte';
  import { view, loadProfiles, loadSettings, loadJavas, refreshAuth, showNews, settingsOpen, runningIds, mergeProfile, toast, showToast, setupDone, createOpen, serverFocus } from '$lib/stores.js';
  import { t } from '$lib/i18n/index.js';
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';

  onMount(() => {
    loadProfiles(); loadSettings(); loadJavas(); refreshAuth();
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
  });
</script>

<div class="flex flex-col h-screen bg-[#050505]">
  <TopBar />
  <div class="flex flex-1 min-h-0 gap-2 px-2 pb-2">
    {#if !$serverFocus}
      <Sidebar />
    {/if}
    <div class="flex-1 flex min-w-0 bg-[#0a0a0a] border border-[#222222] rounded-xl overflow-hidden">
      <main class="flex-1 overflow-y-auto min-w-0">
      {#if $view === 'library'}
        <Library />
      {:else if $view === 'instance'}
        <Instance />
      {:else if $view === 'profiles'}
        <Profiles />
      {:else if $view === 'mods'}
        <Mods />
      {:else if $view === 'skin'}
        <Skin />
      {:else if $view === 'shots'}
        <Screenshots />
      {:else if $view === 'server'}
        <Server />
      {:else}
        <ComingSoon />
      {/if}
      </main>
      {#if $showNews}
        <AccountPanel />
      {/if}
    </div>
  </div>
</div>

{#if $settingsOpen}
  <Settings />
{/if}

{#if $createOpen}
  <CreateInstance />
{/if}

{#if !$setupDone}
  <SetupWizard />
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
