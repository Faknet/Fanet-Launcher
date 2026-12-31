<script>
  import { onMount, tick } from 'svelte';
  import { get } from 'svelte/store';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { serverFocus, serverBackReq, serverCache, reducedMotion } from '../stores.js';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import { t } from '../i18n/index.js';
  import Icon from '../components/Icon.svelte';
  import CreateServer from '../components/CreateServer.svelte';

  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  const init = get(serverCache);
  let loaded = init.loaded || !isTauri;
  let wasCached = init.loaded;
  let servers = init.servers;
  let running = init.running; // id -> true
  let installed = init.installed; // id -> true
  let eulas = init.eulas; // id -> true
  let addrs = init.addrs; // id -> adres
  let stats = init.stats; // id -> {ram_mb, cpu, players}
  let icons = init.icons; // id -> data URI
  let layout = 'cards'; // | rows
  let sq = '';
  let sortBy = 'name'; // | status
  let wizardOpen = false;
  let downloading = {}; // id -> true (inerken baslatma kilitli)
  let busy = false;
  let msg = '';
  let msgOk = true;
  let openId = null; // detayda acik sunucu (konsol)
  let detailAddr = '';
  let cmdText = '';
  let detailTab = 'console'; // | chat | files | settings
  let filePath = '';
  let files = [];
  let editFile = null;
  let editText = '';
  let newFolder = '';
  let confirmDelPath = null;
  let props = []; // server.properties satirlari [{k, v}]
  let eulaPopup = null;
  let eulaRead = false;
  let logSearch = '';
  let logSearchOpen = false;
  let logLines = [];
  let logBox = null;
  let panelEl = null;
  let listEl = null;
  let morph = null; // { dir: 'in' | 'out', dx, dy, sx, sy }
  let morphActive = false;
  let morphId = null;
  let lockedList = null; // { top, left, width }
  let morphTimer = null;
  let confirmDel = null;
  let paperFallback = null; // Paper kalkmis surumde Vanilla'ya gecis teklifi (sunucu id)

  $: open = (servers || []).find((s) => s.id === openId);

  function say(text, ok = true) {
    msg = text;
    msgOk = ok;
  }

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

  function kindName(s) {
    const k = s.kind || 'paper';
    return k[0].toUpperCase() + k.slice(1);
  }

  $: visibleServers = (servers || [])
    .filter((s) => {
      const q = sq.trim().toLowerCase();
      return !q || s.name.toLowerCase().includes(q);
    })
    .sort((a, b) => {
      if (sortBy === 'status') {
        return (running[b.id] ? 1 : 0) - (running[a.id] ? 1 : 0)
          || a.name.toLowerCase().localeCompare(b.name.toLowerCase());
      }
      return a.name.toLowerCase().localeCompare(b.name.toLowerCase());
    });

  async function load() {
    if (!isTauri) return;
    try {
      const items = await invoke('list_servers_overview');
      const nextServers = [];
      const r = {}, ins = {}, eu = {}, ad = {}, st = {}, ic = {};
      for (const item of items) {
        const s = item.server;
        nextServers.push(s);
        r[s.id] = item.running;
        ins[s.id] = item.installed;
        eu[s.id] = item.eula;
        ad[s.id] = item.address;
        st[s.id] = item.stats;
        ic[s.id] = item.icon;
      }
      servers = nextServers;
      running = r;
      installed = ins;
      eulas = eu;
      addrs = ad;
      stats = st;
      icons = ic;
      loaded = true;
      serverCache.set({ loaded: true, servers: nextServers, running: r, installed: ins, eulas: eu, addrs: ad, stats: st, icons: ic });
      // Calisan sunucu varsa canli CPU istatistigini arka planda guncelle (kartlari bloklamaz)
      for (const s of nextServers) {
        if (r[s.id]) {
          invoke('server_stats', { id: s.id }).then((live) => {
            stats = { ...stats, [s.id]: live };
            serverCache.update((c) => ({ ...c, stats: { ...c.stats, [s.id]: live } }));
          }).catch(() => {});
        }
      }
    } catch {
      loaded = true;
    }
  }

  async function wizardDone(p) {
    busy = true;
    try {
      const s = await invoke('create_server', {
        name: p.name,
        version: p.version,
        kind: p.kind,
        opts: p.opts
      });
      wizardOpen = false;
      await load();
      downloading = { ...downloading, [s.id]: true };
      say($t('server.downloading'));
      try {
        await invoke('download_server', { id: s.id });
        await load();
        eulaPopup = s.id;
      } catch (e) {
        const m = String(e);
        if (m.startsWith('PAPER_YOK')) {
          paperFallback = s.id;
          say(m.slice('PAPER_YOK:'.length).trim() || m, false);
        } else {
          say(m, false);
        }
      } finally {
        downloading = { ...downloading, [s.id]: false };
      }
    } catch (e) {
      say(String(e), false);
    } finally {
      busy = false;
    }
  }

  async function download(s) {
    if (busy || downloading[s.id]) return;
    busy = true;
    downloading = { ...downloading, [s.id]: true };
    paperFallback = null;
    say($t('server.downloading'));
    try {
      await invoke('download_server', { id: s.id });
      await load();
      say($t('server.ready'));
    } catch (e) {
      const m = String(e);
      if (m.startsWith('PAPER_YOK')) {
        paperFallback = s.id;
        say(m.slice('PAPER_YOK:'.length).trim() || m, false);
      } else {
        say(m, false);
      }
    } finally {
      downloading = { ...downloading, [s.id]: false };
      busy = false;
    }
  }

  async function fallbackVanilla() {
    if (!paperFallback || busy) return;
    const s = (servers || []).find((x) => x.id === paperFallback);
    paperFallback = null;
    if (!s) return;
    busy = true;
    try {
      await invoke('set_server_kind', { id: s.id, kind: 'vanilla' });
      await load();
      await download(s);
    } catch (e) {
      say(String(e), false);
    } finally {
      busy = false;
    }
  }

  async function start(s) {
    if (busy || downloading[s.id]) return;
    if (!eulas[s.id]) {
      eulaPopup = s.id;
      eulaRead = false;
      return;
    }
    busy = true;
    try {
      await invoke('start_server', { id: s.id });
      openId = s.id;
      serverFocus.set(s.id);
      logLines = [];
      await openLog();
      await load();
    } catch (e) {
      say(String(e), false);
    } finally {
      busy = false;
    }
  }

  async function acceptEulaAndStart(s) {
    eulaPopup = null;
    try {
      await invoke('set_server_eula', { id: s.id, accept: true });
      eulas = { ...eulas, [s.id]: true };
    } catch (e) {
      say(String(e), false);
      return;
    }
    await start(s);
  }

  async function loadFiles() {
    const s = (servers || []).find((x) => x.id === openId);
    if (!s) return;
    try {
      files = await invoke('server_files', { id: s.id, path: filePath });
    } catch (e) {
      say(String(e), false);
      files = [];
    }
  }

  function openDir(name) {
    filePath = filePath ? `${filePath}/${name}` : name;
    editFile = null;
    loadFiles();
  }

  function goUp() {
    const parts = filePath.split('/').filter(Boolean);
    parts.pop();
    filePath = parts.join('/');
    editFile = null;
    loadFiles();
  }

  async function openFile(f) {
    const s = (servers || []).find((x) => x.id === openId);
    if (!s) return;
    try {
      editText = await invoke('server_read_file', {
        id: s.id,
        path: filePath ? `${filePath}/${f.name}` : f.name
      });
      editFile = f.name;
    } catch (e) {
      say(String(e), false);
    }
  }

  async function saveFile() {
    const s = (servers || []).find((x) => x.id === openId);
    if (!s || !editFile) return;
    try {
      await invoke('server_save_file', {
        id: s.id,
        path: filePath ? `${filePath}/${editFile}` : editFile,
        content: editText
      });
      editFile = null;
      await loadFiles();
      say($t('settings.saved'));
    } catch (e) {
      say(String(e), false);
    }
  }

  async function makeDir() {
    const s = (servers || []).find((x) => x.id === openId);
    if (!s || !newFolder.trim()) return;
    try {
      await invoke('server_mkdir', { id: s.id, name: newFolder.trim() });
      newFolder = '';
      await loadFiles();
    } catch (e) {
      say(String(e), false);
    }
  }

  async function delPath(f) {
    const s = (servers || []).find((x) => x.id === openId);
    if (!s) return;
    const rel = filePath ? `${filePath}/${f.name}` : f.name;
    if (confirmDelPath !== rel) {
      confirmDelPath = rel;
      return;
    }
    confirmDelPath = null;
    try {
      await invoke('server_delete_path', { id: s.id, path: rel });
      if (editFile === f.name) editFile = null;
      await loadFiles();
    } catch (e) {
      say(String(e), false);
    }
  }

  async function loadProps() {
    const s = (servers || []).find((x) => x.id === openId);
    if (!s) return;
    try {
      const text = await invoke('server_read_file', { id: s.id, path: 'server.properties' });
      props = text
        .split('\n')
        .map((l) => l.trim())
        .filter((l) => l && !l.startsWith('#') && l.includes('='))
        .map((l) => {
          const i = l.indexOf('=');
          return { k: l.slice(0, i).trim(), v: l.slice(i + 1).trim() };
        });
    } catch {
      props = [];
    }
  }

  async function saveProps() {
    const s = (servers || []).find((x) => x.id === openId);
    if (!s) return;
    const content = props.map((p) => `${p.k}=${p.v}`).join('\n') + '\n';
    try {
      await invoke('server_save_file', { id: s.id, path: 'server.properties', content });
      say($t('settings.saved'));
      load();
    } catch (e) {
      say(String(e), false);
    }
  }

  async function restart(s) {
    if (busy) return;
    busy = true;
    try {
      await invoke('restart_server', { id: s.id });
      await load();
    } catch (e) {
      say(String(e), false);
    } finally {
      busy = false;
    }
  }

  $: chatLines = logLines
    .map((line) => {
      const m = line.match(/<([^>]+)>\s(.*)$/);
      return m ? { user: m[1], text: m[2] } : null;
    })
    .filter(Boolean);
  $: shownLines = logSearch.trim()
    ? logLines.filter((l) => l.toLowerCase().includes(logSearch.trim().toLowerCase()))
    : logLines;

  async function sendChat() {
    const s = (servers || []).find((x) => x.id === openId);
    if (!s || !cmdText.trim()) return;
    const text = `say ${cmdText.trim()}`;
    cmdText = '';
    try {
      await invoke('server_command', { id: s.id, cmd: text });
    } catch (e) {
      say(String(e), false);
    }
  }

  async function sendCmd() {
    const s = (servers || []).find((x) => x.id === openId);
    if (!s || !cmdText.trim()) return;
    const cmd = cmdText.trim();
    cmdText = '';
    try {
      await invoke('server_command', { id: s.id, cmd });
    } catch (e) {
      say(String(e), false);
    }
  }

  async function goBack(immediate = false) {
    clearTimeout(morphTimer);
    if (immediate || $reducedMotion || !openId) {
      morph = null;
      morphActive = false;
      morphId = null;
      lockedList = null;
      openId = null;
      serverFocus.set(null);
      return;
    }
    const closingId = openId;
    morphId = closingId;
    lockedList = null;
    morph = { dir: 'out', dx: 0, dy: 0, sx: 1, sy: 1 };
    morphActive = false;
    serverFocus.set(null);
    await tick();
    const target = listEl?.querySelector(`[data-server-card="${closingId}"]`);
    const rect = target ? target.getBoundingClientRect() : null;
    if (!rect || !panelEl) {
      morph = null;
      morphActive = false;
      morphId = null;
      openId = null;
      return;
    }
    const topBarH = 56;
    const targetW = window.innerWidth;
    const targetH = Math.max(1, window.innerHeight - topBarH);
    morph = {
      dir: 'out',
      dx: rect.left,
      dy: rect.top - topBarH,
      sx: Math.max(0.05, rect.width / targetW),
      sy: Math.max(0.05, rect.height / targetH)
    };
    await tick();
    void panelEl?.offsetWidth;
    requestAnimationFrame(() => {
      morphActive = true;
    });
    morphTimer = setTimeout(() => {
      morph = null;
      morphActive = false;
      morphId = null;
      openId = null;
    }, 340);
  }

  async function openDetail(s, e = null) {
    const cardEl = e?.currentTarget?.closest?.('[data-server-card]');
    const rect = cardEl ? cardEl.getBoundingClientRect() : null;
    const lRect = listEl ? listEl.getBoundingClientRect() : null;
    clearTimeout(morphTimer);
    openId = s.id;
    logLines = [];
    detailAddr = addrs[s.id] || '';
    detailTab = 'console';
    filePath = '';
    editFile = null;
    confirmDelPath = null;

    if (rect && !$reducedMotion) {
      const topBarH = 56;
      const targetW = window.innerWidth;
      const targetH = Math.max(1, window.innerHeight - topBarH);
      lockedList = lRect ? { top: lRect.top, left: lRect.left, width: lRect.width } : null;
      morphId = s.id;
      morph = {
        dir: 'in',
        dx: rect.left,
        dy: rect.top - topBarH,
        sx: Math.max(0.05, rect.width / targetW),
        sy: Math.max(0.05, rect.height / targetH)
      };
      morphActive = false;
      serverFocus.set(s.id);
      await tick();
      void panelEl?.offsetWidth;
      requestAnimationFrame(() => {
        morphActive = true;
      });
      morphTimer = setTimeout(() => {
        morph = null;
        morphActive = false;
        morphId = null;
        lockedList = null;
      }, 450);
    } else {
      morph = null;
      morphActive = false;
      morphId = null;
      lockedList = null;
      serverFocus.set(s.id);
    }

    openLog();
    invoke('server_address', { id: s.id }).then((a) => (detailAddr = a)).catch(() => {});
    loadFiles();
    loadProps();
  }

  async function copyAddr() {
    if (!detailAddr) return;
    try {
      await navigator.clipboard.writeText(detailAddr);
      say($t('server.copied'));
    } catch {
      say(detailAddr);
    }
  }

  async function stop(s) {
    try {
      await invoke('stop_server', { id: s.id });
    } catch (e) {
      say(String(e), false);
    }
  }

  async function openLog() {
    if (!openId) return;
    try {
      const text = await invoke('read_server_log', { id: openId });
      logLines = text.split('\n');
      await tick();
      if (logBox) logBox.scrollTop = logBox.scrollHeight;
    } catch {
      logLines = [];
    }
  }

  async function del(s) {
    if (confirmDel !== s.id) {
      confirmDel = s.id;
      return;
    }
    confirmDel = null;
    try {
      await invoke('delete_server', { id: s.id });
      if (openId === s.id) goBack(true);
      await load();
    } catch (e) {
      say(String(e), false);
    }
  }

  onMount(() => {
    if (!isTauri) return;
    if (!loaded) {
      load();
    } else {
      // Cache hazir: sadece calisan sunucu varsa canli istatistigi sessizce yenile
      for (const s of servers) {
        if (running[s.id]) {
          invoke('server_stats', { id: s.id }).then((live) => {
            stats = { ...stats, [s.id]: live };
            running = { ...running, [s.id]: live.running };
            serverCache.update((c) => ({
              ...c,
              stats: { ...c.stats, [s.id]: live },
              running: { ...c.running, [s.id]: live.running }
            }));
          }).catch(() => {});
        }
      }
    }
    const unBack = serverBackReq.subscribe(() => {
      if (openId) goBack();
    });
    let un1 = null, un2 = null;
    (async () => {
      un1 = await listen('server-log', (e) => {
        const [sid, line] = e.payload;
        if (sid !== openId) return;
        logLines = [...logLines.slice(-400), line];
        if (logBox) logBox.scrollTop = logBox.scrollHeight;
      });
      un2 = await listen('server-exit', () => {
        load();
      });
    })();
    return () => { if (un1) un1(); if (un2) un2(); unBack(); };
  });
</script>

{#if open}
  {@const s = open}
  {@const morphStyle = morph
    ? morph.dir === 'in'
      ? morphActive
        ? 'position:fixed;top:56px;left:0;width:100vw;height:calc(100vh - 56px);z-index:35;transform-origin:top left;transform:translate3d(0,0,0) scale(1,1);border-radius:0px;box-shadow:0 0 0 rgba(0,0,0,0);transition:transform 420ms cubic-bezier(0.22,1,0.36,1),border-radius 420ms cubic-bezier(0.22,1,0.36,1),box-shadow 420ms ease;'
        : `position:fixed;top:56px;left:0;width:100vw;height:calc(100vh - 56px);z-index:35;transform-origin:top left;transform:translate3d(${morph.dx}px,${morph.dy}px,0) scale(${morph.sx},${morph.sy});border-radius:24px;box-shadow:0 24px 64px rgba(0,0,0,0.85);outline:1px solid #2a2a2a;`
      : morphActive
        ? `position:fixed;top:56px;left:0;width:100vw;height:calc(100vh - 56px);z-index:35;transform-origin:top left;transform:translate3d(${morph.dx}px,${morph.dy}px,0) scale(${morph.sx},${morph.sy});border-radius:24px;box-shadow:0 20px 56px rgba(0,0,0,0.75);outline:1px solid #2a2a2a;opacity:0;pointer-events:none;transition:transform 320ms cubic-bezier(0.32,0.72,0,1),border-radius 320ms cubic-bezier(0.32,0.72,0,1),box-shadow 320ms ease,opacity 120ms ease 200ms;`
        : 'position:fixed;top:56px;left:0;width:100vw;height:calc(100vh - 56px);z-index:35;transform-origin:top left;transform:translate3d(0,0,0) scale(1,1);border-radius:0px;opacity:1;pointer-events:none;'
    : ''}
  <div
    bind:this={panelEl}
    class="flex flex-col flex-1 min-h-0 h-full bg-[#0a0a0a] overflow-hidden will-change-transform"
    style={morphStyle}
  >
    <div class="flex items-center gap-2.5 px-4 py-2.5 bg-[#141414] border-b border-[#222] flex-wrap shrink-0">
      <span class="w-2.5 h-2.5 rounded-full shrink-0 {running[s.id] ? 'bg-[#00ff88] animate-pulse' : 'bg-gray-600'}"></span>
      <h3 class="text-white text-base font-bold truncate">{s.name}</h3>
      {#if detailAddr}
        <button
          class="btn-press flex items-center gap-1.5 px-2.5 py-1 bg-[#0a0a0a] border border-[#2a2a2a] rounded-lg text-[11px] font-mono text-gray-300 hover:border-white"
          on:click={copyAddr}
          title={detailAddr}
        >
          {detailAddr} <Icon name="copy" size={12} />
        </button>
      {/if}
      <div class="flex-1"></div>
      {#if !installed[s.id]}
        <button
          class="btn-press px-3.5 py-1.5 border border-[#2a2a2a] rounded-lg text-xs text-[#00ff88] hover:border-[#00ff88] disabled:opacity-50 font-bold"
          disabled={busy || downloading[s.id]}
          on:click={() => download(s)}
        >
          {downloading[s.id] ? $t('launch.downloading') : $t('launch.download')}
        </button>
      {:else if running[s.id]}
        <button
          class="btn-press px-3.5 py-1.5 bg-yellow-400/10 border border-yellow-400/30 text-yellow-300 rounded-lg text-xs font-bold hover:bg-yellow-400/20 disabled:opacity-50 flex items-center gap-1.5"
          disabled={busy}
          on:click={() => restart(s)}
        >
          <Icon name="refresh" size={13} /> {$t('server.restart')}
        </button>
        <button
          class="btn-press px-3.5 py-1.5 bg-red-500/10 border border-red-500/30 text-red-400 rounded-lg text-xs font-bold hover:bg-red-500 hover:text-white flex items-center gap-1.5"
          on:click={() => stop(s)}
        >
          <span class="w-2 h-2 rounded-sm bg-current"></span> {$t('server.stop')}
        </button>
      {:else}
        <button
          class="btn-press px-3.5 py-1.5 bg-[#00ff88]/10 border border-[#00ff88]/30 text-[#00ff88] rounded-lg text-xs font-bold hover:bg-[#00ff88] hover:text-black disabled:opacity-50 flex items-center gap-1.5"
          disabled={busy || downloading[s.id]}
          on:click={() => start(s)}
        >
          <Icon name="play" size={13} /> {downloading[s.id] ? $t('launch.downloading') : $t('server.start')}
        </button>
      {/if}
      <button
        class="btn-press px-3.5 py-1.5 bg-blue-500/10 border border-blue-500/30 text-blue-400 rounded-lg text-xs font-bold hover:bg-blue-500 hover:text-white flex items-center gap-1.5"
        on:click={copyAddr}
      >
        <Icon name="upload" size={13} /> {$t('server.connect')}
      </button>
    </div>

    {#if msg}
      <div class="flex items-center gap-3 px-4 py-1.5 border-b border-[#222] bg-[#111] shrink-0">
        <p class="text-xs {msgOk ? 'text-[#00ff88]' : 'text-red-400'}">{msg}</p>
        {#if paperFallback}
          <button
            class="btn-press px-3 py-1 bg-white text-black rounded-lg text-xs font-bold hover:bg-[#00ff88] disabled:opacity-50"
            disabled={busy}
            on:click={fallbackVanilla}
          >
            {$t('server.useVanilla')}
          </button>
        {/if}
      </div>
    {/if}

    <div class="flex flex-1 min-h-0">
      <nav class="w-44 shrink-0 border-r border-[#222] bg-[#111] p-2 flex flex-col gap-0.5">
        {#each [['console', $t('server.console'), 'monitor'], ['chat', $t('server.chat'), 'users'], ['files', $t('server.files'), 'package'], ['settings', $t('settings.title'), 'sliders']] as [id, label, icon]}
          <button
            class="nav-item w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs font-semibold
              {detailTab === id ? 'bg-[#00ff88]/15 text-[#00ff88]' : 'text-gray-400 hover:text-white hover:bg-[#1f1f1f]'}"
            on:click={() => (detailTab = id)}
          >
            <Icon name={icon} size={15} />
            <span class="truncate">{label}</span>
          </button>
        {/each}
        <div class="pt-2">
          {#if logSearchOpen}
            <input
              class="w-full px-2.5 py-1.5 bg-[#0a0a0a] border border-[#2a2a2a] rounded-lg text-xs text-white outline-none focus:border-[#00ff88] placeholder:text-gray-600"
              placeholder={$t('library.search')}
              bind:value={logSearch}
            />
          {:else}
            <button
              class="btn-press w-full flex items-center gap-2.5 px-3 py-2 rounded-xl text-xs text-gray-400 hover:text-white"
              on:click={() => (logSearchOpen = true)}
            >
              <Icon name="search" size={15} />
              <span>{$t('server.search')}</span>
            </button>
          {/if}
        </div>
        <div class="mt-auto pt-2 border-t border-[#222] flex items-center gap-1.5">
          {#if confirmDel === s.id}
            <button
              class="btn-press flex-1 px-2.5 py-1.5 bg-red-500 text-white rounded-lg text-xs font-bold"
              on:click={() => del(s)}
            >
              {$t('library.delete')}
            </button>
            <button
              class="btn-press px-2 py-1.5 border border-[#2a2a2a] rounded-lg text-xs text-gray-300"
              on:click={() => (confirmDel = null)}
            >
              {$t('library.cancel')}
            </button>
          {:else}
            <button
              class="btn-press w-full flex items-center gap-2 px-3 py-2 rounded-xl text-xs text-gray-500 hover:text-red-400 hover:bg-[#1f1f1f]"
              on:click={() => del(s)}
              title={$t('library.delete')}
              aria-label={$t('library.delete')}
            >
              <Icon name="trash" size={14} />
              <span>{$t('library.delete')}</span>
            </button>
          {/if}
        </div>
      </nav>

      <div class="flex-1 min-w-0 flex flex-col min-h-0 bg-black">
        {#if detailTab === 'console'}
          <pre bind:this={logBox} class="flex-1 min-h-0 text-[11px] font-mono text-gray-300 whitespace-pre-wrap break-all overflow-y-auto p-4 bg-black">{#each shownLines as line}<span>{line || ' '}</span>{'\n'}{/each}</pre>
          <div class="flex items-center gap-2 px-3 py-2.5 border-t border-[#222] bg-black shrink-0">
            <span class="text-[#00ff88] font-mono text-xs shrink-0">›</span>
            <input
              class="flex-1 min-w-0 bg-transparent text-xs font-mono text-white outline-none placeholder:text-gray-700"
              placeholder={$t('server.cmdPh')}
              bind:value={cmdText}
              on:keydown={(e) => e.key === 'Enter' && sendCmd()}
              disabled={!running[s.id]}
            />
            <button
              class="btn-press p-1.5 text-gray-500 hover:text-white disabled:opacity-30 shrink-0"
              disabled={!running[s.id] || !cmdText.trim()}
              on:click={sendCmd}
              aria-label="Send"
            >
              <Icon name="chevR" size={14} />
            </button>
          </div>
        {:else if detailTab === 'chat'}
          <div class="flex-1 min-h-0 overflow-y-auto p-4 bg-black space-y-1.5">
            {#if chatLines.length === 0}
              <p class="text-gray-600 text-xs text-center pt-10">{$t('server.chatEmpty')}</p>
            {:else}
              {#each chatLines.slice(-200) as c}
                <div class="text-xs"><span class="text-[#00ff88] font-semibold">{c.user}</span> <span class="text-gray-300">{c.text}</span></div>
              {/each}
            {/if}
          </div>
          <div class="flex items-center gap-2 px-3 py-2.5 border-t border-[#222] bg-black shrink-0">
            <input
              class="flex-1 min-w-0 bg-transparent text-xs text-white outline-none placeholder:text-gray-700"
              placeholder={$t('server.chatPh')}
              bind:value={cmdText}
              on:keydown={(e) => e.key === 'Enter' && sendChat()}
              disabled={!running[s.id]}
            />
            <button
              class="btn-press p-1.5 text-gray-500 hover:text-white disabled:opacity-30 shrink-0"
              disabled={!running[s.id] || !cmdText.trim()}
              on:click={sendChat}
              aria-label="Send"
            >
              <Icon name="chevR" size={14} />
            </button>
          </div>
        {:else if detailTab === 'files'}
          <div class="flex-1 min-h-0 overflow-y-auto bg-black p-4">
            <div class="flex items-center gap-2 mb-2 flex-wrap">
              {#if filePath}
                <button
                  class="btn-press px-2.5 py-1 border border-[#2a2a2a] rounded-lg text-xs text-gray-300 hover:border-white flex items-center gap-1"
                  on:click={goUp}
                >
                  <Icon name="chevL" size={13} /> ..
                </button>
              {/if}
              <span class="text-[11px] font-mono text-gray-500 truncate flex-1">/{filePath}</span>
              <input
                class="px-2.5 py-1 w-32 bg-[#0a0a0a] border border-[#2a2a2a] rounded-lg text-xs text-white outline-none focus:border-[#00ff88] placeholder:text-gray-600"
                placeholder={$t('server.newFolder')}
                bind:value={newFolder}
                on:keydown={(e) => e.key === 'Enter' && makeDir()}
              />
              <button
                class="btn-press p-1.5 text-gray-400 hover:text-white"
                on:click={makeDir}
                title={$t('server.newFolder')}
                aria-label={$t('server.newFolder')}
              >
                <Icon name="plus" size={14} />
              </button>
            </div>
            {#if editFile}
              <div class="border border-[#2a2a2a] rounded-xl overflow-hidden">
                <div class="flex items-center gap-2 px-3 py-1.5 border-b border-[#222]">
                  <span class="text-[11px] font-mono text-gray-400 truncate flex-1">{editFile}</span>
                  <button
                    class="btn-press px-3 py-1 bg-[#00ff88] text-black rounded-lg text-xs font-bold hover:brightness-110"
                    on:click={saveFile}
                  >
                    {$t('library.save')}
                  </button>
                  <button
                    class="btn-press p-1 text-gray-500 hover:text-white"
                    on:click={() => (editFile = null)}
                    aria-label="Close"
                  >
                    <Icon name="x" size={13} />
                  </button>
                </div>
                <textarea
                  class="w-full h-96 bg-black text-[11px] font-mono text-gray-200 p-3 outline-none resize-y"
                  bind:value={editText}
                  spellcheck="false"
                ></textarea>
              </div>
            {:else}
              <div class="border border-[#222] rounded-xl overflow-hidden">
                {#each files as f}
                  <div class="flex items-center gap-2.5 px-3 py-2 border-b border-[#1c1c1c] last:border-0 hover:bg-[#111]">
                    <span class="text-gray-500 shrink-0"><Icon name={f.is_dir ? 'package' : 'clock'} size={14} /></span>
                    {#if f.is_dir}
                      <button class="flex-1 min-w-0 text-left text-xs text-white truncate hover:text-[#00ff88]" on:click={() => openDir(f.name)}>
                        {f.name}
                      </button>
                    {:else}
                      <button class="flex-1 min-w-0 text-left text-xs text-gray-200 font-mono truncate hover:text-white" on:click={() => openFile(f)}>
                        {f.name}
                      </button>
                      <span class="text-[10px] text-gray-600 shrink-0">{(f.size / 1024).toFixed(f.size > 1048576 ? 1 : 0)}{f.size > 1048576 ? ' MB' : ' KB'}</span>
                    {/if}
                    {#if confirmDelPath === (filePath ? `${filePath}/${f.name}` : f.name)}
                      <button
                        class="btn-press px-2 py-1 bg-red-500 text-white rounded-md text-[11px] font-bold shrink-0"
                        on:click={() => delPath(f)}
                      >
                        {$t('library.delete')}
                      </button>
                      <button
                        class="btn-press px-2 py-1 border border-[#2a2a2a] rounded-md text-[11px] text-gray-300 shrink-0"
                        on:click={() => (confirmDelPath = null)}
                      >
                        {$t('library.cancel')}
                      </button>
                    {:else}
                      <button
                        class="btn-press p-1 text-gray-600 hover:text-red-400 shrink-0"
                        on:click={() => delPath(f)}
                        title={$t('library.delete')}
                        aria-label={$t('library.delete')}
                      >
                        <Icon name="trash" size={13} />
                      </button>
                    {/if}
                  </div>
                {:else}
                  <p class="text-gray-600 text-xs text-center py-8">{$t('instance.filesEmpty')}</p>
                {/each}
              </div>
            {/if}
          </div>
        {:else}
          <div class="flex-1 min-h-0 overflow-y-auto bg-black p-4">
            {#if props.length === 0}
              <p class="text-gray-600 text-xs text-center py-8">{$t('server.noProps')}</p>
            {:else}
              <div class="max-w-xl space-y-2">
                {#each props as p, i}
                  <div class="flex items-center gap-2">
                    <span class="w-40 shrink-0 text-[11px] font-mono text-gray-400 truncate" title={p.k}>{p.k}</span>
                    <input
                      class="flex-1 min-w-0 px-2.5 py-1.5 bg-[#0a0a0a] border border-[#2a2a2a] rounded-lg text-xs text-white font-mono outline-none focus:border-[#00ff88]"
                      bind:value={props[i].v}
                    />
                  </div>
                {/each}
                <button
                  class="btn-press mt-2 px-4 py-2 bg-white text-black rounded-xl text-xs font-bold hover:bg-[#00ff88]"
                  on:click={saveProps}
                >
                  {$t('library.save')}
                </button>
                <p class="text-[11px] text-gray-600">{$t('server.propsNote')}</p>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

{#if !open || morph}
  <div
    bind:this={listEl}
    class="p-6"
    style={lockedList ? `position:fixed;top:${lockedList.top}px;left:${lockedList.left}px;width:${lockedList.width}px;pointer-events:none;z-index:10;` : ''}
  >
    <div class="flex items-center gap-2.5 mb-4 flex-wrap">
      <h2 class="text-xl font-bold text-white">{$t('nav.server')}</h2>
      <span class="text-xs text-gray-500">{servers.length} {$t('server.servers')}</span>
      <div class="flex-1"></div>
      <div class="relative">
        <span class="absolute left-3 top-1/2 -translate-y-1/2 text-gray-500 flex"><Icon name="search" size={14} /></span>
        <input
          class="pl-9 pr-3 py-2 w-52 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
          placeholder={$t('library.search')}
          bind:value={sq}
        />
      </div>
      <div class="flex bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-1 gap-1">
        <button
          class="btn-press px-3 py-1.5 rounded-lg text-xs font-semibold {layout === 'rows' ? 'bg-[#2a2a2a] text-white' : 'text-gray-500 hover:text-white'}"
          on:click={() => (layout = 'rows')}
        >
          {$t('server.rows')}
        </button>
        <button
          class="btn-press px-3 py-1.5 rounded-lg text-xs font-semibold {layout === 'cards' ? 'bg-[#2a2a2a] text-white' : 'text-gray-500 hover:text-white'}"
          on:click={() => (layout = 'cards')}
        >
          {$t('server.cards')}
        </button>
      </div>
      <select
        class="px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-xs outline-none focus:border-[#00ff88]"
        bind:value={sortBy}
        aria-label={$t('server.sort')}
      >
        <option value="name">{$t('server.sortName')}</option>
        <option value="status">{$t('server.sortStatus')}</option>
      </select>
      <button
        class="btn-press px-4 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88] flex items-center gap-1.5"
        on:click={() => (wizardOpen = true)}
      >
        <Icon name="plus" size={15} /> {$t('server.new')}
      </button>
    </div>

    {#if msg}
      <p class="text-xs mb-2 {msgOk ? 'text-[#00ff88]' : 'text-red-400'}">{msg}</p>
      {#if paperFallback}
        <button
          class="btn-press mb-4 px-4 py-2 bg-white text-black rounded-xl text-xs font-bold hover:bg-[#00ff88] disabled:opacity-50"
          disabled={busy}
          on:click={fallbackVanilla}
        >
          {$t('server.useVanilla')}
        </button>
      {/if}
    {/if}

    {#if !loaded}
      <div></div>
    {:else if servers.length === 0}
      <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-10 text-center">
        <div class="mx-auto w-14 h-14 rounded bg-[#2a2a2a] text-gray-500 flex items-center justify-center mb-4">
          <Icon name="database" size={26} />
        </div>
        <p class="text-gray-400 text-sm">{$t('server.empty')}</p>
      </div>
    {:else if layout === 'rows'}
      <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden">
        {#each visibleServers as s (s.id)}
          <button data-server-card={s.id} class="w-full flex items-center gap-3 px-4 py-3 border-b border-[#222] last:border-0 hover:bg-[#1f1f1f] text-left {morph?.dir === 'in' && morphId === s.id ? 'opacity-0' : ''}" on:click={(e) => openDetail(s, e)}>
            <span class="w-2 h-2 rounded-full shrink-0 {running[s.id] ? 'bg-[#00ff88] animate-pulse' : 'bg-gray-600'}"></span>
            {#if icons[s.id]}<img src={icons[s.id]} alt="" class="w-6 h-6 rounded-md shrink-0 object-cover [image-rendering:pixelated]" />{/if}
            <span class="text-white text-sm font-bold truncate flex-1">{s.name}</span>
            {#if addrs[s.id]}<span class="text-[11px] font-mono text-gray-500 truncate">{addrs[s.id]}</span>{/if}
            <span class="text-[11px] font-bold px-2 py-0.5 rounded-full shrink-0 {running[s.id] ? 'bg-[#00ff88]/15 text-[#00ff88]' : 'bg-red-500/15 text-red-400'}">
              {running[s.id] ? $t('server.online') : $t('server.offline')}
            </span>
          </button>
        {:else}
          <p class="text-gray-500 text-sm text-center py-8">{$t('server.empty')}</p>
        {/each}
      </div>
    {:else}
      <div class="grid grid-cols-1 xl:grid-cols-2 2xl:grid-cols-3 gap-4">
        {#each visibleServers as s, i (s.id)}
          {@const st = stats[s.id]}
          <div data-server-card={s.id} class="{wasCached ? '' : 'anim-rise '}bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden hover:border-[#3a3a3a] transition-colors {morph?.dir === 'in' && morphId === s.id ? 'opacity-0' : ''}" style={wasCached ? '' : `--d: ${Math.min(i, 11) * 35}ms`}>
            <button class="w-full h-28 flex items-center justify-center" style="background: {tileFor(s.id)}" on:click={(e) => openDetail(s, e)} aria-label={s.name}>
              {#if icons[s.id]}
                <img src={icons[s.id]} alt={s.name} class="w-16 h-16 rounded-xl shadow-xl border border-white/15 object-cover [image-rendering:pixelated]" />
              {:else}
                <span class="text-white/90 font-black text-2xl drop-shadow-lg">{s.name.charAt(0).toUpperCase()}</span>
              {/if}
            </button>
            <div class="p-4">
              <div class="flex items-center gap-2">
                <button class="min-w-0 flex-1 text-left" on:click={(e) => openDetail(s, e)}>
                  <div class="text-white text-sm font-bold truncate hover:text-[#00ff88]">{s.name}</div>
                  {#if addrs[s.id]}<div class="text-[11px] font-mono text-gray-500 truncate">{addrs[s.id]}</div>{/if}
                </button>
                <span class="text-[11px] font-bold px-2 py-0.5 rounded-full shrink-0 {running[s.id] ? 'bg-[#00ff88]/15 text-[#00ff88]' : 'bg-red-500/15 text-red-400'}">
                  {running[s.id] ? $t('server.online') : $t('server.offline')}
                </span>
              </div>
              <div class="grid grid-cols-3 gap-2 mt-3">
                <div>
                  <div class="text-[10px] text-gray-500">{$t('server.players')}</div>
                  <div class="text-white text-sm font-bold">{st?.players ?? '—'}</div>
                  <div class="h-1 mt-1 rounded bg-[#2a2a2a]"></div>
                </div>
                <div>
                  <div class="text-[10px] text-gray-500">{$t('server.ram')}</div>
                  <div class="text-white text-sm font-bold">{s.ram_mb ? `${+(s.ram_mb / 1024).toFixed(s.ram_mb % 1024 ? 1 : 0)} GB` : '—'}</div>
                  <div class="h-1 mt-1 rounded bg-[#2a2a2a]"></div>
                </div>
                <div>
                  <div class="text-[10px] text-gray-500">{$t('server.cpu')}</div>
                  <div class="text-white text-sm font-bold">{st?.cpu != null ? `${st.cpu}` : '—'}</div>
                  <div class="h-1 mt-1 rounded bg-[#2a2a2a]"></div>
                </div>
              </div>
              <div class="flex items-center gap-2 mt-3">
                <span class="text-[11px] text-gray-500">{s.version} • {kindName(s)}</span>
                <div class="flex-1"></div>
                {#if !installed[s.id]}
                  <button
                    class="btn-press px-3 py-1.5 border border-[#2a2a2a] rounded-lg text-xs text-[#00ff88] hover:border-[#00ff88] disabled:opacity-50 shrink-0"
                    disabled={busy || downloading[s.id]}
                    on:click={() => download(s)}
                  >
                    {downloading[s.id] ? $t('launch.downloading') : $t('launch.download')}
                  </button>
                {:else}
                  <button
                    class="btn-press px-3 py-1.5 border border-[#2a2a2a] rounded-lg text-xs text-gray-300 hover:border-white shrink-0"
                    on:click={(e) => openDetail(s, e)}
                  >
                    {$t('server.open')}
                  </button>
                {/if}
              </div>
            </div>
          </div>
        {:else}
          <div class="col-span-full bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-10 text-center">
            <p class="text-gray-400 text-sm">{$t('server.empty')}</p>
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

{#if wizardOpen}
  <CreateServer onClose={() => (wizardOpen = false)} onDone={wizardDone} />
{/if}

{#if eulaPopup}
  {@const es = (servers || []).find((x) => x.id === eulaPopup)}
  <div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade" on:click={() => (eulaPopup = null)}>
    <div class="anim-modal bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-6 w-96 max-w-[92vw] shadow-2xl" on:click|stopPropagation>
      <h3 class="text-white font-bold text-center mb-1">{$t('server.eulaTitle')}</h3>
      {#if es}<p class="text-gray-400 text-xs text-center mb-3">{es.name}</p>{/if}
      <p class="text-gray-400 text-xs text-center mb-1">{$t('server.eulaText')}</p>
      <button class="block mx-auto text-[11px] text-blue-400 hover:underline mb-4" on:click={() => openUrl('https://aka.ms/MinecraftEULA').catch(() => {})}>
        https://aka.ms/MinecraftEULA
      </button>
      <label class="flex items-center justify-center gap-2 text-xs text-gray-300 mb-5 cursor-pointer">
        <button
          class="w-5 h-5 rounded-md border flex items-center justify-center shrink-0 {eulaRead ? 'bg-[#00ff88] border-[#00ff88] text-black' : 'border-[#3a3a3a] text-transparent'}"
          on:click={() => (eulaRead = !eulaRead)}
          aria-label={$t('server.eulaRead')}
        >
          <Icon name="check" size={12} />
        </button>
        {$t('server.eulaRead')}
      </label>
      <div class="flex gap-2">
        <button
          class="btn-press flex-1 px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white"
          on:click={() => (eulaPopup = null)}
        >
          {$t('server.decline')}
        </button>
        <button
          class="btn-press flex-1 px-4 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 disabled:opacity-40"
          disabled={!eulaRead}
          on:click={() => es && acceptEulaAndStart(es)}
        >
          {$t('server.accept')}
        </button>
      </div>
    </div>
  </div>
{/if}