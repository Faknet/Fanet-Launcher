<script>
  // Profil ayarlari modali: ad/surum/yukleyici/sunucu + kopyalama + silme.
  import { invoke } from '@tauri-apps/api/core';
  import { profilesError, editProfile, loadProfiles } from '../stores.js';
  import { t } from '../i18n/index.js';
  import Icon from './Icon.svelte';
  import VersionPicker from './VersionPicker.svelte';

  export let profile;
  export let onClose = () => {};
  export let onDelete = () => {};

  const versions = ['1.21', '1.20.4', '1.20.1', '1.19.4', '1.18.2'];

  let name = profile.name;
  let version = profile.version;
  let loader = profile.loader;
  let server = profile.server ?? '';
  let dupBusy = false;

  $: loaderOpts = [
    { v: 'vanilla', label: $t('loader.vanilla') },
    { v: 'fabric', label: $t('loader.fabric') },
    { v: 'forge', label: $t('loader.forge') }
  ];

  async function save() {
    if (!name.trim()) return;
    await editProfile({ id: profile.id, name: name.trim(), version, loader, server });
    if ($profilesError) return;
    onClose();
  }

  async function duplicate() {
    if (dupBusy) return;
    dupBusy = true;
    try {
      await invoke('duplicate_profile', { id: profile.id });
      await loadProfiles();
      onClose();
    } catch (e) {
      profilesError.set(String(e));
    } finally {
      dupBusy = false;
    }
  }
</script>

<div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade" on:click={onClose}>
  <div class="anim-modal bg-[#141414] border border-[#2a2a2a] rounded-xl w-[34rem] max-w-[94vw] max-h-[86vh] overflow-y-auto shadow-2xl" on:click|stopPropagation>
    <div class="flex items-center gap-2 px-6 py-4 border-b border-[#2a2a2a] sticky top-0 bg-[#141414]">
      <span class="text-white font-bold truncate">{profile.name}</span>
      <span class="text-gray-600">›</span>
      <span class="text-white font-bold">{$t('settings.title')}</span>
      <button class="btn-press ml-auto w-8 h-8 rounded-full bg-[#0a0a0a] text-gray-400 hover:text-white flex items-center justify-center shrink-0" on:click={onClose} aria-label="Close">
        <Icon name="x" size={14} />
      </button>
    </div>
    <div class="px-6 py-5">
      <h3 class="text-white text-sm font-bold mb-2">{$t('profiles.name')}</h3>
      <input
        class="w-full px-3 py-2 mb-4 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]"
        bind:value={name}
      />
      <div class="grid grid-cols-2 gap-3 mb-4">
        <div>
          <h3 class="text-white text-sm font-bold mb-2">{$t('profiles.version')}</h3>
          <VersionPicker value={version} onPick={(v) => (version = v)} fallback={versions} />
        </div>
        <div>
          <h3 class="text-white text-sm font-bold mb-2">{$t('profiles.loader')}</h3>
          <VersionPicker value={loader} onPick={(v) => (loader = v)} mode="options" options={loaderOpts} />
        </div>
      </div>
      <h3 class="text-white text-sm font-bold mb-2">{$t('profiles.server')}</h3>
      <input
        class="w-full px-3 py-2 mb-4 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-white text-sm font-mono outline-none focus:border-[#00ff88] placeholder:text-gray-600"
        placeholder="play.ornek.com"
        bind:value={server}
      />
      {#if $profilesError}<p class="text-red-400 text-sm mb-4">{$profilesError}</p>{/if}
      <button
        class="btn-press px-5 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88] mb-7"
        on:click={save}
      >
        {$t('library.save')}
      </button>

      <h3 class="text-white text-sm font-bold mb-2">{$t('instance.duplicate')}</h3>
      <button
        class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white flex items-center gap-2 disabled:opacity-50 mb-2"
        disabled={dupBusy}
        on:click={duplicate}
      >
        <Icon name="copy" size={15} /> {$t('instance.duplicate')}
      </button>
      <p class="text-xs text-gray-500 mb-7">{$t('instance.duplicateDesc')}</p>

      <h3 class="text-white text-sm font-bold mb-2">{$t('library.delete')}</h3>
      <button
        class="btn-press px-4 py-2 bg-red-500/15 border border-red-500/40 text-red-400 rounded-xl text-sm font-semibold hover:bg-red-500 hover:text-white flex items-center gap-2 mb-2"
        on:click={onDelete}
      >
        <Icon name="trash" size={15} /> {$t('library.delete')}
      </button>
      <p class="text-xs text-gray-500">{$t('library.deleteWarn')}</p>
    </div>
  </div>
</div>
