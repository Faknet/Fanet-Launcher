<script>
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { lang, langLabels, setLang, t } from '../i18n/index.js';
  import Icon from './Icon.svelte';
  import VersionPicker from './VersionPicker.svelte';
  import {
    profilesError, addProfile, setupDone, theme,
    account, authBusy, authError, msLogin, mockLogin, logout
  } from '../stores.js';

  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
  const langNames = { tr: 'Türkçe', en: 'English', de: 'Deutsch', es: 'Español' };

  function mapLocale(loc) {
    const l = String(loc || '').toLowerCase();
    if (l.startsWith('tr')) return 'tr';
    if (l.startsWith('de')) return 'de';
    if (l.startsWith('es')) return 'es';
    return 'en';
  }

  onMount(async () => {
    theme.set('system');
    let loc = (navigator.languages && navigator.languages[0]) || navigator.language || 'en';
    if (isTauri) {
      try {
        const osLoc = await invoke('system_locale');
        if (osLoc) loc = osLoc;
      } catch {}
    }
    setLang(mapLocale(loc));
  });
  const versions = ['1.21', '1.20.4', '1.20.1', '1.19.4', '1.18.2'];

  let step = 1; // 1: Welcome + Lang/Theme | 2: Account | 3: First Instance
  let offlineName = '';
  let name = '';
  let version = '1.21';
  let loader = 'vanilla';
  let busy = false;

  $: loaderOpts = [
    { v: 'vanilla', label: $t('loader.vanilla') },
    { v: 'fabric', label: $t('loader.fabric') },
    { v: 'forge', label: $t('loader.forge') }
  ];

  async function doMs() {
    await msLogin();
    if ($account && $account.type === 'microsoft') {
      step = 3;
    }
  }

  function doOffline() {
    const clean = offlineName.trim();
    if (!clean) return;
    try { localStorage.setItem('fanet-name', clean); } catch {}
    mockLogin(clean);
    step = 3;
  }

  function nextStep() {
    if (step === 2) {
      if ($account) {
        step = 3;
      } else if (offlineName.trim()) {
        doOffline();
      }
      return;
    }
    if (step < 3) step += 1;
  }

  function jumpStep(n) {
    if (n === 3 && !$account) return;
    step = n;
  }

  async function finish() {
    if (busy) return;
    busy = true;
    try {
      if (name.trim()) {
        await addProfile({ name: name.trim(), version, loader });
        if ($profilesError) return;
      }
      setupDone.set(true);
    } finally {
      busy = false;
    }
  }
</script>

<div class="fixed inset-0 z-50 flex items-center justify-center p-4 anim-fade">
  <div class="absolute inset-0 bg-black/80 backdrop-blur-md"></div>
  <div class="anim-modal relative w-full max-w-xl max-h-[90vh] overflow-y-auto bg-[#111] border border-[#2a2a2a] rounded-2xl shadow-2xl">
    <!-- Top progress bar -->
    <div class="flex items-center justify-between px-6 pt-5 pb-3 border-b border-[#222]">
      <div class="flex items-center gap-2.5">
        <img src="/logo.png" alt="Fanet" class="w-7 h-7 rounded-lg object-cover shrink-0" />
        <span class="text-white font-bold text-sm tracking-tight">Fanet Launcher</span>
      </div>
      <div class="flex items-center gap-1.5">
        {#each [1, 2, 3] as n}
          <button
            class="h-1.5 rounded-full transition-all duration-300 {step === n ? 'w-7 bg-[#00ff88]' : step > n ? 'w-3 bg-[#00ff88]/45' : 'w-3 bg-[#2a2a2a]'}"
            disabled={n === 3 && !$account}
            on:click={() => jumpStep(n)}
            aria-label="Step {n}"
          ></button>
        {/each}
      </div>
      {#if step === 3}
        <button
          class="text-xs text-gray-500 hover:text-white transition-colors"
          on:click={() => setupDone.set(true)}
        >
          {$t('setup.skip')}
        </button>
      {:else}
        <span class="w-8"></span>
      {/if}
    </div>

    <div class="p-6">
      {#if step === 1}
        <div class="flex items-center gap-4 mb-6">
          <img
            src="/logo.png"
            alt="Fanet"
            class="w-16 h-16 rounded-2xl object-cover shrink-0 shadow-[0_0_28px_rgba(0,255,136,0.2)]"
          />
          <div>
            <h2 class="text-2xl font-bold text-white tracking-tight">{$t('setup.title')}</h2>
            <p class="text-sm text-gray-400 mt-0.5">{$t('setup.desc')}</p>
          </div>
        </div>

        <!-- Language -->
        <div class="mb-5">
          <div class="text-xs font-bold uppercase tracking-wider text-gray-500 mb-2">{$t('settings.lang')}</div>
          <div class="grid grid-cols-4 gap-2">
            {#each Object.keys(langLabels) as l}
              <button
                class="btn-press px-3 py-2 rounded-xl border text-center transition-colors
                  {$lang === l ? 'border-[#00ff88] bg-[#00ff88]/10 text-white' : 'border-[#2a2a2a] bg-[#1a1a1a] text-gray-400 hover:border-[#3a3a3a] hover:text-white'}"
                on:click={() => setLang(l)}
              >
                <div class="text-xs font-bold {$lang === l ? 'text-[#00ff88]' : ''}">{langLabels[l]}</div>
                <div class="text-[11px] truncate opacity-80">{langNames[l]}</div>
              </button>
            {/each}
          </div>
        </div>

        <!-- Theme -->
        <div>
          <div class="text-xs font-bold uppercase tracking-wider text-gray-500 mb-2">{$t('settings.appearance')}</div>
          <div class="grid grid-cols-2 sm:grid-cols-4 gap-2.5">
            <button
              class="btn-press rounded-xl overflow-hidden border text-left transition-colors {$theme === 'dark' ? 'border-[#00ff88]' : 'border-[#2a2a2a] hover:border-[#3a3a3a]'}"
              on:click={() => theme.set('dark')}
            >
              <div data-theme-preview class="bg-[#1a1a1a] p-2.5">
                <div class="bg-[#0a0a0a] rounded-lg p-2 space-y-1.5">
                  <div class="h-1.5 rounded bg-gray-500/70"></div>
                  <div class="h-1.5 w-2/3 rounded bg-gray-500/40"></div>
                </div>
              </div>
              <div class="bg-[#141414] px-2.5 py-1.5 text-xs font-semibold truncate {$theme === 'dark' ? 'text-[#00ff88]' : 'text-gray-300'}">{$t('settings.dark')}</div>
            </button>

            <button
              class="btn-press rounded-xl overflow-hidden border text-left transition-colors {$theme === 'light' ? 'border-[#00ff88]' : 'border-[#2a2a2a] hover:border-[#3a3a3a]'}"
              on:click={() => theme.set('light')}
            >
              <div data-theme-preview class="bg-white p-2.5">
                <div class="bg-gray-100 rounded-lg p-2 space-y-1.5">
                  <div class="h-1.5 rounded bg-gray-800"></div>
                  <div class="h-1.5 w-2/3 rounded bg-gray-400"></div>
                </div>
              </div>
              <div class="bg-[#141414] px-2.5 py-1.5 text-xs font-semibold truncate {$theme === 'light' ? 'text-[#00ff88]' : 'text-gray-300'}">{$t('settings.light')}</div>
            </button>

            <button
              class="btn-press rounded-xl overflow-hidden border text-left transition-colors {$theme === 'oled' ? 'border-[#00ff88]' : 'border-[#2a2a2a] hover:border-[#3a3a3a]'}"
              on:click={() => theme.set('oled')}
            >
              <div data-theme-preview class="bg-black p-2.5">
                <div class="bg-[#0b0b0b] rounded-lg p-2 space-y-1.5">
                  <div class="h-1.5 rounded bg-gray-500/70"></div>
                  <div class="h-1.5 w-2/3 rounded bg-gray-500/40"></div>
                </div>
              </div>
              <div class="bg-[#141414] px-2.5 py-1.5 text-xs font-semibold truncate {$theme === 'oled' ? 'text-[#00ff88]' : 'text-gray-300'}">{$t('settings.oled')}</div>
            </button>

            <button
              class="btn-press rounded-xl overflow-hidden border text-left transition-colors {$theme === 'system' ? 'border-[#00ff88]' : 'border-[#2a2a2a] hover:border-[#3a3a3a]'}"
              on:click={() => theme.set('system')}
            >
              <div data-theme-preview class="grid grid-cols-2">
                <div class="bg-[#1a1a1a] p-2.5 pr-1">
                  <div class="bg-[#0a0a0a] rounded-l-lg p-2 space-y-1.5">
                    <div class="h-1.5 rounded bg-gray-500/70"></div>
                    <div class="h-1.5 w-2/3 rounded bg-gray-500/40"></div>
                  </div>
                </div>
                <div class="bg-white p-2.5 pl-1">
                  <div class="bg-gray-100 rounded-r-lg p-2 space-y-1.5">
                    <div class="h-1.5 rounded bg-gray-800"></div>
                    <div class="h-1.5 w-2/3 rounded bg-gray-400"></div>
                  </div>
                </div>
              </div>
              <div class="bg-[#141414] px-2.5 py-1.5 text-xs font-semibold truncate {$theme === 'system' ? 'text-[#00ff88]' : 'text-gray-300'}">{$t('settings.syncSystem')}</div>
            </button>
          </div>
        </div>

      {:else if step === 2}
        <h2 class="text-xl font-bold text-white mb-1">{$t('account.loginTitle')}</h2>
        <p class="text-xs text-gray-400 mb-5">{$t('account.msNote')}</p>

        {#if $account}
          <div class="bg-[#1a1a1a] border border-[#00ff88]/40 rounded-xl p-4 flex items-center gap-3 mb-4">
            <div class="relative w-11 h-11 rounded-xl bg-[#2a2a2a] text-gray-200 flex items-center justify-center shrink-0">
              <Icon name="user" size={22} />
              <span class="absolute -bottom-0.5 -right-0.5 w-3 h-3 rounded-full border-2 border-[#1a1a1a] {$account.type === 'microsoft' ? 'bg-[#00ff88]' : 'bg-gray-500'}"></span>
            </div>
            <div class="min-w-0 flex-1">
              <div class="text-white font-semibold truncate">{$account.name}</div>
              <div class="text-xs text-gray-500">{$account.type === 'microsoft' ? $t('panel.msAccount') : $t('panel.offlineAccount')}</div>
            </div>
            <button class="btn-press px-3 py-1.5 bg-[#2a2a2a] rounded-xl text-xs text-white hover:bg-[#333]" on:click={logout}>
              {$t('account.logout')}
            </button>
          </div>
        {:else}
          <button
            class="btn-press w-full px-4 py-2.5 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 disabled:opacity-50 mb-3"
            disabled={$authBusy}
            on:click={doMs}
          >
            {$authBusy ? $t('account.waitBrowser') : $t('account.loginMs')}
          </button>
          {#if $authError}
            <p class="text-red-400 text-xs mb-3 break-words">{$authError}</p>
          {/if}

          <div class="flex items-center gap-3 my-4">
            <div class="flex-1 h-px bg-[#222]"></div>
            <span class="text-xs text-gray-500">{$t('account.orOffline')}</span>
            <div class="flex-1 h-px bg-[#222]"></div>
          </div>

          <div class="flex gap-2">
            <input
              class="flex-1 px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
              placeholder={$t('account.playerName')}
              bind:value={offlineName}
              on:keydown={(e) => e.key === 'Enter' && doOffline()}
            />
            <button
              class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm font-semibold text-white hover:border-white disabled:opacity-40 shrink-0"
              disabled={!offlineName.trim()}
              on:click={doOffline}
            >
              {$t('account.offlineGo')}
            </button>
          </div>
        {/if}

      {:else}
        <h2 class="text-xl font-bold text-white mb-1">{$t('profiles.new')}</h2>
        <p class="text-xs text-gray-400 mb-5">{$t('setup.desc')}</p>

        <label class="block text-xs font-bold uppercase tracking-wider text-gray-500 mb-1.5">{$t('profiles.name')}</label>
        <input
          class="w-full px-3.5 py-2.5 mb-4 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
          placeholder="Survival"
          bind:value={name}
          on:keydown={(e) => e.key === 'Enter' && finish()}
        />

        <div class="text-xs font-bold uppercase tracking-wider text-gray-500 mb-1.5">{$t('profiles.loader')}</div>
        <div class="grid grid-cols-3 gap-2 mb-4">
          {#each loaderOpts as o}
            <button
              class="btn-press px-3 py-2.5 rounded-xl border text-sm font-semibold flex items-center justify-center gap-1.5 transition-colors
                {loader === o.v ? 'border-[#00ff88] text-[#00ff88] bg-[#00ff88]/10' : 'border-[#2a2a2a] bg-[#1a1a1a] text-gray-300 hover:border-white'}"
              on:click={() => (loader = o.v)}
            >
              {#if loader === o.v}<Icon name="check" size={14} />{/if}
              <span>{o.label}</span>
            </button>
          {/each}
        </div>

        <div class="text-xs font-bold uppercase tracking-wider text-gray-500 mb-1.5">{$t('profiles.version')}</div>
        <div class="mb-2">
          <VersionPicker value={version} onPick={(v) => (version = v)} fallback={versions} autoLatest />
        </div>

        {#if $profilesError}<p class="text-red-400 text-xs mt-3">{$profilesError}</p>{/if}
      {/if}

      <!-- Footer navigation -->
      <div class="flex items-center gap-2 mt-6 pt-4 border-t border-[#222]">
        {#if step > 1}
          <button
            class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white flex items-center gap-1"
            on:click={() => (step -= 1)}
          >
            <Icon name="chevL" size={14} /> {$t('srv.back')}
          </button>
        {/if}
        <div class="flex-1"></div>
        {#if step < 3}
          <button
            class="btn-press px-6 py-2 bg-white text-black rounded-xl text-sm font-bold hover:bg-[#00ff88] disabled:opacity-40 flex items-center gap-1"
            disabled={step === 2 && !$account && !offlineName.trim()}
            on:click={nextStep}
          >
            {$t('srv.next')} <Icon name="chevR" size={14} />
          </button>
        {:else}
          <button
            class="btn-press px-6 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 disabled:opacity-50"
            disabled={busy}
            on:click={finish}
          >
            {$t('setup.start')}
          </button>
        {/if}
      </div>
    </div>
  </div>
</div>
