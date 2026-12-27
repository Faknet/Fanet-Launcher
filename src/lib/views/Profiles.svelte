<script>
  import { profiles, createOpen } from '../stores.js';
  import { t } from '../i18n/index.js';
</script>

<div class="p-6">
  <div class="flex items-center justify-between mb-6">
    <h2 class="text-xl font-bold text-white">{$t('profiles.title')}</h2>
    <button
      class="px-4 py-2 bg-white text-black rounded text-sm font-semibold hover:bg-[#00ff88]"
      on:click={() => createOpen.set(true)}
    >
      + {$t('profiles.new')}
    </button>
  </div>

  {#if $profiles.length === 0}
    <p class="text-gray-500 text-center py-12">{$t('profiles.empty')}</p>
  {:else}
    <div class="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-4">
      {#each $profiles as p (p.id)}
        <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded p-4">
          <div class="font-semibold text-white">{p.name}</div>
          <div class="text-sm text-gray-400 mt-1">{p.version} • {p.loader}</div>
        </div>
      {/each}
    </div>
  {/if}
</div>
