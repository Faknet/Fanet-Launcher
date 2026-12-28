<script>
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { profiles, profilesError, removeProfile, account, launchProfile, settings, confirmDelete, openInstance, runningIds, createOpen } from '../stores.js';
  import Icon from '../components/Icon.svelte';
  import ProfileSettings from '../components/ProfileSettings.svelte';
  import OfflineName from '../components/OfflineName.svelte';
  import { t } from '../i18n/index.js';

  let settingsId = null;
  let importing = false;
  let importProgress = '';
  let exportingId = null;
  let deleteId = null;
  let playId = null;
  let nameOpen = null;
  let offlineName = '';
  let launchMsg = '';
  let launching = false;
  let installingLoader = false;
  let dlState = {}; // version -> { phase, done, total }
  let installed = {}; // version -> true/false
  let query = '';
  let loaderFilter = 'all';
  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  const tiles = [
    'linear-gradient(135deg,#38bdf8,#1d4ed8)',
    'linear-gradient(135deg,#fbbf24,#ea580c)',
    'linear-gradient(135deg,#4ade80,#047857)',
    'linear-gradient(135deg,#e879f9,#7e22a8)',
    'linear-gradient(135deg,#fb7185,#b91c1c)',
    'linear-gradient(135deg,#a3e635,#15803d)',
    'linear-gradient(135deg,#22d3ee,#0e7490)',
    'linear-gradient(135deg,#f472b6,#9d174d)'
  ];

  function tileFor(id) {
    let h = 0;
    const s = String(id || '?');
    for (const c of s) h = (h * 31 + c.charCodeAt(0)) >>> 0;
    return tiles[h % tiles.length];
  }

  $: filtered = ($profiles || []).filter((p) => {
    const q = query.trim().toLowerCase();
    if (q && !p.name.toLowerCase().includes(q)) return false;
    if (loaderFilter !== 'all' && p.loader !== loaderFilter) return false;
    return true;
  });

  onMount(async () => {
    if (!isTauri) return;
    const un1 = await listen('dl-progress', (e) => {
      const { version, phase, done, total } = e.payload;
      dlState = { ...dlState, [version]: { phase, done, total } };
      if (phase === 'done') installed = { ...installed, [version]: true };
    });
    const un2 = await listen('mrpack-progress', (e) => {
      const [done, total] = e.payload;
      importProgress = `${done}/${total}`;
    });
    return () => { un1(); un2(); };
  });

  async function importPack() {
    if (!isTauri || importing) return;
    importing = true;
    importProgress = '';
    try {
      await invoke('import_mrpack');
    } catch (e) {
      if (String(e) !== 'iptal') alert(String(e));
    } finally {
      importing = false;
      importProgress = '';
    }
  }

  async function exportPack(p) {
    if (!isTauri || exportingId) return;
    exportingId = p.id;
    try {
      const name = await invoke('export_mrpack', { profileId: p.id });
      alert(`${$t('library.exported')} ${name}`);
    } catch (e) {
      if (String(e) !== 'iptal') alert(String(e));
    } finally {
      exportingId = null;
      importProgress = '';
    }
  }

  async function refreshStatus(p) {
    if (!isTauri) return;
    try {
      const st = await invoke('install_status', { version: p.version });
      installed = { ...installed, [p.version]: st.installed };
    } catch {}
  }

  $: if ($profiles) {
    $profiles.forEach((p) => {
      if (!(p.version in installed) && isTauri) refreshStatus(p);
    });
  }

  function fmtPlay(mins) {
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return h > 0 ? `${h} sa ${m} dk` : `${m} dk`;
  }

  async function del(id) {
    if ($confirmDelete) {
      deleteId = id;
      return;
    }
    await removeProfile(id);
  }

  async function confirmDel() {
    const id = deleteId;
    deleteId = null;
    if (id) await removeProfile(id);
  }

  async function play(p) {
    launchMsg = '';
    if (!$account) {
      // Microsoft girişi yoksa isim sor; korsan (offline) sunucular böyle girilir
      offlineName = localStorage.getItem('fanet-name') || '';
      nameOpen = p.id;
      return;
    }
    await doLaunch(p, $account.name);
  }

  function confirmName(name) {
    const id = nameOpen;
    nameOpen = null;
    if (!id || !name) return;
    localStorage.setItem('fanet-name', name);
    const p = ($profiles || []).find((x) => x.id === id);
    if (!p) return;
    playId = p.id;
    doLaunch(p, name);
  }

  async function doLaunch(p, username) {
    if (!installed[p.version]) {
      // Kurulum yoksa once indir
      await download(p);
      if (!installed[p.version]) return;
    }
    launching = true;
    installingLoader = false;
    try {
      // Fabric/Forge kurulmadiysa once yukleyiciyi kur (bir kez)
      if (p.loader !== 'vanilla' && !p.loader_version) {
        installingLoader = true;
        const updated = await invoke('install_loader', { profileId: p.id });
        profiles.update((list) =>
          list.map((x) => (x.id === updated.id ? { ...x, loader_version: updated.loader_version ?? null } : x))
        );
        p = { ...p, loader_version: updated.loader_version ?? null };
        installingLoader = false;
      }
      const res = await launchProfile(p, username);
      playId = p.id;
      launchMsg = `pid ${res.pid} — ${res.log_file}`;
      // Davranis ayari: oyun acilinca launcher'i kapat
      if (isTauri && $settings.close_on_launch) {
        try {
          const { getCurrentWindow } = await import('@tauri-apps/api/window');
          await getCurrentWindow().close();
        } catch {}
      }
    } catch (e) {
      playId = p.id;
      launchMsg = String(e);
    } finally {
      launching = false;
    }
  }

  async function download(p) {
    if (!isTauri) return;
    try {
      // Tam listede arama yapan komut: eski take(100) kesintisine takilmaz
      const entry = await invoke('resolve_version', { version: p.version });
      dlState = { ...dlState, [p.version]: { phase: 'client', done: 0, total: 1 } };
      await invoke('download_minecraft', { version: p.version, manifestUrl: entry.url });
      installed = { ...installed, [p.version]: true };
    } catch (e) {
      playId = p.id;
      launchMsg = String(e);
    }
  }

  function dlText(v) {
    const s = dlState[v];
    if (!s) return '';
    if (s.phase === 'done') return '✓';
    return `${s.phase} ${s.done}/${s.total}`;
  }
</script>

<div class="p-6">
  <div class="flex items-center gap-3 mb-4 flex-wrap">
    <div class="relative flex-1 min-w-52">
      <span class="absolute left-3 top-1/2 -translate-y-1/2 text-gray-500 flex"><Icon name="search" size={15} /></span>
      <input
        class="w-full pl-9 pr-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
        placeholder={$t('library.search')}
        bind:value={query}
      />
    </div>
    <button
      class="btn-press px-4 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 shrink-0 flex items-center gap-1.5"
      on:click={() => createOpen.set(true)}
    >
      <Icon name="plus" size={15} /> {$t('library.newInstance')}
    </button>
    <button
      class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm font-semibold text-gray-300 hover:text-white hover:border-[#3a3a3a] shrink-0 flex items-center gap-1.5 disabled:opacity-50"
      disabled={importing}
      on:click={importPack}
      title=".mrpack (Modrinth paketi)"
    >
      <Icon name="package" size={15} />
      {#if importing}{$t('library.importing')} {importProgress}{:else}{$t('library.import')}{/if}
    </button>
  </div>

  <div class="flex gap-2 mb-5">
    {#each ['all', 'vanilla', 'fabric', 'forge'] as f}
      <button
        class="px-3 py-1.5 rounded text-xs font-semibold border
          {loaderFilter === f ? 'bg-white text-black border-white' : 'text-gray-400 border-[#2a2a2a] hover:text-white'}"
        on:click={() => (loaderFilter = f)}
      >
        {f === 'all' ? $t('library.all') : $t(`loader.${f}`)}
      </button>
    {/each}
  </div>

  {#if $profilesError}
    <p class="text-red-400 text-sm mb-4">{$profilesError}</p>
  {/if}
  {#if $profiles.length === 0}
    <p class="text-gray-500 text-center py-12">{$t('profiles.empty')}</p>
  {:else if filtered.length === 0}
    <p class="text-gray-500 text-center py-12">{$t('library.noMatch')}</p>
  {:else}
    <div class="grid grid-cols-2 md:grid-cols-3 2xl:grid-cols-4 gap-4">
      {#each filtered as p, i (p.id)}
        <div
          class="anim-rise card-lift bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden hover:border-[#3a3a3a] cursor-pointer"
          style="--d: {Math.min(i, 11) * 35}ms"
          role="button"
          tabindex="0"
          on:click={() => openInstance(p)}
          on:keydown={(e) => (e.key === 'Enter' || e.key === ' ') && openInstance(p)}
        >
            <div class="w-full h-28 flex items-center justify-center text-white/85" style="background: {tileFor(p.id)}" title={p.name}>
              <span class="drop-shadow-lg"><Icon name="gamepad" size={52} /></span>
            </div>
            <div class="p-3">
              <div class="font-semibold text-white truncate">{p.name}</div>
              <div class="text-xs text-gray-400 mt-0.5 mb-2">
                {p.version} • {p.loader}{#if p.playMinutes > 0} • {fmtPlay(p.playMinutes)}{/if}
              </div>
              <div class="text-[11px] mb-2.5 flex items-center gap-1.5 {$runningIds[p.id] ? 'text-[#00ff88]' : installed[p.version] ? 'text-[#00ff88]' : 'text-yellow-300'}">
                {#if $runningIds[p.id]}<span class="w-1.5 h-1.5 rounded-full bg-[#00ff88] animate-pulse shrink-0"></span> {$t('launch.running')}
                {:else if installed[p.version]}<span class="w-1.5 h-1.5 rounded-full bg-[#00ff88] shrink-0"></span> {$t('launch.installed')}
                {:else if dlState[p.version]}<span class="w-1.5 h-1.5 rounded-full bg-yellow-300 animate-pulse shrink-0"></span> {dlText(p.version)}
                {:else}<span class="w-1.5 h-1.5 rounded-full bg-gray-600 shrink-0"></span> {$t('launch.notInstalled')}{/if}
              </div>
              <div class="flex gap-1.5" on:click|stopPropagation>
                <button
                  class="btn-press flex-1 px-2 py-1.5 bg-white text-black rounded text-xs font-bold hover:bg-[#00ff88] disabled:opacity-50 flex items-center justify-center"
                  disabled={launching || $runningIds[p.id]}
                  on:click={() => play(p)}
                  aria-label={$t('library.play')}
                >
                  <Icon name="play" size={13} />
                </button>
                {#if !installed[p.version]}
                  <button
                    class="btn-press px-2.5 py-1.5 border border-[#2a2a2a] rounded text-xs text-[#00ff88] hover:border-[#00ff88] flex items-center"
                    on:click={() => download(p)}
                    title={$t('launch.download')}
                    aria-label={$t('launch.download')}
                  >
                    <Icon name="download" size={13} />
                  </button>
                {/if}
                <button
                  class="btn-press px-2.5 py-1.5 border border-[#2a2a2a] rounded text-xs text-white hover:border-white flex items-center"
                  on:click={() => (settingsId = p.id)}
                  title={$t('library.edit')}
                  aria-label={$t('library.edit')}
                >
                  <Icon name="pencil" size={13} />
                </button>
                <button
                  class="btn-press px-2.5 py-1.5 border border-[#2a2a2a] rounded text-xs text-white hover:border-white flex items-center disabled:opacity-50"
                  disabled={exportingId}
                  on:click={() => exportPack(p)}
                  title={$t('library.export')}
                  aria-label={$t('library.export')}
                >
                  <Icon name="package" size={13} />
                </button>
                <button
                  class="btn-press px-2.5 py-1.5 border border-[#2a2a2a] rounded text-xs text-red-400 hover:border-red-400 flex items-center"
                  on:click={() => del(p.id)}
                  title={$t('library.delete')}
                  aria-label={$t('library.delete')}
                >
                  <Icon name="trash" size={13} />
                </button>
              </div>
            </div>
        </div>
      {/each}
    </div>
  {/if}
</div>

{#if playId}
  {@const p = $profiles.find((x) => x.id === playId)}
  {#if p}
    {@const ok = launchMsg.startsWith('pid ')}
    <div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade" on:click={() => (playId = null)}>
      <div class="anim-modal bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-8 w-[28rem] text-center shadow-2xl" on:click|stopPropagation>
        <div class="mx-auto w-14 h-14 rounded-full flex items-center justify-center mb-4 {ok ? 'bg-[#00ff88]/15 text-[#00ff88]' : launching ? 'bg-[#2a2a2a] text-gray-300' : 'bg-yellow-400/10 text-yellow-300'}">
          {#if ok}<Icon name="check" size={26} />{:else if launching}<Icon name="clock" size={26} />{:else}<Icon name="alert" size={26} />{/if}
        </div>
        <p class="text-white font-bold mb-1">{p.name} • {p.version} • {p.loader}</p>
        <p class="text-gray-400 text-xs mb-4">{$t(ok ? 'launch.started' : installingLoader ? 'launch.installing' : 'launch.status')}</p>
        {#if launchMsg}<p class="text-xs font-mono break-all mb-6 {ok ? 'text-[#00ff88]' : 'text-yellow-300'}">{launchMsg}</p>{/if}
        {#if !ok && p.loader !== 'vanilla'}
          <p class="text-xs text-gray-500 mb-6">{$t('launch.fabricNote')}</p>
        {/if}
        <button
          class="btn-press px-6 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88]"
          on:click={() => (playId = null)}
        >
          OK
        </button>
      </div>
    </div>
  {/if}
{/if}

<OfflineName
  open={nameOpen !== null}
  bind:value={offlineName}
  onCancel={() => (nameOpen = null)}
  onConfirm={confirmName}
/>

{#if deleteId}
  {@const dp = ($profiles || []).find((x) => x.id === deleteId)}
  <div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade" on:click={() => (deleteId = null)}>
    <div class="anim-modal bg-[#1a1a1a] border border-red-500/30 rounded-xl p-6 w-96 shadow-2xl" on:click|stopPropagation>
      <div class="mx-auto w-12 h-12 rounded-full bg-red-500/10 text-red-400 flex items-center justify-center mb-4">
        <Icon name="trash" size={22} />
      </div>
      <h3 class="text-white font-bold text-center mb-1">{$t('library.deleteTitle')}</h3>
      {#if dp}<p class="text-gray-300 text-sm text-center font-semibold truncate mb-1">{dp.name} • {dp.version} • {dp.loader}</p>{/if}
      <p class="text-gray-500 text-xs text-center mb-6">{$t('library.deleteWarn')}</p>
      <div class="flex gap-2">
        <button
          class="btn-press flex-1 px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white"
          on:click={() => (deleteId = null)}
        >
          {$t('library.cancel')}
        </button>
        <button
          class="btn-press flex-1 px-4 py-2 bg-red-500 text-white rounded-xl text-sm font-semibold hover:bg-red-400"
          on:click={confirmDel}
        >
          {$t('library.delete')}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if settingsId}
  {@const sp = ($profiles || []).find((x) => x.id === settingsId)}
  {#if sp}
    <ProfileSettings
      profile={sp}
      onClose={() => (settingsId = null)}
      onDelete={() => { settingsId = null; deleteId = sp.id; }}
    />
  {/if}
{/if}
