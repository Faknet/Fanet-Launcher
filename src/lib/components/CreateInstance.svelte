<script>
  // Ornek olusturma modali: ozel kurulum / moddan baslat / mrpack yukle.
  import { invoke } from '@tauri-apps/api/core';
  import { profilesError, addProfile, createOpen, modSearchQuery, view } from '../stores.js';
  import { t } from '../i18n/index.js';
  import Icon from './Icon.svelte';
  import VersionPicker from './VersionPicker.svelte';

  const versions = ['1.21', '1.20.4', '1.20.1', '1.19.4', '1.18.2'];

  let step = 'menu'; // | 'custom'
  let q = '';
  let name = '';
  let version = '1.21';
  let loader = 'vanilla';
  let busy = false;
  let importing = false;

  $: loaderOpts = [
    { v: 'vanilla', label: $t('loader.vanilla') },
    { v: 'fabric', label: $t('loader.fabric') },
    { v: 'forge', label: $t('loader.forge') }
  ];

  function close() {
    createOpen.set(false);
    step = 'menu';
    q = '';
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
      await invoke('import_mrpack');
      close();
    } catch (e) {
      if (String(e) !== 'iptal') alert(String(e));
    } finally {
      importing = false;
    }
  }
</script>

<div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade" on:click={close}>
  <div class="anim-modal bg-[#141414] border border-[#2a2a2a] rounded-xl w-[30rem] max-w-[94vw] max-h-[86vh] overflow-y-auto shadow-2xl" on:click|stopPropagation>
    <div class="flex items-center justify-between px-6 py-4 border-b border-[#2a2a2a]">
      <h3 class="text-white font-bold text-lg">{$t('create.title')}</h3>
      <button class="btn-press w-8 h-8 rounded-full bg-[#0a0a0a] text-gray-400 hover:text-white flex items-center justify-center" on:click={close} aria-label="Close">
        <Icon name="x" size={14} />
      </button>
    </div>
    <div class="px-6 py-5">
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
