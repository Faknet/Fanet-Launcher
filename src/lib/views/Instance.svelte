<script>
  import { onMount, tick } from 'svelte';
  import { invoke, convertFileSrc } from '@tauri-apps/api/core';
  import { profiles, selectedInstance, reducedMotion, view, account, launchProfile, settings, confirmDelete, removeProfile, runningIds, showToast } from '../stores.js';
  import { t } from '../i18n/index.js';
  import Icon from '../components/Icon.svelte';
  import OfflineName from '../components/OfflineName.svelte';
  import ProfileSettings from '../components/ProfileSettings.svelte';

  let tab = 'content';
  let mods = [];
  let modsError = '';
  let modQuery = '';
  let modFilter = 'all'; // all | on | off
  let files = [];
  let worlds = [];
  let logs = [];
  let logText = '';
  let logFile = '';
  let logBox = null;
  let status = '';
  let launching = false;
  let nameOpen = false;
  let editOpen = false;
  let offlineName = '';
  let busyFile = null;
  let backups = [];
  let backupBusy = false;
  let addingWorld = false;
  let newWorldName = '';
  let editingWorld = null;
  let editWorldName = '';
  let hoverWorld = null;
  let worldInfo = {}; // name -> { size, files }
  let confirmDelWorld = null;
  let worldBusy = null;
  let shaderBusy = false;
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

  function fmtSize(b) {
    if (b > 1048576) return `${(b / 1048576).toFixed(1)} MB`;
    if (b > 1024) return `${Math.round(b / 1024)} KB`;
    return `${b} B`;
  }

  function fmtPlay(mins) {
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return h > 0 ? `${h} sa ${m} dk` : `${m} dk`;
  }

  $: p = ($profiles || []).find((x) => x.id === $selectedInstance?.id) ?? $selectedInstance;
  $: logLines = logText.split('\n');
  $: filteredMods = (mods || []).filter((m) => {
    const q = modQuery.trim().toLowerCase();
    if (q && !(m.name.toLowerCase().includes(q) || m.file.toLowerCase().includes(q))) return false;
    if (modFilter === 'on' && !m.enabled) return false;
    if (modFilter === 'off' && m.enabled) return false;
    return true;
  });

  async function loadAll() {
    if (!p || !isTauri) return;
    modsError = '';
    try {
      mods = await invoke('list_instance_mods', { profileId: p.id });
    } catch (e) {
      modsError = String(e);
      mods = [];
    }
    try { files = await invoke('list_instance_dir', { profileId: p.id, sub: '' }); } catch { files = []; }
    try {
      const all = await invoke('list_instance_dir', { profileId: p.id, sub: 'saves' });
      worlds = (all || []).filter((w) => w.is_dir);
    } catch { worlds = []; }
    try { logs = await invoke('list_instance_dir', { profileId: p.id, sub: 'logs' }); } catch { logs = []; }
    try { backups = await invoke('list_backups', { profileId: p.id }); } catch { backups = []; }
  }

  async function reloadWorlds() {
    if (!p) return;
    try {
      const all = await invoke('list_instance_dir', { profileId: p.id, sub: 'saves' });
      worlds = (all || []).filter((w) => w.is_dir);
    } catch {
      worlds = [];
    }
  }

  async function doAddWorld() {
    if (!p || !newWorldName.trim()) return;
    try {
      await invoke('create_world', { profileId: p.id, name: newWorldName.trim() });
      newWorldName = '';
      addingWorld = false;
      await reloadWorlds();
    } catch (e) {
      showToast(String(e), 'crash');
    }
  }

  function startRename(w) {
    editingWorld = w.name;
    editWorldName = w.name;
    confirmDelWorld = null;
  }

  async function doRename() {
    if (!p || !editingWorld) return;
    if (!editWorldName.trim() || editWorldName.trim() === editingWorld) {
      editingWorld = null;
      return;
    }
    try {
      await invoke('rename_world', { profileId: p.id, old: editingWorld, new: editWorldName.trim() });
      editingWorld = null;
      await reloadWorlds();
    } catch (e) {
      showToast(String(e), 'crash');
    }
  }

  async function doDeleteWorld(name) {
    if (!p) return;
    if (confirmDelWorld !== name) {
      confirmDelWorld = name;
      return;
    }
    confirmDelWorld = null;
    try {
      await invoke('delete_world', { profileId: p.id, name });
      await reloadWorlds();
    } catch (e) {
      showToast(String(e), 'crash');
    }
  }

  async function doExportWorld(name) {
    if (!p || worldBusy) return;
    worldBusy = name;
    try {
      const fname = await invoke('export_world', { profileId: p.id, name });
      showToast(`${$t('library.exported')} ${fname}`);
    } catch (e) {
      if (String(e) !== 'iptal') showToast(String(e), 'crash');
    } finally {
      worldBusy = null;
    }
  }

  async function doBackupOne(name) {
    if (!p || worldBusy) return;
    worldBusy = name;
    try {
      const fname = await invoke('backup_world', { profileId: p.id, name });
      backups = await invoke('list_backups', { profileId: p.id });
      showToast(`${$t('instance.backupDone')} ${fname}`);
    } catch (e) {
      showToast(String(e), 'crash');
    } finally {
      worldBusy = null;
    }
  }

  async function hoverInfo(name) {
    hoverWorld = name;
    if (!p || worldInfo[name]) return;
    try {
      worldInfo = { ...worldInfo, [name]: await invoke('world_info', { profileId: p.id, name }) };
    } catch {}
  }

  async function doRestore(name) {
    if (!p) return;
    if (!window.confirm(`${$t('instance.restore')} — ${name}?\n${$t('instance.restoreNote')}`)) return;
    backupBusy = true;
    try {
      await invoke('restore_backup', { profileId: p.id, name });
      worlds = await invoke('list_instance_dir', { profileId: p.id, sub: 'saves' });
      showToast($t('instance.restored'));
    } catch (e) {
      showToast(String(e), 'crash');
    } finally {
      backupBusy = false;
    }
  }

  async function doShaders() {
    if (!p || shaderBusy) return;
    shaderBusy = true;
    try {
      await invoke('install_shaders', { profileId: p.id });
      mods = await invoke('list_instance_mods', { profileId: p.id });
      showToast($t('instance.shadersDone'));
    } catch (e) {
      showToast(String(e), 'crash');
    } finally {
      shaderBusy = false;
    }
  }

  onMount(loadAll);
  $: if (p) loadAll();

  async function toggleMod(m) {
    busyFile = m.file;
    try {
      await invoke('set_mod_enabled', { profileId: p.id, file: m.file, enabled: !m.enabled });
      mods = mods.map((x) => {
        if (x.file !== m.file) return x;
        const base = x.file.replace(/\.disabled$/, '').replace(/\.jar$/, '');
        const file = !x.enabled ? `${base}.jar` : `${base}.jar.disabled`;
        return { ...x, file, enabled: !x.enabled };
      });
    } catch (e) {
      modsError = String(e);
    } finally {
      busyFile = null;
    }
  }

  async function delMod(m) {
    if ($confirmDelete && !window.confirm(`${$t('library.delete')} — ${m.name}?`)) return;
    try {
      await invoke('delete_mod', { profileId: p.id, file: m.file });
      mods = mods.filter((x) => x.file !== m.file);
    } catch (e) {
      modsError = String(e);
    }
  }

  async function openLog(f) {
    logFile = f;
    logText = $t('instance.loading');
    try {
      logText = await invoke('read_instance_file', { profileId: p.id, sub: 'logs', file: f });
      if (!logText) logText = $t('instance.emptyFile');
    } catch (e) {
      logText = String(e);
    }
    await tick();
    if (logBox) logBox.scrollTop = logBox.scrollHeight;
  }

  function logClass(line) {
    if (/error|exception|caused by|failed|fatal|crash/i.test(line)) return 'text-red-400';
    if (/warn/i.test(line)) return 'text-yellow-300';
    return 'text-gray-300';
  }

  async function play() {
    status = '';
    if (!p) return;
    if (!$account) {
      // Microsoft girişi yoksa isim sor; korsan (offline) sunucular böyle girilir
      offlineName = localStorage.getItem('fanet-name') || '';
      nameOpen = true;
      return;
    }
    await doLaunch($account.name);
  }

  async function confirmName(name) {
    nameOpen = false;
    if (!name) return;
    localStorage.setItem('fanet-name', name);
    await doLaunch(name);
  }

  async function doLaunch(username) {
    launching = true;
    try {
      if (isTauri) {
        const st = await invoke('install_status', { version: p.version });
        if (!st.installed) {
          status = $t('launch.downloading');
          const entry = await invoke('resolve_version', { version: p.version });
          await invoke('download_minecraft', { version: p.version, manifestUrl: entry.url });
        }
      }
      const res = await launchProfile(p, username);
      status = `pid ${res.pid}`;
      if (isTauri && $settings.close_on_launch) {
        try {
          const { getCurrentWindow } = await import('@tauri-apps/api/window');
          await getCurrentWindow().close();
        } catch {}
      }
    } catch (e) {
      status = String(e);
    } finally {
      launching = false;
    }
  }

  async function delInstance() {
    if (!p) return;
    if ($confirmDelete && !window.confirm(`${$t('library.delete')} — ${p.name}?`)) return;
    await removeProfile(p.id);
    selectedInstance.set(null);
    view.set('library');
  }

  const tabs = [
    { id: 'content', icon: 'layers', key: 'instance.content' },
    { id: 'files', icon: 'package', key: 'instance.files' },
    { id: 'worlds', icon: 'globe', key: 'instance.worlds' },
    { id: 'logs', icon: 'clock', key: 'instance.logs' },
    { id: 'share', icon: 'user', key: 'instance.share' }
  ];

  let tabTrack = null;
  let tabBtns = {};
  let pill = { left: 0, right: 0, ready: false, dir: 0 };

  function updatePill(id, animate = true) {
    const btn = tabBtns[id];
    if (!tabTrack || !btn) return;
    const left = btn.offsetLeft;
    const right = Math.max(0, tabTrack.clientWidth - (btn.offsetLeft + btn.offsetWidth));
    if (pill.ready && left === pill.left && right === pill.right) return;
    const dir = !animate || !pill.ready ? 0 : left > pill.left ? 1 : left < pill.left ? -1 : 0;
    pill = { left, right, ready: true, dir };
  }

  async function selectTab(id) {
    if (tab === id) return;
    tab = id;
    await tick();
    updatePill(id, true);
  }

  $: pillStyle = !pill.ready
    ? 'opacity:0;'
    : (() => {
        const fast = '180ms cubic-bezier(0.2, 0.8, 0.2, 1) 0ms';
        const slow = '280ms cubic-bezier(0.4, 0, 0.2, 1) 75ms';
        const tr = $reducedMotion || pill.dir === 0
          ? 'none'
          : pill.dir > 0
            ? `right ${fast}, left ${slow}`
            : `left ${fast}, right ${slow}`;
        return `left:${pill.left}px;right:${pill.right}px;transition:${tr};`;
      })();

  onMount(() => {
    tick().then(() => updatePill(tab, false));
    const onResize = () => updatePill(tab, false);
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  });
</script>

{#if !p}
  <div class="p-6 text-center">
    <p class="text-gray-500 mb-4">{$t('instance.noSelection')}</p>
    <button class="btn-press px-4 py-2 bg-white text-black rounded-xl text-sm font-semibold" on:click={() => view.set('library')}>
      {$t('instance.back')}
    </button>
  </div>
{:else}
<div class="p-6">
  <!-- Baslik -->
  <div class="flex items-start gap-4 mb-5">
    <button
      class="btn-press w-8 h-8 mt-1 rounded text-gray-500 hover:text-white hover:bg-[#1f1f1f] flex items-center justify-center shrink-0"
      on:click={() => view.set('library')}
      aria-label={$t('instance.back')}
    >
      <Icon name="chevL" size={18} />
    </button>
    <div class="w-16 h-16 rounded-xl flex items-center justify-center text-white/85 shrink-0" style="background: {tileFor(p.id)}">
      <Icon name="gamepad" size={34} />
    </div>
    <div class="min-w-0 flex-1">
      <h2 class="text-xl font-bold text-white truncate">{p.name}</h2>
      <div class="text-xs text-gray-400 mt-1">
        {p.loader} • {p.version}
        {#if p.server}<span class="text-[#00ff88]"> • {p.server}</span>{/if}
        {#if p.playMinutes > 0} • {fmtPlay(p.playMinutes)}{/if}
      </div>
    </div>
    <div class="flex items-center gap-2 shrink-0">
      <button
        class="btn-press px-5 py-2.5 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 disabled:opacity-50 flex items-center gap-2"
        disabled={launching || $runningIds[p.id]}
        on:click={play}
      >
        {#if $runningIds[p.id]}<Icon name="clock" size={14} /> {$t('launch.running')}{:else}<Icon name="play" size={14} /> {$t('library.play')}{/if}
      </button>
      <button
        class="btn-press w-10 h-10 rounded-xl border border-[#2a2a2a] text-gray-400 hover:text-white hover:border-white flex items-center justify-center"
        on:click={() => (editOpen = true)}
        title={$t('library.edit')}
        aria-label={$t('library.edit')}
      >
        <Icon name="gear" size={17} />
      </button>
      <button
        class="btn-press w-10 h-10 rounded-xl border border-[#2a2a2a] text-red-400 hover:border-red-400 flex items-center justify-center"
        on:click={delInstance}
        title={$t('library.delete')}
        aria-label={$t('library.delete')}
      >
        <Icon name="trash" size={17} />
      </button>
    </div>
  </div>
  {#if status}
    <p class="text-xs font-mono mb-4 {status.startsWith('pid ') ? 'text-[#00ff88]' : 'text-yellow-300'}">{status}</p>
  {/if}

  <!-- Sekmeler -->
  <div bind:this={tabTrack} class="relative inline-flex items-center gap-1 bg-[#1a1a1a] border border-[#2a2a2a] rounded-full p-1 mb-4">
    <span
      class="pointer-events-none absolute top-1 bottom-1 rounded-full bg-[#00ff88]/15"
      style={pillStyle}
    ></span>
    {#each tabs as tb}
      <button
        bind:this={tabBtns[tb.id]}
        class="btn-press relative z-10 flex items-center gap-1.5 px-4 py-1.5 rounded-full text-sm font-semibold transition-colors duration-150 {tab === tb.id ? 'text-[#00ff88]' : 'text-gray-400 hover:text-white hover:bg-white/5'}"
        on:click={() => selectTab(tb.id)}
      >
        <Icon name={tb.icon} size={15} /> {$t(tb.key)}
      </button>
    {/each}
  </div>

  {#if tab === 'content'}
    <div class="flex items-center gap-2.5 mb-3 flex-wrap">
      <div class="relative flex-1 min-w-52">
        <span class="absolute left-3 top-1/2 -translate-y-1/2 text-gray-500 flex"><Icon name="search" size={15} /></span>
        <input
          class="w-full pl-9 pr-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
          placeholder="{$t('instance.searchMods')} ({mods.length})"
          bind:value={modQuery}
        />
      </div>
      <button
        class="btn-press px-4 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 flex items-center gap-1.5"
        on:click={() => view.set('mods')}
      >
        <Icon name="search" size={15} /> {$t('instance.browse')}
      </button>
      {#if p.loader === 'fabric'}
        <button
          class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm font-semibold text-gray-300 hover:text-white hover:border-[#3a3a3a] flex items-center gap-1.5 disabled:opacity-50"
          disabled={shaderBusy}
          on:click={doShaders}
          title="Iris + Sodium"
        >
          <Icon name="monitor" size={15} /> {shaderBusy ? $t('mods.adding') : $t('instance.shaders')}
        </button>
      {/if}
    </div>
    <div class="flex gap-2 mb-4">
      {#each [['all', 'instance.filterAll'], ['on', 'instance.filterOn'], ['off', 'instance.filterOff']] as [f, k]}
        <button
          class="btn-press px-3 py-1.5 rounded text-xs font-semibold border {modFilter === f ? 'bg-white text-black border-white' : 'text-gray-400 border-[#2a2a2a] hover:text-white'}"
          on:click={() => (modFilter = f)}
        >
          {$t(k)}
        </button>
      {/each}
    </div>
    {#if modsError}
      <p class="text-red-400 text-sm mb-3">{modsError}</p>
    {/if}
    {#if filteredMods.length === 0}
      <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-10 text-center">
        <p class="text-gray-500 text-sm mb-4">{$t('instance.modsEmpty')}</p>
        <button
          class="btn-press px-4 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold"
          on:click={() => view.set('mods')}
        >
          {$t('instance.browse')}
        </button>
      </div>
    {:else}
      <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden">
        {#each filteredMods as m}
          <div class="flex items-center gap-3 px-4 py-2.5 border-b border-[#222] last:border-0 hover:bg-[#1f1f1f]">
            {#if m.icon_url && !m.iconFail}
              <img
                src={m.icon_url}
                alt=""
                class="w-9 h-9 rounded shrink-0 object-cover bg-[#2a2a2a]"
                loading="lazy"
                on:error={() => { m.iconFail = true; mods = mods; }}
              />
            {:else if m.icon && !m.iconFail}
              <img
                src={m.icon.startsWith('data:') ? m.icon : convertFileSrc(m.icon)}
                alt=""
                class="w-9 h-9 rounded-lg shrink-0 object-cover bg-[#2a2a2a]"
                loading="lazy"
                on:error={() => { m.iconFail = true; mods = mods; }}
              />
            {:else}
              <div class="w-9 h-9 rounded bg-[#2a2a2a] text-gray-300 flex items-center justify-center font-bold text-sm shrink-0">
                {m.name.charAt(0).toUpperCase()}
              </div>
            {/if}
            <div class="min-w-0 flex-1">
              <div class="text-white text-sm font-semibold truncate">{m.name}</div>
              <div class="text-[11px] text-gray-500 font-mono truncate">{m.file} • {fmtSize(m.size)}</div>
            </div>
            <button
              class="toggle-track w-10 h-6 rounded-full shrink-0 {m.enabled ? 'bg-[#00ff88]' : 'bg-[#2a2a2a]'} disabled:opacity-50"
              disabled={busyFile === m.file}
              on:click={() => toggleMod(m)}
              aria-label={m.enabled ? $t('instance.disable') : $t('instance.enable')}
              title={m.enabled ? $t('instance.disable') : $t('instance.enable')}
            >
              <span class="toggle-knob block w-5 h-5 m-0.5 rounded-full bg-white {m.enabled ? 'translate-x-4' : ''}"></span>
            </button>
            <button
              class="btn-press text-gray-500 hover:text-red-400 p-1.5"
              on:click={() => delMod(m)}
              title={$t('library.delete')}
              aria-label={$t('library.delete')}
            >
              <Icon name="trash" size={15} />
            </button>
          </div>
        {/each}
      </div>
    {/if}

  {:else if tab === 'files'}
    <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden">
      {#if files.length === 0}
        <p class="text-gray-500 text-sm text-center py-8">{$t('instance.filesEmpty')}</p>
      {:else}
        {#each files as f}
          <div class="flex items-center gap-3 px-4 py-2.5 border-b border-[#222] last:border-0">
            <span class="text-gray-500"><Icon name={f.is_dir ? 'package' : 'clock'} size={15} /></span>
            <span class="text-sm text-gray-200 font-mono truncate flex-1">{f.name}</span>
            {#if !f.is_dir}<span class="text-[11px] text-gray-500">{fmtSize(f.size)}</span>{/if}
          </div>
        {/each}
      {/if}
    </div>

  {:else if tab === 'worlds'}
    <div class="flex items-center justify-end gap-2 mb-3 flex-wrap">
      {#if addingWorld}
        <input
          class="px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
          placeholder={$t('instance.worldName')}
          bind:value={newWorldName}
          on:keydown={(e) => {
            if (e.key === 'Enter') doAddWorld();
            if (e.key === 'Escape') addingWorld = false;
          }}
        />
        <button
          class="btn-press px-4 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88]"
          on:click={doAddWorld}
        >
          {$t('profiles.create')}
        </button>
        <button
          class="btn-press px-3 py-2 text-sm text-gray-500 hover:text-white"
          on:click={() => (addingWorld = false)}
        >
          {$t('library.cancel')}
        </button>
      {:else}
        <button
          class="btn-press px-4 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88] flex items-center gap-1.5 shrink-0"
          on:click={() => (addingWorld = true)}
        >
          <Icon name="plus" size={15} /> {$t('instance.addWorld')}
        </button>
      {/if}
    </div>
    <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden">
      {#if worlds.length === 0 && !addingWorld}
        <p class="text-gray-500 text-sm text-center py-8">{$t('instance.worldsEmpty')}</p>
      {:else}
        {#each worlds as w}
          <div
            class="flex items-center gap-2 px-4 py-2.5 border-b border-[#222] last:border-0 hover:bg-[#1f1f1f]"
            on:mouseenter={() => hoverInfo(w.name)}
            on:mouseleave={() => (hoverWorld = null)}
          >
            <span class="text-gray-500 shrink-0"><Icon name="globe" size={15} /></span>
            {#if editingWorld === w.name}
              <input
                class="flex-1 min-w-0 px-2 py-1 bg-[#0a0a0a] border border-[#00ff88] rounded text-white text-sm outline-none"
                bind:value={editWorldName}
                on:keydown={(e) => {
                  if (e.key === 'Enter') doRename();
                  if (e.key === 'Escape') editingWorld = null;
                }}
                on:blur={doRename}
              />
            {:else}
              <button
                class="flex-1 min-w-0 text-left text-sm text-gray-200 truncate hover:text-white"
                title={$t('library.edit')}
                on:click={() => startRename(w)}
              >
                {w.name}
              </button>
            {/if}
            {#if hoverWorld === w.name && worldInfo[w.name] && editingWorld !== w.name}
              <span class="text-[11px] px-2.5 py-1 rounded-full bg-[#2a2a2a] text-gray-300 whitespace-nowrap shrink-0">
                {fmtSize(worldInfo[w.name].size)} • {worldInfo[w.name].files} {$t('instance.files')}
              </span>
            {/if}
            <div class="flex gap-1 shrink-0 ml-auto">
              {#if confirmDelWorld === w.name}
                <button
                  class="btn-press px-2.5 py-1.5 bg-red-500 text-white rounded text-xs font-bold"
                  on:click={() => doDeleteWorld(w.name)}
                >
                  {$t('library.delete')}
                </button>
                <button
                  class="btn-press px-2.5 py-1.5 border border-[#2a2a2a] rounded text-xs text-gray-300 hover:border-white"
                  on:click={() => (confirmDelWorld = null)}
                >
                  {$t('library.cancel')}
                </button>
              {:else}
                <button
                  class="btn-press p-1.5 text-gray-500 hover:text-white disabled:opacity-50"
                  disabled={worldBusy === w.name}
                  on:click={() => doExportWorld(w.name)}
                  title={$t('library.export')}
                  aria-label={$t('library.export')}
                >
                  <Icon name="upload" size={15} />
                </button>
                <button
                  class="btn-press p-1.5 text-gray-500 hover:text-white disabled:opacity-50"
                  disabled={worldBusy === w.name}
                  on:click={() => doBackupOne(w.name)}
                  title={$t('instance.backup')}
                  aria-label={$t('instance.backup')}
                >
                  <Icon name="package" size={15} />
                </button>
                <button
                  class="btn-press p-1.5 text-gray-500 hover:text-red-400"
                  on:click={() => doDeleteWorld(w.name)}
                  title={$t('library.delete')}
                  aria-label={$t('library.delete')}
                >
                  <Icon name="trash" size={15} />
                </button>
              {/if}
            </div>
          </div>
        {/each}
      {/if}
    </div>
    {#if backups.length > 0}
      <h4 class="text-sm font-semibold text-gray-300 mt-5 mb-2">{$t('instance.backupList')}</h4>
      <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden">
        {#each backups as b}
          <div class="flex items-center gap-3 px-4 py-2.5 border-b border-[#222] last:border-0">
            <span class="text-gray-500"><Icon name="package" size={15} /></span>
            <div class="min-w-0 flex-1">
              <div class="text-sm text-gray-200 truncate font-mono">{b.name}</div>
              <div class="text-[11px] text-gray-500">{new Date(b.date * 1000).toLocaleString()} • {fmtSize(b.size)}</div>
            </div>
            <button
              class="btn-press px-3 py-1.5 border border-[#2a2a2a] rounded text-xs text-gray-300 hover:text-white hover:border-white disabled:opacity-50"
              disabled={backupBusy}
              on:click={() => doRestore(b.name)}
            >
              {$t('instance.restore')}
            </button>
          </div>
        {/each}
      </div>
    {/if}

  {:else if tab === 'logs'}
    <div class="grid grid-cols-3 gap-4">
      <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden h-fit">
        {#if logs.length === 0}
          <p class="text-gray-500 text-sm text-center py-8">{$t('instance.logsEmpty')}</p>
        {:else}
          {#each logs as l}
            <button
              class="w-full text-left px-4 py-2.5 border-b border-[#222] last:border-0 text-xs font-mono truncate {logFile === l.name ? 'text-[#00ff88] bg-[#00ff88]/5' : 'text-gray-300 hover:bg-[#1f1f1f]'}"
              on:click={() => openLog(l.name)}
            >
              {l.name}
            </button>
          {/each}
        {/if}
      </div>
      <div class="col-span-2 bg-black border border-[#2a2a2a] rounded-xl min-h-64 flex flex-col overflow-hidden">
        {#if !logFile}
          <p class="text-gray-600 text-xs p-4">{$t('instance.pickLog')}</p>
        {:else}
          <div class="flex items-center gap-2 px-4 py-2 border-b border-[#222]">
            <span class="text-[11px] font-mono text-gray-500 truncate flex-1">{logFile}</span>
            <button
              class="btn-press p-1.5 text-gray-500 hover:text-white shrink-0"
              on:click={() => openLog(logFile)}
              title={$t('instance.refresh')}
              aria-label={$t('instance.refresh')}
            >
              <Icon name="refresh" size={14} />
            </button>
          </div>
          <pre bind:this={logBox} class="text-[11px] font-mono whitespace-pre-wrap break-all max-h-[50vh] overflow-y-auto p-4 flex-1">{#each logLines as line}<span class={logClass(line)}>{line || ' '}</span>{'\n'}{/each}</pre>
        {/if}
      </div>
    </div>

  {:else}
    <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-10 text-center">
      <div class="mx-auto w-14 h-14 rounded-xl bg-[#2a2a2a] text-gray-500 flex items-center justify-center mb-4">
        <Icon name="user" size={26} />
      </div>
      <p class="text-gray-400 text-sm">{$t('instance.shareSoon')}</p>
    </div>
  {/if}
</div>
{/if}

<OfflineName
  open={nameOpen}
  bind:value={offlineName}
  onCancel={() => (nameOpen = false)}
  onConfirm={confirmName}
/>

{#if editOpen && p}
  <ProfileSettings
    profile={p}
    onClose={() => (editOpen = false)}
    onDelete={() => { editOpen = false; delInstance(); }}
  />
{/if}
