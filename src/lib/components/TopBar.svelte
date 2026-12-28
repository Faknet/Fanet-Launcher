<script>
  import { onMount } from 'svelte';
  import { lang, langLabels, setLang, t } from '../i18n/index.js';
  import Icon from './Icon.svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { view, account, mockLogin, msLogin, legacyLoginUrl, legacyLogin, logout, authBusy, authError, loginOpen, goBack, goFwd, histState, selectedInstance, serverFocus, serverBackReq } from '../stores.js';

  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  async function minWin() { try { await getCurrentWindow().minimize(); } catch {} }
  async function maxWin() { try { await getCurrentWindow().toggleMaximize(); } catch {} }
  async function closeWin() { try { await getCurrentWindow().close(); } catch {} }

  // Sürükleme: basili sol tusla pencereyi tasi (drag-region yedegi)
  async function startDrag(e) {
    if (e.buttons === 1) {
      try { await getCurrentWindow().startDragging(); } catch {}
    }
  }

  let maximized = false;
  onMount(() => {
    let unlisten = null;
    (async () => {
      try {
        const win = getCurrentWindow();
        maximized = await win.isMaximized();
        unlisten = await win.onResized(async () => {
          maximized = await win.isMaximized();
        });
      } catch {}
    })();
    return () => { if (unlisten) unlisten(); };
  });

  let name = '';
  let code = '';
  let showCodeBox = false;
  let showLang = false;

  function doMockLogin() {
    mockLogin(name.trim() || 'Oyuncu');
    closeLogin();
    name = '';
  }

  async function doMsLogin() {
    await msLogin();
    if ($account && $account.type === 'microsoft') {
      closeLogin();
      name = '';
    }
  }

  async function doLegacyStart() {
    if (await legacyLoginUrl()) {
      showCodeBox = true;
    }
  }

  async function doLegacyVerify() {
    await legacyLogin(code);
    if ($account && $account.type === 'microsoft') {
      closeLogin();
      showCodeBox = false;
      code = '';
      name = '';
    }
  }

  function closeLogin() {
    loginOpen.set(false);
    showCodeBox = false;
  }

  function onWindowKey(e) {
    if (e.key === 'Escape') {
      showLang = false;
      closeLogin();
    }
  }
</script>

<svelte:window on:click={() => (showLang = false)} on:keydown={onWindowKey} />

<header class="h-14 flex items-center gap-2 pl-2 pr-3 shrink-0 select-none">
  <div class="flex items-center">
    <div
      class="overflow-hidden transition-[width,margin,opacity,transform] duration-300 ease-[cubic-bezier(0.2,0.8,0.2,1)] flex items-center shrink-0
        {$serverFocus ? 'w-8 mr-2 opacity-100 scale-100' : 'w-0 mr-0 opacity-0 scale-75 pointer-events-none'}"
    >
      <button
        class="btn-press w-8 h-8 rounded-lg text-gray-400 hover:text-white hover:bg-[#1f1f1f] flex items-center justify-center shrink-0"
        tabindex={$serverFocus ? 0 : -1}
        on:click={() => serverBackReq.update((n) => n + 1)}
        aria-label="Back"
      >
        <Icon name="chevL" size={17} />
      </button>
    </div>
    <div class="flex items-center gap-1.5 shrink-0">
      <img src="/logo.png" alt="Fanet" class="w-8 h-8 rounded-lg object-cover shrink-0" />
      <span class="font-bold text-white text-[17px] tracking-tight">Fanet</span>
    </div>
  </div>
  <div
    class="overflow-hidden transition-[width,margin,opacity] duration-300 ease-[cubic-bezier(0.2,0.8,0.2,1)] flex items-center gap-0.5 shrink-0
      {$serverFocus ? 'w-0 ml-0 opacity-0 pointer-events-none' : 'w-[66px] ml-1 opacity-100'}"
  >
    <button
      class="btn-press w-8 h-8 rounded text-gray-500 hover:text-white hover:bg-[#1f1f1f] disabled:opacity-30 flex items-center justify-center shrink-0"
      tabindex={$serverFocus ? -1 : 0}
      disabled={!$histState.back}
      on:click={goBack}
      aria-label="Back"
    >
      <Icon name="chevL" size={17} />
    </button>
    <button
      class="btn-press w-8 h-8 rounded text-gray-500 hover:text-white hover:bg-[#1f1f1f] disabled:opacity-30 flex items-center justify-center shrink-0"
      tabindex={$serverFocus ? -1 : 0}
      disabled={!$histState.fwd}
      on:click={goFwd}
      aria-label="Forward"
    >
      <Icon name="chevR" size={17} />
    </button>
  </div>
  <div class="flex items-center gap-2 text-white font-semibold h-full transition-[margin] duration-300 ease-[cubic-bezier(0.2,0.8,0.2,1)] {$serverFocus ? 'ml-1' : ''}" data-tauri-drag-region on:mousedown={startDrag}>
    <span>
      {#if $view === 'library'}{$t('nav.library')}
      {:else if $view === 'instance'}{$selectedInstance ? $selectedInstance.name : $t('nav.library')}
      {:else if $view === 'mods'}{$t('nav.mods')}
      {:else if $view === 'skin'}{$t('nav.skin')}
      {:else if $view === 'server'}{$t('nav.server')}
      {:else if $view === 'shots'}{$t('nav.shots')}
      {:else if $view === 'modpacks'}{$t('nav.modpacks')}
      {:else}{$t('nav.settings')}{/if}
    </span>
  </div>
  <div class="flex-1 h-full" data-tauri-drag-region on:mousedown={startDrag}></div>
  <div class="flex items-center gap-2.5">
    <div class="relative" on:click|stopPropagation>
      <button
        class="btn-press px-3 py-1.5 border border-[#2a2a2a] rounded-xl text-sm font-bold text-white hover:border-white flex items-center gap-1.5"
        on:click|stopPropagation={() => (showLang = !showLang)}
      >
        <Icon name="globe" size={15} /> {langLabels[$lang]}
      </button>
      {#if showLang}
        <div class="anim-modal absolute right-0 mt-2 w-36 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden z-50 shadow-2xl">
          {#each Object.keys(langLabels) as l}
            <button
              class="w-full text-left px-3 py-2 text-sm hover:bg-[#2a2a2a] {$lang === l ? 'text-[#00ff88]' : 'text-white'}"
              on:click={() => { setLang(l); showLang = false; }}
            >
              {langLabels[l]}
            </button>
          {/each}
        </div>
      {/if}
    </div>
    {#if $account}
      <button
        class="btn-press px-3 py-1.5 bg-[#2a2a2a] rounded-xl text-sm text-white hover:bg-[#333] flex items-center gap-2"
        on:click={logout}
        title={$t('account.logout')}
      >
        <span class="w-2 h-2 rounded-full shrink-0 {$account.type === 'microsoft' ? 'bg-[#00ff88]' : 'bg-gray-500'}"></span>
        <span class="max-w-32 truncate">{$account.name}</span>
      </button>
    {:else}
      <button
        class="btn-press px-4 py-1.5 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88]"
        on:click={() => loginOpen.set(true)}
      >
        {$t('account.loginMs')}
      </button>
    {/if}
    {#if isTauri}
      <div class="flex items-center gap-0.5 ml-1">
        <button
          class="btn-press w-9 h-9 rounded-lg text-gray-500 hover:text-white hover:bg-[#1f1f1f] flex items-center justify-center"
          on:click={minWin}
          aria-label="Minimize"
        >
          <Icon name="minus" size={15} />
        </button>
        <button
          class="btn-press w-9 h-9 rounded-lg text-gray-500 hover:text-white hover:bg-[#1f1f1f] flex items-center justify-center"
          on:click={maxWin}
          aria-label="Maximize"
        >
          <Icon name={maximized ? 'restore' : 'square'} size={13} />
        </button>
        <button
          class="btn-press w-9 h-9 rounded-lg text-gray-500 hover:text-white hover:bg-red-500 flex items-center justify-center"
          on:click={closeWin}
          aria-label="Close"
        >
          <Icon name="x" size={15} />
        </button>
      </div>
    {/if}
  </div>
</header>

{#if $loginOpen}
  <div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade" on:click={closeLogin}>
    <div class="anim-modal bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl p-8 w-96 shadow-2xl" on:click|stopPropagation>
      <div class="flex items-center justify-between mb-2">
        <h3 class="text-white font-bold text-lg">{$t('account.loginTitle')}</h3>
        <button class="btn-press w-8 h-8 rounded-full bg-[#0a0a0a] text-gray-400 hover:text-white flex items-center justify-center" on:click={closeLogin} aria-label="Close">
          <Icon name="x" size={14} />
        </button>
      </div>
      <button
        class="btn-press w-full px-4 py-2 mb-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88] disabled:opacity-50"
        disabled={$authBusy}
        on:click={doMsLogin}
      >
        {$authBusy ? $t('account.waitBrowser') : $t('account.loginMs')}
      </button>
      <p class="text-gray-500 text-xs mb-4">{$t('account.msNote')}</p>
      {#if $authError}
        <p class="text-red-400 text-xs mb-4 break-words">{$authError}</p>
      {/if}
      <div class="border border-[#2a2a2a] rounded-xl p-3 mb-4">
        <button
          class="w-full text-left text-xs text-gray-400 hover:text-white font-semibold"
          on:click={doLegacyStart}
        >
          {$t('account.loginLegacy')}
        </button>
      {#if showCodeBox}
        <p class="text-gray-500 text-xs mt-2 mb-2">{$t('account.pasteCode')}</p>
        <input
          class="w-full px-3 py-2 mb-2 bg-[#0a0a0a] border border-[#2a2a2a] rounded-xl text-white text-xs font-mono outline-none focus:border-[#00ff88]"
          placeholder={$t('account.codePlaceholder')}
          bind:value={code}
        />
        <button
          class="btn-press w-full px-4 py-2 border border-[#00ff88] text-[#00ff88] rounded-xl text-sm font-semibold hover:bg-[#00ff88] hover:text-black disabled:opacity-50"
          disabled={$authBusy || !code.trim()}
          on:click={doLegacyVerify}
        >
          {$authBusy ? $t('account.waitBrowser') : $t('account.verify')}
        </button>
      {/if}
      </div>
      <div class="border-t border-[#2a2a2a] pt-4">
        <p class="text-gray-500 text-xs mb-2">{$t('account.orOffline')}</p>
        <input
          class="w-full px-3 py-2 mb-2 bg-[#0a0a0a] border border-[#2a2a2a] rounded-xl text-white text-sm outline-none focus:border-[#00ff88]"
          placeholder={$t('account.playerName')}
          bind:value={name}
        />
        <div class="flex gap-2 justify-end">
          <button class="btn-press w-9 h-9 rounded-full text-gray-400 hover:text-white hover:bg-[#2a2a2a] flex items-center justify-center" on:click={closeLogin} aria-label="Close">
            <Icon name="x" size={15} />
          </button>
          <button class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white" on:click={doMockLogin}>
            {$t('account.offlineGo')}
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
