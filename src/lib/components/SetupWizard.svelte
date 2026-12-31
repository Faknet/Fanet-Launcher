<script>
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { lang, langLabels, setLang, t } from '../i18n/index.js';
  import Icon from './Icon.svelte';
  import VersionPicker from './VersionPicker.svelte';
  import {
    profilesError, addProfile, loadProfiles, setupDone, theme, view, modSearchQuery, showToast, mapProfile, downloadInstance,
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

  onMount(() => {
    theme.set('system');
    let loc = (navigator.languages && navigator.languages[0]) || navigator.language || 'en';
    let unProg = null;
    (async () => {
      if (isTauri) {
        try {
          const osLoc = await invoke('system_locale');
          if (osLoc) loc = osLoc;
        } catch {}
        unProg = await listen('mrpack-progress', (e) => {
          const [done, total] = e.payload;
          packProgress = total > 0 ? `${done}/${total}` : '';
        });
      }
      setLang(mapLocale(loc));
    })();
    return () => { if (unProg) unProg(); };
  });

  const versions = ['1.21', '1.20.4', '1.20.1', '1.19.4', '1.18.2'];

  let step = 1; // 1: Welcome + Lang/Theme | 2: Account | 3: First Instance
  let step3Mode = 'menu'; // 'menu' | 'modpacks' | 'custom' | 'launcher'
  let offlineName = '';
  let name = '';
  let version = '1.21';
  let loader = 'vanilla';
  let busy = false;

  // Hazir modpack secimi (Modrinth)
  let packQuery = '';
  let packs = [];
  let packsLoading = false;
  let packErr = '';
  let installingPackId = '';
  let packProgress = '';

  // Dis launcher tarama / aktarim
  let scanning = false;
  let scanErr = '';
  let external = [];
  let launcherFilter = 'all';
  let selectedKeys = {};
  let importedKeys = {};
  let importBusy = false;
  let importDone = 0;
  let importTotal = 0;
  let fallbackVersion = '1.21.4';

  $: loaderOpts = [
    { v: 'vanilla', label: $t('loader.vanilla') },
    { v: 'fabric', label: $t('loader.fabric') },
    { v: 'forge', label: $t('loader.forge') }
  ];

  $: wideStep = step === 3 && (step3Mode === 'modpacks' || step3Mode === 'launcher');
  $: lockNav = busy || importBusy || !!installingPackId;

  function fmtDownloads(n) {
    if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
    if (n >= 1_000) return `${(n / 1_000).toFixed(1)}K`;
    return String(n || 0);
  }

  function extKey(p) {
    return `${p.launcher_id}::${p.game_dir}::${p.name}`;
  }

  $: detectedLaunchers = (() => {
    const map = new Map();
    for (const p of external) {
      map.set(p.launcher_id, { id: p.launcher_id, name: p.launcher, count: (map.get(p.launcher_id)?.count || 0) + 1 });
    }
    return [...map.values()];
  })();

  $: visibleExternal = launcherFilter === 'all'
    ? external
    : external.filter((p) => p.launcher_id === launcherFilter);

  $: selectedList = external.filter((p) => selectedKeys[extKey(p)] && !importedKeys[extKey(p)]);

  async function doMs() {
    await msLogin();
    if ($account && $account.type === 'microsoft') {
      step = 3;
      step3Mode = 'menu';
    }
  }

  function doOffline() {
    const clean = offlineName.trim();
    if (!clean) return;
    try { localStorage.setItem('fanet-name', clean); } catch {}
    mockLogin(clean);
    step = 3;
    step3Mode = 'menu';
  }

  function nextStep() {
    if (step === 2) {
      if ($account) {
        step = 3;
        step3Mode = 'menu';
      } else if (offlineName.trim()) {
        doOffline();
      }
      return;
    }
    if (step < 3) {
      step += 1;
      if (step === 3) step3Mode = 'menu';
    }
  }

  function jumpStep(n) {
    if (lockNav) return;
    if (n === 3 && !$account) return;
    step = n;
    if (n === 3) step3Mode = 'menu';
  }

  function goBackStep() {
    if (lockNav) return;
    if (step === 3 && step3Mode !== 'menu') {
      step3Mode = 'menu';
      packErr = '';
      scanErr = '';
      return;
    }
    if (step > 1) step -= 1;
  }

  function goMods() {
    modSearchQuery.set('');
    setupDone.set(true);
    view.set('mods');
  }

  async function finishCustom() {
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

  async function openModpacks() {
    step3Mode = 'modpacks';
    packErr = '';
    if (packs.length === 0) {
      await loadModpacks();
    }
  }

  async function loadModpacks() {
    if (!isTauri || packsLoading) return;
    packsLoading = true;
    packErr = '';
    try {
      const res = await invoke('search_mods', {
        query: packQuery.trim(),
        kind: 'modpack',
        sort: packQuery.trim() ? 'relevance' : 'downloads',
        page: 0,
        platform: 'modrinth'
      });
      packs = res?.items || [];
    } catch (e) {
      packErr = String(e);
      packs = [];
    } finally {
      packsLoading = false;
    }
  }

  async function installPack(pack) {
    if (!isTauri || installingPackId) return;
    installingPackId = pack.id;
    packProgress = '';
    packErr = '';
    try {
      const created = await invoke('install_modrinth_modpack', { projectId: pack.id });
      await loadProfiles();
      if (created) downloadInstance(mapProfile(created));
      showToast(`${created?.name || pack.name} — ${$t('create.packInstalledToast')}`, 'ok');
      setupDone.set(true);
    } catch (e) {
      packErr = `${pack.name}: ${e}`;
    } finally {
      installingPackId = '';
      packProgress = '';
    }
  }

  async function openLauncherImport() {
    step3Mode = 'launcher';
    launcherFilter = 'all';
    selectedKeys = {};
    importedKeys = {};
    scanErr = '';
    await scanLaunchers();
    if (isTauri) {
      invoke('list_minecraft_versions', { kind: 'release' })
        .then((list) => { if (list?.[0]?.id) fallbackVersion = list[0].id; })
        .catch(() => {});
    }
  }

  async function scanLaunchers() {
    if (!isTauri || scanning) return;
    scanning = true;
    scanErr = '';
    try {
      external = await invoke('scan_launchers');
    } catch (e) {
      scanErr = String(e);
      external = [];
    } finally {
      scanning = false;
    }
  }

  function togglePick(p) {
    const k = extKey(p);
    if (importedKeys[k] || importBusy) return;
    const next = { ...selectedKeys };
    if (next[k]) delete next[k];
    else next[k] = true;
    selectedKeys = next;
  }

  async function importSelected() {
    if (importBusy || selectedList.length === 0) return;
    importBusy = true;
    importDone = 0;
    importTotal = selectedList.length;
    scanErr = '';
    let okCount = 0;
    const createdList = [];
    try {
      for (const p of selectedList) {
        const k = extKey(p);
        try {
          const created = await invoke('import_launcher_profile', {
            req: {
              name: p.name,
              version: p.version || fallbackVersion,
              loader: p.loader,
              game_dir: p.game_dir,
              fallback_version: fallbackVersion
            }
          });
          if (created) createdList.push(mapProfile(created));
          importedKeys = { ...importedKeys, [k]: true };
          const nextSel = { ...selectedKeys };
          delete nextSel[k];
          selectedKeys = nextSel;
          okCount += 1;
        } catch (e) {
          scanErr = `${p.name}: ${e}`;
        }
        importDone += 1;
      }
      if (okCount > 0) {
        await loadProfiles();
        createdList.forEach((c) => downloadInstance(c));
        showToast(`${okCount} ${$t('create.importedToast')}`, 'ok');
      }
      if (!scanErr && okCount > 0) {
        importBusy = false;
        setupDone.set(true);
        return;
      }
    } finally {
      importBusy = false;
    }
  }
</script>

<div class="fixed inset-0 z-50 flex items-center justify-center p-4 anim-fade">
  <div class="absolute inset-0 bg-black/80 backdrop-blur-md"></div>
  <div
    class="anim-modal relative flex flex-col bg-[#111] border border-[#2a2a2a] rounded-2xl shadow-2xl overflow-hidden transition-[width,max-width] duration-200
      {wideStep ? 'w-[72vw] max-w-4xl h-[76vh] max-h-[84vh]' : 'w-full max-w-xl max-h-[90vh]'}"
  >
    <!-- Top progress bar -->
    <div class="relative flex items-center justify-center px-6 py-4 border-b border-[#222] shrink-0">
      <div class="flex items-center gap-1.5">
        {#each [1, 2, 3] as n}
          <button
            class="h-1.5 rounded-full transition-all duration-300 {step === n ? 'w-7 bg-[#00ff88]' : step > n ? 'w-3 bg-[#00ff88]/45' : 'w-3 bg-[#2a2a2a]'}"
            disabled={lockNav || (n === 3 && !$account)}
            on:click={() => jumpStep(n)}
            aria-label="Step {n}"
          ></button>
        {/each}
      </div>
      {#if step === 3}
        <button
          class="absolute right-6 text-xs text-gray-500 hover:text-white transition-colors disabled:opacity-40"
          disabled={lockNav}
          on:click={() => setupDone.set(true)}
        >
          {$t('setup.skip')}
        </button>
      {/if}
    </div>

    <div class="p-6 {wideStep ? 'flex-1 min-h-0 flex flex-col' : 'overflow-y-auto'}">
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

      {:else if step3Mode === 'menu'}
        <h2 class="text-xl font-bold text-white mb-1">{$t('create.title')}</h2>
        <p class="text-xs text-gray-400 mb-5">{$t('setup.desc')}</p>

        <div class="space-y-2.5">
          <button
            class="btn-press w-full flex items-center gap-3 px-4 py-3.5 bg-[#1a1a1a] border border-[#00ff88]/45 rounded-xl text-left hover:border-[#00ff88]"
            on:click={openModpacks}
          >
            <span class="w-10 h-10 rounded bg-[#00ff88]/15 text-[#00ff88] flex items-center justify-center shrink-0"><Icon name="layers" size={20} /></span>
            <span class="min-w-0 flex-1">
              <span class="flex items-center gap-2 flex-wrap">
                <span class="text-white text-sm font-bold">{$t('create.readyPacks')}</span>
                <span class="text-[10px] font-bold uppercase tracking-wide px-2 py-0.5 rounded-full bg-[#00ff88]/15 text-[#00ff88] border border-[#00ff88]/30">{$t('create.recommended')}</span>
              </span>
              <span class="block text-xs text-gray-500 mt-0.5">{$t('create.readyPacksDesc')}</span>
            </span>
          </button>

          <button
            class="btn-press w-full flex items-center gap-3 px-4 py-3.5 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-left hover:border-[#00ff88]"
            on:click={() => (step3Mode = 'custom')}
          >
            <span class="w-10 h-10 rounded bg-[#2a2a2a] text-gray-300 flex items-center justify-center shrink-0"><Icon name="package" size={20} /></span>
            <span>
              <span class="block text-white text-sm font-bold">{$t('create.custom')}</span>
              <span class="block text-xs text-gray-500 mt-0.5">{$t('create.customDesc')}</span>
            </span>
          </button>

          <button
            class="btn-press w-full flex items-center gap-3 px-4 py-3.5 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-left hover:border-[#00ff88]"
            on:click={goMods}
          >
            <span class="w-10 h-10 rounded bg-[#2a2a2a] text-gray-300 flex items-center justify-center shrink-0"><Icon name="search" size={20} /></span>
            <span>
              <span class="block text-white text-sm font-bold">{$t('create.fromMod')}</span>
              <span class="block text-xs text-gray-500 mt-0.5">{$t('create.fromModDesc')}</span>
            </span>
          </button>

          <button
            class="btn-press w-full flex items-center gap-3 px-4 py-3.5 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-left hover:border-[#00ff88]"
            on:click={openLauncherImport}
          >
            <span class="w-10 h-10 rounded bg-[#2a2a2a] text-gray-300 flex items-center justify-center shrink-0"><Icon name="download" size={20} /></span>
            <span>
              <span class="block text-white text-sm font-bold">{$t('create.fromLauncher')}</span>
              <span class="block text-xs text-gray-500 mt-0.5">{$t('create.fromLauncherDesc')}</span>
            </span>
          </button>
        </div>

      {:else if step3Mode === 'modpacks'}
        <div class="flex items-center gap-2 mb-3 shrink-0">
          <h2 class="text-lg font-bold text-white">{$t('create.readyPacks')}</h2>
          <span class="text-[10px] font-bold uppercase tracking-wide px-2 py-0.5 rounded-full bg-[#00ff88]/15 text-[#00ff88] border border-[#00ff88]/30">{$t('create.recommended')}</span>
        </div>

        <div class="flex gap-2 mb-3 shrink-0">
          <div class="relative flex-1">
            <span class="absolute left-3 top-1/2 -translate-y-1/2 text-gray-500 flex"><Icon name="search" size={14} /></span>
            <input
              class="w-full pl-9 pr-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
              placeholder={$t('create.packSearch')}
              bind:value={packQuery}
              on:keydown={(e) => e.key === 'Enter' && loadModpacks()}
              disabled={!!installingPackId}
            />
          </div>
          <button
            class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-xs font-semibold text-gray-300 hover:text-white hover:border-white disabled:opacity-40"
            disabled={packsLoading || !!installingPackId}
            on:click={loadModpacks}
          >
            {$t('library.search')}
          </button>
        </div>

        {#if packsLoading}
          <div class="flex-1 flex items-center justify-center text-sm text-gray-400">{$t('create.packsLoading')}</div>
        {:else if packs.length === 0}
          <div class="flex-1 flex items-center justify-center text-sm text-gray-500">{$t('create.packsEmpty')}</div>
        {:else}
          <div class="flex-1 min-h-0 overflow-y-auto grid grid-cols-1 md:grid-cols-2 gap-2.5 content-start pr-1.5 mb-3">
            {#each packs as pack (pack.id)}
              {@const activeInstall = installingPackId === pack.id}
              <div class="flex items-start gap-3 p-3.5 rounded-xl bg-[#1a1a1a] border {activeInstall ? 'border-[#00ff88]' : 'border-[#2a2a2a] hover:border-[#3a3a3a]'} transition-colors">
                {#if pack.icon_url}
                  <img src={pack.icon_url} alt={pack.name} class="w-12 h-12 rounded-xl object-cover shrink-0 bg-[#222]" />
                {:else}
                  <div class="w-12 h-12 rounded-xl bg-[#222] text-gray-400 flex items-center justify-center shrink-0">
                    <Icon name="layers" size={20} />
                  </div>
                {/if}
                <div class="min-w-0 flex-1">
                  <div class="text-white text-sm font-bold truncate">{pack.name}</div>
                  <p class="text-xs text-gray-400 line-clamp-2 mt-0.5">{pack.description}</p>
                  <div class="flex items-center justify-between gap-2 mt-2.5">
                    <span class="text-[11px] text-gray-500 truncate">{fmtDownloads(pack.downloads)}{#if pack.author}{' • '}{pack.author}{/if}</span>
                    <button
                      class="btn-press px-3 py-1 rounded-lg text-xs font-bold shrink-0
                        {activeInstall ? 'bg-[#00ff88]/20 text-[#00ff88] border border-[#00ff88]/40' : 'bg-[#00ff88] text-black hover:brightness-110'} disabled:opacity-40"
                      disabled={!!installingPackId}
                      on:click={() => installPack(pack)}
                    >
                      {#if activeInstall}
                        {$t('create.installingPack')}{packProgress ? ` ${packProgress}` : ''}
                      {:else}
                        {$t('create.installPack')}
                      {/if}
                    </button>
                  </div>
                </div>
              </div>
            {/each}
          </div>
        {/if}

        {#if packErr}<p class="text-red-400 text-xs mb-2 shrink-0">{packErr}</p>{/if}

      {:else if step3Mode === 'launcher'}
        <h2 class="text-lg font-bold text-white mb-3 shrink-0">{$t('create.fromLauncher')}</h2>

        {#if scanning}
          <div class="flex-1 flex items-center justify-center text-sm text-gray-400">{$t('create.scanning')}</div>
        {:else if external.length === 0}
          <div class="flex-1 flex flex-col items-center justify-center text-center">
            <div class="mx-auto w-12 h-12 rounded-xl bg-[#1a1a1a] border border-[#2a2a2a] text-gray-500 flex items-center justify-center mb-3">
              <Icon name="search" size={20} />
            </div>
            <p class="text-sm text-gray-300 font-semibold mb-1">{$t('create.noLaunchers')}</p>
            <p class="text-xs text-gray-500">Modrinth App, CurseForge, Prism Launcher, MultiMC, ATLauncher, Minecraft Launcher</p>
          </div>
        {:else}
          {#if detectedLaunchers.length > 1}
            <div class="flex flex-wrap gap-1.5 mb-3 shrink-0">
              <button
                class="px-3 py-1.5 rounded-lg text-xs font-semibold border {launcherFilter === 'all' ? 'bg-white text-black border-white' : 'text-gray-400 border-[#2a2a2a] hover:text-white'}"
                on:click={() => (launcherFilter = 'all')}
              >
                {$t('library.all')} ({external.length})
              </button>
              {#each detectedLaunchers as l}
                <button
                  class="px-3 py-1.5 rounded-lg text-xs font-semibold border {launcherFilter === l.id ? 'bg-white text-black border-white' : 'text-gray-400 border-[#2a2a2a] hover:text-white'}"
                  on:click={() => (launcherFilter = l.id)}
                >
                  {l.name} ({l.count})
                </button>
              {/each}
            </div>
          {/if}

          <div class="flex-1 min-h-0 overflow-y-auto grid grid-cols-1 md:grid-cols-2 gap-2.5 content-start pr-1.5 mb-3">
            {#each visibleExternal as p (extKey(p))}
              {@const k = extKey(p)}
              {@const picked = !!selectedKeys[k]}
              {@const done = !!importedKeys[k]}
              <button
                class="w-full flex items-center gap-3 px-4 py-3 rounded-xl border text-left transition-colors
                  {done ? 'bg-[#00ff88]/5 border-[#00ff88]/40 opacity-80' : picked ? 'bg-[#00ff88]/10 border-[#00ff88]' : 'bg-[#1a1a1a] border-[#2a2a2a] hover:border-[#3a3a3a]'}"
                on:click={() => togglePick(p)}
                disabled={importBusy || done}
              >
                <span class="w-5 h-5 rounded-md border flex items-center justify-center shrink-0
                  {done || picked ? 'bg-[#00ff88] border-[#00ff88] text-black' : 'border-[#3a3a3a] text-transparent'}">
                  <Icon name="check" size={12} />
                </span>
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2">
                    <span class="text-white text-sm font-bold truncate">{p.name}</span>
                    <span class="text-[10px] px-1.5 py-0.5 rounded bg-[#222] text-gray-400 shrink-0">{p.launcher}</span>
                  </div>
                  <div class="text-xs text-gray-400 mt-0.5 truncate">
                    {p.version || fallbackVersion}{' • '}{p.raw_loader !== p.loader ? `${p.raw_loader} → ${p.loader}` : p.loader}{#if p.mod_count > 0}{' • '}{p.mod_count} {$t('create.modsCount')}{/if}{#if p.world_count > 0}{' • '}{p.world_count} {$t('create.worldsCount')}{/if}
                  </div>
                </div>
                {#if done}
                  <span class="text-[11px] font-semibold text-[#00ff88] shrink-0">{$t('create.imported')}</span>
                {/if}
              </button>
            {/each}
          </div>
        {/if}

        {#if scanErr}<p class="text-red-400 text-xs mb-2 shrink-0">{scanErr}</p>{/if}

      {:else}
        <h2 class="text-xl font-bold text-white mb-1">{$t('create.custom')}</h2>
        <p class="text-xs text-gray-400 mb-5">{$t('create.customDesc')}</p>

        <label class="block text-xs font-bold uppercase tracking-wider text-gray-500 mb-1.5">{$t('profiles.name')}</label>
        <input
          class="w-full px-3.5 py-2.5 mb-4 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
          placeholder="Survival"
          bind:value={name}
          on:keydown={(e) => e.key === 'Enter' && finishCustom()}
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
      <div class="flex items-center gap-2 {wideStep ? 'pt-3 mt-1' : 'mt-6 pt-4'} border-t border-[#222] shrink-0">
        {#if step > 1}
          <button
            class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white flex items-center gap-1 disabled:opacity-40"
            disabled={lockNav}
            on:click={goBackStep}
          >
            <Icon name="chevL" size={14} /> {$t('srv.back')}
          </button>
        {/if}
        {#if step === 3 && step3Mode === 'launcher'}
          <button
            class="btn-press p-2 border border-[#2a2a2a] rounded-xl text-gray-400 hover:text-white hover:border-white disabled:opacity-40"
            disabled={scanning || importBusy}
            on:click={scanLaunchers}
            title={$t('instance.refresh')}
            aria-label={$t('instance.refresh')}
          >
            <Icon name="refresh" size={15} />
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
        {:else if step3Mode === 'custom'}
          <button
            class="btn-press px-6 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 disabled:opacity-50"
            disabled={busy}
            on:click={finishCustom}
          >
            {$t('setup.start')}
          </button>
        {:else if step3Mode === 'launcher' && external.length > 0}
          <button
            class="btn-press px-5 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 disabled:opacity-40 flex items-center gap-1.5"
            disabled={importBusy || selectedList.length === 0}
            on:click={importSelected}
          >
            <Icon name="download" size={15} />
            {#if importBusy}
              {$t('library.importing')} {importDone}/{importTotal}
            {:else}
              {$t('create.importBtn')}{#if selectedList.length > 0} ({selectedList.length}){/if}
            {/if}
          </button>
        {/if}
      </div>
    </div>
  </div>
</div>
