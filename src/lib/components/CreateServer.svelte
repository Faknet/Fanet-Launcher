<script>
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { t } from '../i18n/index.js';
  import Icon from './Icon.svelte';
  import VersionPicker from './VersionPicker.svelte';

  export let onClose = () => {};
  export let onDone = () => {}; // (payload) => {}

  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
  const fallbackVersions = ['1.21', '1.20.4', '1.20.1', '1.19.4', '1.18.2'];
  const kinds = ['paper', 'vanilla', 'fabric', 'forge'];

  let step = 1;
  let name = '';
  let kind = 'paper';
  let version = '1.21';
  let maxRamMb = 8192;
  let ramMb = 2048;
  let cpu = 2;
  let allowCracked = false;
  let motd = '';
  let maxPlayers = 20;
  let difficulty = 'normal';
  let gamemode = 'survival';
  let pvp = true;
  let viewDistance = 10;
  let iconBytes = null;
  let iconPreview = null;
  let creating = false;

  onMount(async () => {
    if (!isTauri) return;
    try {
      const total = await invoke('system_memory_mb');
      if (total >= 1024) {
        maxRamMb = total;
        ramMb = Math.min(ramMb, maxRamMb);
      }
    } catch {}
  });

  $: ramLabel = ramMb >= 1024 ? `${+(ramMb / 1024).toFixed(ramMb % 1024 ? 1 : 0)} GB` : `${ramMb} MB`;
  $: ramTicks = (() => {
    const out = [512];
    const maxGb = Math.max(1, Math.round(maxRamMb / 1024));
    const stepGb = maxGb <= 4 ? 1 : maxGb <= 8 ? 2 : maxGb <= 16 ? 4 : maxGb <= 32 ? 8 : maxGb <= 64 ? 16 : 32;
    for (let g = stepGb; g < maxGb; g += stepGb) out.push(g * 1024);
    if (out[out.length - 1] !== maxRamMb) out.push(maxRamMb);
    return out;
  })();

  function stepRam(d) {
    ramMb = Math.max(512, Math.min(maxRamMb, ramMb + d));
  }

  function pickIcon(e) {
    const f = e.target.files?.[0];
    e.target.value = '';
    if (!f) return;
    const img = new Image();
    const url = URL.createObjectURL(f);
    img.onload = () => {
      URL.revokeObjectURL(url);
      const c = document.createElement('canvas');
      c.width = 64;
      c.height = 64;
      const ctx = c.getContext('2d');
      ctx.imageSmoothingEnabled = false;
      ctx.drawImage(img, 0, 0, 64, 64);
      c.toBlob(async (blob) => {
        if (!blob) return;
        const buf = new Uint8Array(await blob.arrayBuffer());
        iconBytes = Array.from(buf);
        iconPreview = c.toDataURL('image/png');
      }, 'image/png');
    };
    img.onerror = () => URL.revokeObjectURL(url);
    img.src = url;
  }

  async function submit() {
    if (creating || !name.trim() || !version) return;
    creating = true;
    try {
      await onDone({
        name: name.trim(),
        version,
        kind,
        opts: {
          ram_mb: ramMb,
          cpu: Math.max(1, Math.min(64, cpu || 2)),
          motd: motd.trim(),
          max_players: Math.max(1, Math.min(1000, maxPlayers || 20)),
          online_mode: !allowCracked,
          difficulty,
          gamemode,
          pvp,
          view_distance: Math.max(2, Math.min(32, viewDistance || 10)),
          icon: iconBytes
        }
      });
    } finally {
      creating = false;
    }
  }
</script>

<div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade p-4" on:click={onClose}>
  <div class="anim-modal bg-[#141414] border border-[#2a2a2a] rounded-xl w-[34rem] max-w-[94vw] max-h-[88vh] overflow-y-auto shadow-2xl" on:click|stopPropagation>
    <div class="flex items-center gap-3 px-6 py-4 border-b border-[#2a2a2a]">
      <h3 class="text-white font-bold">{$t('srv.title')}</h3>
      <div class="flex gap-1.5 ml-auto mr-2">
        {#each [1, 2, 3] as n}
          <span class="w-2 h-2 rounded-full {step >= n ? 'bg-[#00ff88]' : 'bg-[#2a2a2a]'}"></span>
        {/each}
      </div>
      <button class="btn-press w-8 h-8 rounded-full bg-[#0a0a0a] text-gray-400 hover:text-white flex items-center justify-center shrink-0" on:click={onClose} aria-label="Close">
        <Icon name="x" size={14} />
      </button>
    </div>

    <div class="px-6 py-5">
      {#if step === 1}
        <label class="block text-sm text-gray-400 mb-1">{$t('server.name')}</label>
        <input
          class="w-full px-3 py-2 mb-4 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]"
          bind:value={name}
        />
        <label class="block text-sm text-gray-400 mb-1.5">{$t('server.kind')}</label>
        <div class="flex gap-2 flex-wrap mb-4">
          {#each kinds as k}
            <button
              class="btn-press px-4 py-2 rounded-xl border text-sm font-semibold
                {kind === k ? 'border-[#00ff88] text-[#00ff88] bg-[#00ff88]/10' : 'border-[#2a2a2a] text-gray-400 hover:border-white hover:text-white'}"
              on:click={() => (kind = k)}
            >
              {k === 'paper' ? 'Paper' : k === 'vanilla' ? 'Vanilla' : k === 'fabric' ? 'Fabric' : 'Forge'}
            </button>
          {/each}
        </div>
        <label class="block text-sm text-gray-400 mb-1.5">{$t('profiles.version')}</label>
        <div class="mb-5">
          <VersionPicker value={version} onPick={(v) => (version = v)} fallback={fallbackVersions} autoLatest />
        </div>
        <div class="flex items-center gap-2 mb-1">
          <span class="text-gray-500"><Icon name="database" size={15} /></span>
          <span class="text-sm font-bold text-white">RAM</span>
          <div class="flex-1"></div>
          <button class="btn-press w-7 h-7 rounded-lg bg-[#1a1a1a] border border-[#2a2a2a] text-gray-300 hover:border-white text-sm" on:click={() => stepRam(-1024)} aria-label="-">−</button>
          <span class="px-3 py-1 rounded-lg bg-[#00ff88]/15 text-[#00ff88] text-sm font-bold min-w-20 text-center">{ramLabel}</span>
          <button class="btn-press w-7 h-7 rounded-lg bg-[#1a1a1a] border border-[#2a2a2a] text-gray-300 hover:border-white text-sm" on:click={() => stepRam(1024)} aria-label="+">+</button>
        </div>
        <input
          type="range" min="512" max={maxRamMb} step="512" bind:value={ramMb}
          class="w-full accent-[#00ff88]"
          aria-label="RAM"
        />
        <div class="relative h-4 mb-4 text-[10px] text-gray-600 font-mono">
          {#each ramTicks as tick, i}
            {@const pct = maxRamMb > 512 ? ((tick - 512) / (maxRamMb - 512)) * 100 : 0}
            <span
              class="absolute whitespace-nowrap {i === 0 ? '' : i === ramTicks.length - 1 ? '-translate-x-full' : '-translate-x-1/2'}"
              style="left: {pct}%"
            >{tick >= 1024 ? `${tick / 1024} GB` : `${tick} MB`}</span>
          {/each}
        </div>
        <label class="block text-sm text-gray-400 mb-1.5">CPU ({$t('srv.cores')})</label>
        <input
          type="number" min="1" max="64"
          class="w-28 px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]"
          bind:value={cpu}
        />
      {:else if step === 2}
        <label class="block text-sm text-gray-400 mb-1">{$t('srv.motd')}</label>
        <input
          class="w-full px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88] placeholder:text-gray-600"
          placeholder="Fanet Sunucusu"
          bind:value={motd}
        />
        <div class="grid grid-cols-2 gap-3 mt-3">
          <div>
            <label class="block text-sm text-gray-400 mb-1">{$t('srv.maxPlayers')}</label>
            <input type="number" min="1" max="1000" class="w-full px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]" bind:value={maxPlayers} />
          </div>
          <div>
            <label class="block text-sm text-gray-400 mb-1">{$t('srv.viewDistance')}</label>
            <input type="number" min="2" max="32" class="w-full px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]" bind:value={viewDistance} />
          </div>
          <div>
            <label class="block text-sm text-gray-400 mb-1">{$t('srv.difficulty')}</label>
            <select class="w-full px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]" bind:value={difficulty}>
              {#each ['peaceful', 'easy', 'normal', 'hard'] as d}<option value={d}>{d}</option>{/each}
            </select>
          </div>
          <div>
            <label class="block text-sm text-gray-400 mb-1">{$t('srv.gamemode')}</label>
            <select class="w-full px-3 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]" bind:value={gamemode}>
              {#each ['survival', 'creative', 'adventure', 'spectator'] as g}<option value={g}>{g}</option>{/each}
            </select>
          </div>
        </div>
        <label class="flex items-center justify-between gap-4 py-2.5 mt-2 border-b border-[#1c1c1c]">
          <span class="text-sm text-white font-semibold">{$t('srv.onlineMode')}</span>
          <button
            class="w-10 h-6 rounded-full shrink-0 transition-colors {allowCracked ? 'bg-[#00ff88]' : 'bg-[#2a2a2a]'}"
            on:click={() => (allowCracked = !allowCracked)}
            aria-label="online-mode"
          >
            <span class="toggle-knob block w-5 h-5 m-0.5 rounded-full bg-white {allowCracked ? 'translate-x-4' : ''}"></span>
          </button>
        </label>
        <label class="flex items-center justify-between gap-4 py-2.5">
          <span class="text-sm text-white font-semibold">PVP</span>
          <button
            class="w-10 h-6 rounded-full shrink-0 transition-colors {pvp ? 'bg-[#00ff88]' : 'bg-[#2a2a2a]'}"
            on:click={() => (pvp = !pvp)}
            aria-label="pvp"
          >
            <span class="toggle-knob block w-5 h-5 m-0.5 rounded-full bg-white {pvp ? 'translate-x-4' : ''}"></span>
          </button>
        </label>
      {:else}
        <p class="text-sm text-gray-400 mb-3">{$t('srv.iconHint')}</p>
        <div class="flex items-center gap-4">
          {#if iconPreview}
            <img src={iconPreview} alt="icon" class="w-16 h-16 rounded-xl object-cover [image-rendering:pixelated]" />
          {:else}
            <div class="w-16 h-16 rounded-xl bg-[#1a1a1a] border border-dashed border-[#3a3a3a] flex items-center justify-center text-gray-600 text-xs">64×64</div>
          {/if}
          <label class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white cursor-pointer">
            {$t('srv.iconPick')}
            <input type="file" accept="image/png,image/jpeg" class="hidden" on:change={pickIcon} />
          </label>
        </div>
      {/if}

      <div class="flex items-center gap-2 mt-6">
        {#if step > 1}
          <button class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white" on:click={() => (step -= 1)}>
            {$t('srv.back')}
          </button>
        {/if}
        <div class="flex-1"></div>
        {#if step < 3}
          <button
            class="btn-press px-6 py-2 bg-white text-black rounded-xl text-sm font-bold hover:bg-[#00ff88] disabled:opacity-40"
            disabled={!name.trim() || !version}
            on:click={() => (step += 1)}
          >
            {$t('srv.next')}
          </button>
        {:else}
          <button
            class="btn-press px-6 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 disabled:opacity-40"
            disabled={creating || !name.trim() || !version}
            on:click={submit}
          >
            {creating ? $t('srv.creating') : $t('srv.create')}
          </button>
        {/if}
      </div>
    </div>
  </div>
</div>
