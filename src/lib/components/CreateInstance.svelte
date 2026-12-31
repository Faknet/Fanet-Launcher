<script>
  // Ornek olusturma modali: ozel kurulum / moddan baslat / mrpack yukle / baska launcher'dan aktar.
  import { invoke } from '@tauri-apps/api/core';
  import { profilesError, addProfile, loadProfiles, createOpen, modSearchQuery, view, showToast, mapProfile, downloadInstance } from '../stores.js';
  import { t } from '../i18n/index.js';
  import Icon from './Icon.svelte';
  import VersionPicker from './VersionPicker.svelte';

  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
  const versions = ['1.21', '1.20.4', '1.20.1', '1.19.4', '1.18.2'];

  let step = 'menu'; // | 'custom' | 'launcher'
  let q = '';
  let name = '';
  let version = '1.21';
  let loader = 'vanilla';
  let busy = false;
  let importing = false;

  // Dis launcher tarama / aktarim durumu
  let scanning = false;
  let scanErr = '';
  let external = [];
  let launcherFilter = 'all';
  let selectedKeys = {}; // key -> true
  let importedKeys = {}; // key -> true
  let importBusy = false;
  let importDone = 0;
  let importTotal = 0;
  let fallbackVersion = '1.21.4';

  $: loaderOpts = [
    { v: 'vanilla', label: $t('loader.vanilla') },
    { v: 'fabric', label: $t('loader.fabric') },
    { v: 'forge', label: $t('loader.forge') }
  ];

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

  function close() {
    if (importBusy) return;
    createOpen.set(false);
    step = 'menu';
    q = '';
    scanErr = '';
    selectedKeys = {};
    importedKeys = {};
    launcherFilter = 'all';
  }

  function goMods() {
    modSearchQuery.set(q.trim());
    close();
    view.set('mods');
  }

  async function create() {
    if (busy || !name.trim()) return;
    busy = true;
    try {
      await addProfile({ name: name.trim(), version, loader });
      if ($profilesError) return;
      close();
    } finally {
      busy = false;
    }
  }

  async function upload() {
    if (importing) return;
    importing = true;
    try {
      const created = await invoke('import_mrpack');
      await loadProfiles();
      if (created) downloadInstance(mapProfile(created));
      close();
    } catch (e) {
      if (String(e) !== 'iptal') showToast(String(e), 'crash');
    } finally {
      importing = false;
    }
  }

  async function openLauncherImport() {
    step = 'launcher';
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
        close();
        return;
      }
    } finally {
      importBusy = false;
    }
  }
</script>

<div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade p-4" on:click={close}>
  <div
    class="anim-modal bg-[#141414] border border-[#2a2a2a] rounded-xl flex flex-col shadow-2xl overflow-hidden
      {step === 'launcher' ? 'w-[72vw] max-w-5xl h-[76vh] max-h-[84vh]' : 'w-[30rem] max-w-[94vw] max-h-[86vh]'}"
    on:click|stopPropagation
  >
    <div class="flex items-center justify-between px-6 py-4 border-b border-[#2a2a2a] shrink-0">
      <h3 class="text-white font-bold text-lg">{step === 'launcher' ? $t('create.fromLauncher') : $t('create.title')}</h3>
      <button class="btn-press w-8 h-8 rounded-full bg-[#0a0a0a] text-gray-400 hover:text-white flex items-center justify-center disabled:opacity-40" disabled={importBusy} on:click={close} aria-label="Close">
        <Icon name="x" size={14} />
      </button>
    </div>
    <div class="px-6 py-5 {step === 'launcher' ? 'flex-1 min-h-0 flex flex-col' : 'overflow-y-auto'}">
      {#if step === 'menu'}
        <div class="relative mb-4">
          <span class="absolute left-3 top-1/2 -translate-y-1/2 text-gray-500 flex"><Icon name="search" size={15} /></span>
          <input
            class="w-full pl-9 pr-3 py-2.5 bg-[#1a1a1a] border border-[#00ff88]/60 rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
            placeholder={$t('mods.search')}
            bind:value={q}
            on:keydown={(e) => e.key === 'Enter' && goMods()}
          />
        </div>
        <div class="space-y-2.5">
          <button
            class="btn-press w-full flex items-center gap-3 px-4 py-3.5 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-left hover:border-[#00ff88]"
            on:click={() => (step = 'custom')}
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
            class="btn-press w-full flex items-center gap-3 px-4 py-3.5 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-left hover:border-[#00ff88] disabled:opacity-50"
            disabled={importing}
            on:click={upload}
          >
            <span class="w-10 h-10 rounded bg-[#2a2a2a] text-gray-300 flex items-center justify-center shrink-0"><Icon name="upload" size={20} /></span>
            <span>
              <span class="block text-white text-sm font-bold">{$t('create.upload')}</span>
              <span class="block text-xs text-gray-500 mt-0.5">{$t('create.uploadDesc')}</span>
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
      {:else if step === 'launcher'}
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

          <div class="flex-1 min-h-0 overflow-y-auto grid grid-cols-1 md:grid-cols-2 gap-2.5 content-start pr-1.5 mb-4">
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

        {#if scanErr}<p class="text-red-400 text-xs mb-3 shrink-0">{scanErr}</p>{/if}

        <div class="flex items-center justify-between gap-2 pt-3 border-t border-[#222] shrink-0">
          <div class="flex items-center gap-2">
            <button
              class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white flex items-center gap-1 disabled:opacity-40"
              disabled={importBusy}
              on:click={() => (step = 'menu')}
            >
              <Icon name="chevL" size={14} /> {$t('create.back')}
            </button>
            <button
              class="btn-press p-2 border border-[#2a2a2a] rounded-xl text-gray-400 hover:text-white hover:border-white disabled:opacity-40"
              disabled={scanning || importBusy}
              on:click={scanLaunchers}
              title={$t('instance.refresh')}
              aria-label={$t('instance.refresh')}
            >
              <Icon name="refresh" size={15} />
            </button>
          </div>
          {#if external.length > 0}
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
      {:else}
        <label class="block text-white text-sm font-bold mb-2">{$t('profiles.name')}</label>
        <input
          class="w-full px-3 py-2 mb-4 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]"
          bind:value={name}
        />
        <h3 class="text-white text-sm font-bold mb-2">{$t('profiles.loader')}</h3>
        <div class="flex gap-2 flex-wrap mb-4">
          {#each loaderOpts as o}
            <button
              class="btn-press px-4 py-2 rounded-xl border text-sm font-semibold flex items-center gap-1.5
                {loader === o.v ? 'border-[#00ff88] text-[#00ff88] bg-[#00ff88]/10' : 'border-[#2a2a2a] text-gray-300 hover:border-white'}"
              on:click={() => (loader = o.v)}
            >
              {#if loader === o.v}<Icon name="check" size={14} />{/if} {o.label}
            </button>
          {/each}
        </div>
        <h3 class="text-white text-sm font-bold mb-2">{$t('profiles.version')}</h3>
        <div class="mb-5">
          <VersionPicker value={version} onPick={(v) => (version = v)} fallback={versions} autoLatest />
        </div>
        {#if $profilesError}<p class="text-red-400 text-sm mb-3">{$profilesError}</p>{/if}
        <div class="flex justify-end gap-2">
          <button
            class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white flex items-center gap-1"
            on:click={() => (step = 'menu')}
          >
            <Icon name="chevL" size={14} /> {$t('create.back')}
          </button>
          <button
            class="btn-press px-5 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 disabled:opacity-50 flex items-center gap-1.5"
            disabled={busy}
            on:click={create}
          >
            <Icon name="plus" size={15} /> {$t('profiles.create')}
          </button>
        </div>
      {/if}
    </div>
  </div>
</div>
