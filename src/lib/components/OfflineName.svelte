<script>
  // Offline baslatma isim kutusu: Microsoft girişi olmadan korsan sunuculara girme.
  import { t } from '../i18n/index.js';

  export let open = false;
  export let value = '';
  export let onConfirm = () => {};
  export let onCancel = () => {};

  function submit() {
    const name = value.trim();
    if (!name) return;
    onConfirm(name);
  }
</script>

{#if open}
  <div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade" on:click={onCancel} role="presentation">
    <div class="anim-modal bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-6 w-96 shadow-2xl" on:click|stopPropagation role="presentation">
      <h3 class="text-white font-bold text-center mb-1">{$t('launch.offlineTitle')}</h3>
      <p class="text-gray-500 text-xs text-center mb-5">{$t('launch.offlineDesc')}</p>
      <input
        class="w-full px-3 py-2.5 bg-[#141414] border border-[#2a2a2a] rounded-xl text-white text-sm text-center outline-none focus:border-[#00ff88] mb-4"
        placeholder={$t('launch.offlineName')}
        maxlength="16"
        bind:value
        on:keydown={(e) => e.key === 'Enter' && submit()}
      />
      <div class="flex gap-2">
        <button
          class="btn-press flex-1 px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white"
          on:click={onCancel}
        >
          {$t('library.cancel')}
        </button>
        <button
          class="btn-press flex-1 px-4 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88]"
          on:click={submit}
        >
          {$t('launch.playOffline')}
        </button>
      </div>
    </div>
  </div>
{/if}
