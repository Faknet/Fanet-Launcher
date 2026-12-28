<script>
  import { onMount, tick } from 'svelte';
  import { view, settingsOpen, serverFocus, reducedMotion } from '../stores.js';
  import { t } from '../i18n/index.js';
  import Icon from './Icon.svelte';

  const items = [
    { id: 'library', icon: 'play', label: 'nav.library', ready: true },
    { id: 'mods', icon: 'search', label: 'nav.discover', ready: true },
    { id: 'skin', icon: 'user', label: 'nav.skin', ready: true },
    { id: 'server', icon: 'database', label: 'nav.server', ready: true },
    { id: 'shots', icon: 'camera', label: 'nav.shots', ready: true }
  ];

  let navWrap = null;
  let navBtns = {};
  let pill = { top: 0, bottom: 0, ready: false, dir: 0 };

  $: activeId = $view === 'instance' ? 'library' : $view;

  function updatePill(id, animate = true) {
    const btn = navBtns[id];
    if (!navWrap || !btn) return;
    const top = btn.offsetTop;
    const bottom = Math.max(0, navWrap.clientHeight - (btn.offsetTop + btn.offsetHeight));
    if (pill.ready && top === pill.top && bottom === pill.bottom) return;
    const dir = !animate || !pill.ready ? 0 : top > pill.top ? 1 : top < pill.top ? -1 : 0;
    pill = { top, bottom, ready: true, dir };
  }

  $: if (navWrap && activeId) {
    tick().then(() => updatePill(activeId, true));
  }

  const FAST = '180ms cubic-bezier(0.2, 0.8, 0.2, 1) 0ms';
  const SLOW = '280ms cubic-bezier(0.4, 0, 0.2, 1) 75ms';

  $: topTr = $reducedMotion || pill.dir === 0 ? 'none' : pill.dir > 0 ? SLOW : FAST;
  $: botTr = $reducedMotion || pill.dir === 0 ? 'none' : pill.dir > 0 ? FAST : SLOW;

  $: bgStyle = !pill.ready
    ? 'opacity:0;'
    : `top:${pill.top}px;bottom:${pill.bottom}px;transition:top ${topTr}, bottom ${botTr};`;

  $: topShutterStyle = !pill.ready
    ? 'height:100%;'
    : `height:${pill.top}px;transition:height ${topTr};`;

  $: botShutterStyle = !pill.ready
    ? 'height:100%;'
    : `height:${pill.bottom}px;transition:height ${botTr};`;

  onMount(() => {
    tick().then(() => updatePill(activeId, false));
  });

  function go(id) {
    view.set(id);
    serverFocus.set(null);
  }
</script>

<aside class="relative z-30 w-16 shrink-0 flex flex-col items-center py-2">
  <div bind:this={navWrap} class="relative flex flex-col items-center gap-1.5 w-full">
    <!-- Kayan gri hap -->
    <span
      class="pointer-events-none absolute left-1/2 -translate-x-1/2 w-11 rounded-xl bg-[#2a2a2a]"
      style={bgStyle}
    ></span>

    <!-- Sol kenar yesil cubuklari: yalnizca gri hapin kapladigi aralikta gozukur -->
    <div class="pointer-events-none absolute left-0 inset-y-0 w-1.5 overflow-hidden">
      {#each items as item, idx}
        {#if item.id === activeId}
          <span
            class="absolute left-0 w-1 h-6 rounded-r bg-[#00ff88]"
            style="top: {idx * 50 + 10}px;"
          ></span>
        {/if}
      {/each}
      <span class="absolute left-0 top-0 w-1.5 bg-[#050505]" style={topShutterStyle}></span>
      <span class="absolute left-0 bottom-0 w-1.5 bg-[#050505]" style={botShutterStyle}></span>
    </div>

    {#each items as item}
      {@const active = activeId === item.id}
      <button
        bind:this={navBtns[item.id]}
        class="nav-item btn-press relative z-10 w-11 h-11 rounded-xl transition-colors flex items-center justify-center
          {active ? 'text-white' : 'text-gray-500 hover:text-white hover:bg-[#1f1f1f]/80'}"
        on:click={() => go(item.id)}
      >
        <Icon name={item.icon} size={20} />
        {#if !item.ready}
          <span class="absolute top-1.5 right-1.5 w-1.5 h-1.5 rounded-full bg-[#00ff88]"></span>
        {/if}
        {#if !$serverFocus}
          <span class="nav-tip whitespace-nowrap px-2.5 py-1.5 rounded-lg bg-[#222] border border-[#333] text-xs font-semibold text-gray-200 shadow-2xl">{$t(item.label)}</span>
        {/if}
      </button>
    {/each}
  </div>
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
  <div class="text-[10px] text-gray-600 mt-1">v0.1.2</div>
</aside>
