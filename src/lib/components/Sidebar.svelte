<script>
  import { view, settingsOpen, serverFocus } from '../stores.js';

  function go(id) {
    view.set(id);
    serverFocus.set(null);
  }
  import { t } from '../i18n/index.js';
  import Icon from './Icon.svelte';

  const items = [
    { id: 'library', icon: 'play', label: 'nav.library', ready: true },
    { id: 'mods', icon: 'search', label: 'nav.discover', ready: true },
    { id: 'skin', icon: 'user', label: 'nav.skin', ready: true },
    { id: 'server', icon: 'database', label: 'nav.server', ready: true },
    { id: 'shots', icon: 'camera', label: 'nav.shots', ready: true }
  ];
</script>

<aside class="w-16 shrink-0 flex flex-col items-center py-2 gap-1.5">
  {#each items as item}
    {@const active = $view === item.id || ($view === 'instance' && item.id === 'library')}
    <button
      class="nav-item btn-press relative w-11 h-11 rounded-xl transition-colors flex items-center justify-center
        {active ? 'bg-[#2a2a2a] text-white' : 'text-gray-500 hover:text-white hover:bg-[#1f1f1f]'}"
      on:click={() => go(item.id)}
    >
      <Icon name={item.icon} size={20} />
      {#if active}
        <span class="absolute left-[-12px] w-1 h-6 rounded-r bg-[#00ff88]"></span>
      {/if}
      {#if !item.ready}
        <span class="absolute top-1.5 right-1.5 w-1.5 h-1.5 rounded-full bg-[#00ff88]"></span>
      {/if}
      {#if !$serverFocus}
        <span class="nav-tip whitespace-nowrap px-2.5 py-1.5 rounded-lg bg-[#222] border border-[#333] text-xs font-semibold text-gray-200 shadow-2xl">{$t(item.label)}</span>
      {/if}
    </button>
  {/each}
  <div class="flex-1"></div>
  <button
    class="nav-item btn-press relative w-11 h-11 rounded-xl transition-colors flex items-center justify-center text-gray-500 hover:text-white hover:bg-[#1f1f1f]"
    on:click={() => settingsOpen.set(true)}
  >
    <Icon name="gear" size={20} />
    {#if !$serverFocus}
      <span class="nav-tip whitespace-nowrap px-2.5 py-1.5 rounded-lg bg-[#222] border border-[#333] text-xs font-semibold text-gray-200 shadow-2xl">{$t('nav.settings')}</span>
    {/if}
  </button>
  <div class="text-[10px] text-gray-600 mt-1">v0.1</div>
</aside>
