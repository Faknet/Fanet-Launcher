<script>
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { getVersion } from '@tauri-apps/api/app';
  import { lang, langLabels, setLang, t } from '../i18n/index.js';
  import Icon from '../components/Icon.svelte';
  import {
    settings, javas, settingsError, loadSettings, loadJavas, saveSettings,
    account, logout, loginOpen, theme, reducedMotion, confirmDelete, settingsOpen, settingsSection, showSnapshots
  } from '../stores.js';

  const langNames = { tr: 'Türkçe', en: 'English (US)', de: 'Deutsch', es: 'Español' };

  function onKey(e) {
    if (e.key === 'Escape') settingsOpen.set(false);
  }

  $: section = $settingsSection;
  let appVersion = '0.1.4';
  let dataDir = '%APPDATA%/fanet';
  let savedTick = false;
  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  // Taslak kopya: Kaydet'e basmadan store kirlenmesin
  let draft = { min_ram_mb: 1024, max_ram_mb: 4096, jvm_args: '', java_path: '', close_on_launch: false, client_id: '', cf_api_key: '' };

  const groups = [
    {
      title: 'settings.display',
      items: [
        { id: 'appearance', icon: 'palette', key: 'settings.appearance' },
        { id: 'features', icon: 'bulb', key: 'settings.features' },
        { id: 'behavior', icon: 'sliders', key: 'settings.behaviorT' },
        { id: 'language', icon: 'globe', key: 'settings.lang', badge: 'Beta' }
      ]
    },
    {
      title: 'settings.accountGroup',
      items: [
        { id: 'profile', icon: 'user', key: 'settings.profile' },
        { id: 'social', icon: 'users', key: 'settings.social' },
        { id: 'privacy', icon: 'lock', key: 'settings.privacy' }
      ]
    },
    {
      title: 'settings.instancesGroup',
      items: [
        { id: 'synced', icon: 'refresh', key: 'settings.synced' },
        { id: 'java', icon: 'coffee', key: 'settings.javaTitle' },
        { id: 'resource', icon: 'database', key: 'settings.resource' }
      ]
    }
  ];

  onMount(async () => {
    await loadSettings();
    draft = { ...$settings };
    await loadJavas();
    if (!isTauri) return;
    getVersion().then((v) => { if (v) appVersion = v; }).catch(() => {});
    try {
      dataDir = await invoke('get_data_dir');
    } catch {}
  });

  async function save() {
    // Basit clamp: negatif/devasa degerleri backend'e gondermeden toparla
    draft.min_ram_mb = Math.min(32768, Math.max(512, Number(draft.min_ram_mb) || 512));
    draft.max_ram_mb = Math.min(32768, Math.max(512, Number(draft.max_ram_mb) || 512));
    await saveSettings(draft);
    if (!$settingsError) {
      draft = { ...$settings };
      savedTick = true;
      setTimeout(() => (savedTick = false), 1500);
    }
  }
</script>

<svelte:window on:keydown={onKey} />

<div class="fixed inset-0 z-50 flex items-center justify-center p-4 sm:p-8 anim-fade">
  <div class="absolute inset-0 bg-black/70 backdrop-blur-sm" on:click={() => settingsOpen.set(false)}></div>
  <div class="anim-modal relative w-full max-w-4xl h-[84vh] bg-[#111] border border-[#2a2a2a] rounded-xl flex flex-col overflow-hidden shadow-2xl">
    <header class="flex items-center justify-between px-6 py-4 border-b border-[#2a2a2a] shrink-0">
      <h2 class="text-lg font-bold text-white">{$t('settings.title')}</h2>
      <button
        class="btn-press w-9 h-9 rounded-full bg-[#1a1a1a] text-gray-400 hover:text-white flex items-center justify-center"
        on:click={() => settingsOpen.set(false)}
        aria-label="Close"
      >
        <Icon name="x" size={16} />
      </button>
    </header>
    <div class="flex flex-1 min-h-0">
  <!-- Sol gezgin -->
  <nav class="w-60 shrink-0 border-r border-[#2a2a2a] p-4 space-y-5 overflow-y-auto">
    {#each groups as g}
      <div>
        <div class="text-[11px] font-bold tracking-wider text-gray-500 px-3 mb-1.5">{$t(g.title)}</div>
        <div class="space-y-0.5">
          {#each g.items as it}
            <button
              class="nav-item w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-sm font-medium
                {section === it.id ? 'bg-[#00ff88]/15 text-[#00ff88]' : 'text-gray-400 hover:text-white hover:bg-[#1f1f1f]'}"
              on:click={() => settingsSection.set(it.id)}
            >
              <span class="w-6 flex justify-center shrink-0"><Icon name={it.icon} size={17} /></span>
              <span class="truncate">{$t(it.key)}</span>
              {#if it.badge}
                <span class="ml-auto shrink-0 text-[10px] px-1.5 py-0.5 rounded-full bg-[#00ff88]/15 text-[#00ff88] font-bold">{it.badge}</span>
              {/if}
            </button>
          {/each}
        </div>
      </div>
    {/each}
    <div class="px-3 pt-2 text-[11px] text-gray-600 leading-relaxed">
      Fanet Launcher {appVersion}<br />Windows x64
    </div>
  </nav>

  <!-- Sag icerik -->
  <div class="flex-1 p-6 overflow-y-auto min-w-0 max-w-2xl">

    {#if section === 'appearance'}
      <h2 class="text-xl font-bold text-white">{$t('settings.appearance')}</h2>
      <p class="text-sm text-gray-400 mt-1 mb-5">{$t('settings.themeDesc')}</p>
      <div class="grid grid-cols-2 gap-4 mb-6">
        <!-- Dark -->
        <button
          class="rounded-xl overflow-hidden border text-left transition-colors {$theme === 'dark' ? 'border-[#00ff88]' : 'border-[#2a2a2a] hover:border-[#3a3a3a]'}"
          on:click={() => theme.set('dark')}
        >
          <div data-theme-preview class="bg-[#1a1a1a] p-4">
            <div class="bg-[#0a0a0a] rounded-xl p-3 flex items-center gap-3">
              <div class="w-8 h-8 rounded bg-[#2a2a2a] shrink-0"></div>
              <div class="flex-1 space-y-2">
                <div class="h-2 rounded bg-gray-500/70"></div>
                <div class="h-2 w-2/3 rounded bg-gray-500/50"></div>
              </div>
            </div>
          </div>
          <div class="bg-[#141414] px-4 py-2.5 text-sm font-semibold {$theme === 'dark' ? 'text-[#00ff88]' : 'text-gray-300'} flex items-center">
            <span class="mr-2 w-3.5 h-3.5 rounded-full border-2 {$theme === 'dark' ? 'border-[#00ff88] bg-[#00ff88]/40' : 'border-gray-600'}"></span>{$t('settings.dark')}
          </div>
        </button>
        <!-- Light -->
        <button
          class="rounded-xl overflow-hidden border text-left transition-colors {$theme === 'light' ? 'border-[#00ff88]' : 'border-[#2a2a2a] hover:border-[#3a3a3a]'}"
          on:click={() => theme.set('light')}
        >
          <div data-theme-preview class="bg-white p-4">
            <div class="bg-gray-100 rounded-xl p-3 flex items-center gap-3">
              <div class="w-8 h-8 rounded bg-white border border-gray-200 shrink-0"></div>
              <div class="flex-1 space-y-2">
                <div class="h-2 rounded bg-gray-800"></div>
                <div class="h-2 w-2/3 rounded bg-gray-500"></div>
              </div>
            </div>
          </div>
          <div class="bg-[#141414] px-4 py-2.5 text-sm font-semibold {$theme === 'light' ? 'text-[#00ff88]' : 'text-gray-300'} flex items-center">
            <span class="mr-2 w-3.5 h-3.5 rounded-full border-2 {$theme === 'light' ? 'border-[#00ff88] bg-[#00ff88]/40' : 'border-gray-600'}"></span>{$t('settings.light')}
          </div>
        </button>
        <!-- OLED -->
        <button
          class="rounded-xl overflow-hidden border text-left transition-colors {$theme === 'oled' ? 'border-[#00ff88]' : 'border-[#2a2a2a] hover:border-[#3a3a3a]'}"
          on:click={() => theme.set('oled')}
        >
          <div data-theme-preview class="bg-black p-4">
            <div class="bg-[#0b0b0b] rounded-xl p-3 flex items-center gap-3 border border-black">
              <div class="w-8 h-8 rounded bg-[#111] shrink-0"></div>
              <div class="flex-1 space-y-2">
                <div class="h-2 rounded bg-gray-500/70"></div>
                <div class="h-2 w-2/3 rounded bg-gray-500/50"></div>
              </div>
            </div>
          </div>
          <div class="bg-[#141414] px-4 py-2.5 text-sm font-semibold {$theme === 'oled' ? 'text-[#00ff88]' : 'text-gray-300'} flex items-center">
            <span class="mr-2 w-3.5 h-3.5 rounded-full border-2 {$theme === 'oled' ? 'border-[#00ff88] bg-[#00ff88]/40' : 'border-gray-600'}"></span>{$t('settings.oled')}
          </div>
        </button>
        <!-- Sync with system -->
        <button
          class="rounded-xl overflow-hidden border text-left transition-colors {$theme === 'system' ? 'border-[#00ff88]' : 'border-[#2a2a2a] hover:border-[#3a3a3a]'}"
          on:click={() => theme.set('system')}
        >
          <div data-theme-preview class="grid grid-cols-2">
            <div class="bg-[#1a1a1a] p-4 pr-1.5">
              <div class="bg-[#0a0a0a] rounded-l-xl p-3 pr-1 flex items-center gap-2">
                <div class="w-7 h-7 rounded bg-[#2a2a2a] shrink-0"></div>
                <div class="flex-1 space-y-2">
                  <div class="h-2 rounded bg-gray-500/70"></div>
                  <div class="h-2 w-2/3 rounded bg-gray-500/50"></div>
                </div>
              </div>
            </div>
            <div class="bg-white p-4 pl-1.5">
              <div class="bg-gray-100 rounded-r-xl p-3 pl-2 space-y-2 h-full flex flex-col justify-center">
                <div class="h-2 rounded bg-gray-800"></div>
                <div class="h-2 w-2/3 rounded bg-gray-500"></div>
              </div>
            </div>
          </div>
          <div class="bg-[#141414] px-4 py-2.5 text-sm font-semibold {$theme === 'system' ? 'text-[#00ff88]' : 'text-gray-300'} flex items-center">
            <span class="mr-2 w-3.5 h-3.5 rounded-full border-2 {$theme === 'system' ? 'border-[#00ff88] bg-[#00ff88]/40' : 'border-gray-600'}"></span>{$t('settings.syncSystem')}
          </div>
        </button>
      </div>
      <div class="space-y-4">
        <div class="flex items-center justify-between gap-4">
          <div>
            <div class="text-white text-sm font-bold">{$t('settings.reducedMotion')}</div>
            <p class="text-xs text-gray-500 mt-0.5">{$t('settings.reducedMotionDesc')}</p>
          </div>
          <button
            class="w-11 h-6 rounded-full shrink-0 transition-colors {$reducedMotion ? 'bg-[#00ff88]' : 'bg-[#2a2a2a]'}"
            on:click={() => reducedMotion.set(!$reducedMotion)}
            aria-label={$t('settings.reducedMotion')}
          >
            <span class="toggle-knob block w-5 h-5 m-0.5 rounded-full bg-white {$reducedMotion ? 'translate-x-5' : ''}"></span>
          </button>
        </div>
        <div class="flex items-center justify-between gap-4 opacity-50">
          <div>
            <div class="text-white text-sm font-bold">{$t('settings.syncThemeTitle')}</div>
            <p class="text-xs text-gray-500 mt-0.5">{$t('settings.syncThemeDesc')}</p>
          </div>
          <button disabled class="w-11 h-6 rounded-full bg-[#2a2a2a] shrink-0 cursor-not-allowed" title={$t('settings.soon')}>
            <span class="block w-5 h-5 m-0.5 rounded-full bg-gray-500"></span>
          </button>
        </div>
      </div>

    {:else if section === 'features'}
      <h2 class="text-xl font-bold text-white">{$t('settings.features')}</h2>
      <p class="text-sm text-gray-400 mt-1 mb-5">{$t('settings.featuresDesc')}</p>
      <div class="space-y-4">
        <div class="flex items-center justify-between gap-4 opacity-50">
          <div>
            <div class="text-white text-sm font-bold">{$t('settings.autoUpdate')}</div>
            <p class="text-xs text-gray-500 mt-0.5">{$t('settings.autoUpdateDesc')}</p>
          </div>
          <button disabled class="w-11 h-6 rounded-full bg-[#2a2a2a] shrink-0 cursor-not-allowed" title={$t('settings.soon')}>
            <span class="block w-5 h-5 m-0.5 rounded-full bg-gray-500"></span>
          </button>
        </div>
        <div class="flex items-center justify-between gap-4">
          <div>
            <div class="text-white text-sm font-bold">{$t('settings.snapshots')}</div>
            <p class="text-xs text-gray-500 mt-0.5">{$t('settings.snapshotsDesc')}</p>
          </div>
          <button
            class="w-11 h-6 rounded-full shrink-0 transition-colors {$showSnapshots ? 'bg-[#00ff88]' : 'bg-[#2a2a2a]'}"
            on:click={() => showSnapshots.set(!$showSnapshots)}
            aria-label={$t('settings.snapshots')}
          >
            <span class="toggle-knob block w-5 h-5 m-0.5 rounded-full bg-white {$showSnapshots ? 'translate-x-5' : ''}"></span>
          </button>
        </div>
      </div>

    {:else if section === 'behavior'}
      <h2 class="text-xl font-bold text-white">{$t('settings.behaviorT')}</h2>
      <p class="text-sm text-gray-400 mt-1 mb-5">{$t('settings.behaviorDesc')}</p>
      <div class="space-y-4">
        <div class="flex items-center justify-between gap-4">
          <div>
            <div class="text-white text-sm font-bold">{$t('settings.closeOnLaunch')}</div>
            <p class="text-xs text-gray-500 mt-0.5">{$t('settings.closeOnLaunchDesc')}</p>
          </div>
          <button
            class="w-11 h-6 rounded-full shrink-0 transition-colors {draft.close_on_launch ? 'bg-[#00ff88]' : 'bg-[#2a2a2a]'}"
            on:click={() => (draft.close_on_launch = !draft.close_on_launch)}
            aria-label={$t('settings.closeOnLaunch')}
          >
            <span class="toggle-knob block w-5 h-5 m-0.5 rounded-full bg-white {draft.close_on_launch ? 'translate-x-5' : ''}"></span>
          </button>
        </div>
        <div class="flex items-center justify-between gap-4">
          <div>
            <div class="text-white text-sm font-bold">{$t('settings.confirmDeleteT')}</div>
            <p class="text-xs text-gray-500 mt-0.5">{$t('settings.confirmDeleteDesc')}</p>
          </div>
          <button
            class="w-11 h-6 rounded-full shrink-0 transition-colors {$confirmDelete ? 'bg-[#00ff88]' : 'bg-[#2a2a2a]'}"
            on:click={() => confirmDelete.set(!$confirmDelete)}
            aria-label={$t('settings.confirmDeleteT')}
          >
            <span class="toggle-knob block w-5 h-5 m-0.5 rounded-full bg-white {$confirmDelete ? 'translate-x-5' : ''}"></span>
          </button>
        </div>
        <button class="px-4 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88] btn-press" on:click={save}>
          {$t('settings.save')}
        </button>
        {#if savedTick}<span class="ml-3 text-sm text-[#00ff88]">{$t('settings.saved')}</span>{/if}
        {#if $settingsError}<p class="text-red-400 text-sm mt-3">{$settingsError}</p>{/if}
      </div>

    {:else if section === 'language'}
      <h2 class="text-xl font-bold text-white">{$t('settings.languageT')}</h2>
      <div class="flex gap-3 bg-[#3a2408] border border-[#8a5a16] rounded-xl p-4 mt-3 mb-5">
        <span class="text-amber-400 shrink-0 mt-0.5"><Icon name="alert" size={20} /></span>
        <p class="text-sm text-amber-100/90 leading-relaxed">{$t('settings.langWarn')}</p>
      </div>
      <p class="text-sm text-gray-400 mt-1 mb-4">{$t('settings.langDesc')}</p>
      <div class="space-y-1.5">
        {#each Object.keys(langLabels) as l}
          <button
            class="btn-press w-full flex items-center gap-3 px-4 py-3 rounded-xl border text-left
              {$lang === l ? 'border-[#00ff88] bg-[#00ff88]/10' : 'border-transparent hover:bg-[#1a1a1a]'}"
            on:click={() => setLang(l)}
          >
            <span class="text-[11px] font-bold px-2 py-1 rounded-md bg-[#2a2a2a] text-gray-300 shrink-0">{langLabels[l]}</span>
            <span class="text-sm font-semibold {$lang === l ? 'text-white' : 'text-gray-300'}">{langNames[l]}</span>
            {#if $lang === l}
              <span class="ml-auto w-6 h-6 rounded-full bg-[#00ff88] text-black flex items-center justify-center shrink-0"><Icon name="check" size={14} /></span>
            {:else}
              <span class="ml-auto w-6 h-6 rounded-full border border-[#3a3a3a] shrink-0"></span>
            {/if}
          </button>
        {/each}
      </div>

    {:else if section === 'profile'}
      <h2 class="text-xl font-bold text-white">{$t('settings.profile')}</h2>
      <p class="text-sm text-gray-400 mt-1 mb-5">{$t('settings.profileDesc')}</p>
      {#if $account}
        <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-4 flex items-center gap-3 mb-5">
          <div class="relative w-12 h-12 rounded-xl bg-[#2a2a2a] text-gray-300 flex items-center justify-center shrink-0">
            <Icon name="user" size={24} />
            <span class="absolute -bottom-0.5 -right-0.5 w-3.5 h-3.5 rounded-full border-2 border-[#1a1a1a] {$account.type === 'microsoft' ? 'bg-[#00ff88]' : 'bg-gray-500'}"></span>
          </div>
          <div class="min-w-0 flex-1">
            <div class="text-white font-semibold truncate">{$account.name}</div>
            <div class="text-xs text-gray-500">{$account.type === 'microsoft' ? $t('panel.msAccount') : $t('panel.offlineAccount')}</div>
          </div>
          <button class="px-3 py-1.5 bg-[#2a2a2a] rounded-xl text-xs text-white hover:bg-[#333]" on:click={logout}>
            {$t('account.logout')}
          </button>
        </div>
      {:else}
        <button
          class="px-4 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88] btn-press mb-5"
          on:click={() => loginOpen.set(true)}
        >
          {$t('account.loginMs')}
        </button>
      {/if}

    {:else if section === 'social'}
      <h2 class="text-xl font-bold text-white">{$t('settings.social')}</h2>
      <p class="text-sm text-gray-400 mt-1 mb-5">{$t('settings.socialDesc')}</p>
      <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-8 text-center">
        <div class="mx-auto w-14 h-14 rounded-xl bg-[#2a2a2a] text-gray-500 flex items-center justify-center mb-4">
          <Icon name="users" size={26} />
        </div>
        <p class="text-gray-400 text-sm">{$t('settings.socialSoon')}</p>
      </div>

    {:else if section === 'privacy'}
      <h2 class="text-xl font-bold text-white">{$t('settings.privacy')}</h2>
      <p class="text-sm text-gray-400 mt-1 mb-5">{$t('settings.privacyDesc')}</p>
      <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-5">
        <div class="flex items-center justify-between gap-4 opacity-50">
          <div>
            <div class="text-white text-sm font-bold">{$t('settings.telemetry')}</div>
            <p class="text-xs text-gray-500 mt-0.5">{$t('settings.telemetryDesc')}</p>
          </div>
          <button disabled class="w-11 h-6 rounded-full bg-[#2a2a2a] shrink-0 cursor-not-allowed" title={$t('settings.soon')}>
            <span class="block w-5 h-5 m-0.5 rounded-full bg-gray-500"></span>
          </button>
        </div>
        <p class="text-xs text-gray-500 mt-4 leading-relaxed">{$t('settings.privacyNote')}</p>
      </div>

    {:else if section === 'synced'}
      <h2 class="text-xl font-bold text-white">{$t('settings.synced')}</h2>
      <p class="text-sm text-gray-400 mt-1 mb-5">{$t('settings.syncedDesc')}</p>
      <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-8 text-center">
        <div class="mx-auto w-14 h-14 rounded-xl bg-[#2a2a2a] text-gray-500 flex items-center justify-center mb-4">
          <Icon name="refresh" size={26} />
        </div>
        <p class="text-gray-400 text-sm">{$t('settings.syncedSoon')}</p>
      </div>

    {:else if section === 'java'}
      <h2 class="text-xl font-bold text-white">{$t('settings.javaTitle')}</h2>
      <p class="text-sm text-gray-400 mt-1 mb-5">{$t('settings.javaDesc')}</p>
      {#if $javas.length === 0}
        <p class="text-yellow-400/90 text-sm mb-4">{$t('settings.javaNone')}</p>
      {:else}
        <div class="space-y-1.5 mb-4">
          {#each $javas as j}
            <button
              class="btn-press w-full text-left px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-xs text-gray-300 font-mono break-all hover:border-[#00ff88] flex items-center gap-2"
              title={$t('settings.useJava')}
              on:click={() => { draft.java_path = j.path; save(); }}
            >
              <span class="text-gray-500 shrink-0"><Icon name="coffee" size={14} /></span>
              <span class="min-w-0">{j.version} (Java {j.major}) — {j.path}</span>
            </button>
          {/each}
        </div>
      {/if}
      <label class="block text-sm text-gray-400 mb-1">{$t('settings.javaPath')}</label>
      <input
        class="w-full px-3 py-2 mb-4 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm font-mono outline-none focus:border-[#00ff88]"
        bind:value={draft.java_path} />
      <button class="px-4 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88] btn-press" on:click={save}>
        {$t('settings.save')}
      </button>
      {#if savedTick}<span class="ml-3 text-sm text-[#00ff88]">{$t('settings.saved')}</span>{/if}
      {#if $settingsError}<p class="text-red-400 text-sm mt-3">{$settingsError}</p>{/if}

    {:else if section === 'resource'}
      <h2 class="text-xl font-bold text-white">{$t('settings.resource')}</h2>
      <p class="text-sm text-gray-400 mt-1 mb-5">{$t('settings.resourceDesc')}</p>
      <label class="block text-sm text-gray-400 mb-1">{$t('settings.dataDir')}</label>
      <div class="px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-sm text-gray-300 font-mono break-all mb-5">
        {dataDir}
      </div>
      <label class="block text-sm text-gray-400 mb-1">{$t('settings.ram')}</label>
      <div class="grid grid-cols-2 gap-3 mb-4">
        <div>
          <span class="block text-xs text-gray-500 mb-1">{$t('settings.minRam')}</span>
          <input type="number" min="512" max="32768" step="256"
            class="w-full px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]"
            bind:value={draft.min_ram_mb} />
        </div>
        <div>
          <span class="block text-xs text-gray-500 mb-1">{$t('settings.maxRam')}</span>
          <input type="number" min="512" max="32768" step="256"
            class="w-full px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]"
            bind:value={draft.max_ram_mb} />
        </div>
      </div>
      <label class="block text-sm text-gray-400 mb-1">{$t('settings.jvmArgs')}</label>
      <input
        class="w-full px-3 py-2 mb-4 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]"
        placeholder="-XX:+UseG1GC"
        bind:value={draft.jvm_args} />
      <button class="px-4 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88] btn-press" on:click={save}>
        {$t('settings.save')}
      </button>
      {#if savedTick}<span class="ml-3 text-sm text-[#00ff88]">{$t('settings.saved')}</span>{/if}
      {#if $settingsError}<p class="text-red-400 text-sm mt-3">{$settingsError}</p>{/if}
    {/if}
    </div>
  </div>
</div>
</div>
