<script>
  import { t } from '../i18n/index.js';
  import VersionPicker from './VersionPicker.svelte';
  import { profilesError, addProfile, setupDone } from '../stores.js';

  const versions = ['1.21', '1.20.4', '1.20.1', '1.19.4', '1.18.2'];

  let name = '';
  let version = '1.21';
  let loader = 'vanilla';
  let busy = false;

  $: loaderOpts = [
    { v: 'vanilla', label: $t('loader.vanilla') },
    { v: 'fabric', label: $t('loader.fabric') },
    { v: 'forge', label: $t('loader.forge') }
  ];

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
  <div class="absolute inset-0 bg-black/80 backdrop-blur-sm"></div>
  <div class="anim-modal relative w-full max-w-lg max-h-[90vh] overflow-y-auto bg-[#111] border border-[#2a2a2a] rounded-xl p-6 shadow-2xl">
    <h2 class="text-xl font-bold text-white">{$t('setup.title')}</h2>
    <p class="text-sm text-gray-400 mt-1 mb-5">{$t('setup.desc')}</p>

    <h3 class="text-sm font-semibold text-gray-300 mb-2">{$t('profiles.new')}</h3>
    <label class="block text-sm text-gray-400 mb-1">{$t('profiles.name')}</label>
    <input
      class="w-full px-3 py-2 mb-3 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]"
      bind:value={name} />
    <div class="grid grid-cols-2 gap-3 mb-5">
      <div>
        <label class="block text-sm text-gray-400 mb-1">{$t('profiles.version')}</label>
        <VersionPicker value={version} onPick={(v) => (version = v)} fallback={versions} />
      </div>
      <div>
        <label class="block text-sm text-gray-400 mb-1">{$t('profiles.loader')}</label>
        <VersionPicker value={loader} onPick={(v) => (loader = v)} mode="options" options={loaderOpts} />
      </div>
    </div>

    {#if $profilesError}<p class="text-red-400 text-sm mb-3">{$profilesError}</p>{/if}
    <div class="flex items-center gap-3">
      <button
        class="px-6 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88] btn-press disabled:opacity-50"
        disabled={busy}
        on:click={finish}
      >
        {$t('setup.start')}
      </button>
      <button class="px-3 py-2 text-sm text-gray-500 hover:text-white" on:click={() => setupDone.set(true)}>
        {$t('setup.skip')}
      </button>
    </div>
  </div>
</div>
