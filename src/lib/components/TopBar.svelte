<script>
  import { onMount } from 'svelte';
  import { lang, langLabels, setLang, t } from '../i18n/index.js';
  import Icon from './Icon.svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { view, account, savedAccounts, accountKey, switchAccount, forgetAccount, openSettings, mockLogin, msLogin, legacyLoginUrl, legacyLogin, logout, authBusy, authError, loginOpen, goBack, goFwd, histState, selectedInstance, serverFocus, serverBackReq, showToast } from '../stores.js';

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
  let showAccount = false;
  let avatarFail = {};
  let copiedUuid = false;

  function avatarUrl(a, size = 32) {
    if (!a) return '';
    const id = a.uuid ? String(a.uuid).replace(/-/g, '') : a.name;
    return `https://mc-heads.net/avatar/${encodeURIComponent(id)}/${size}`;
  }

  function markAvatarFail(key) {
    avatarFail = { ...avatarFail, [key]: true };
  }

  async function copyUuid() {
    if (!$account?.uuid) return;
    try {
      await navigator.clipboard.writeText($account.uuid);
      copiedUuid = true;
      showToast($t('account.uuidCopied'), 'ok');
      setTimeout(() => (copiedUuid = false), 1500);
    } catch {}
  }

  async function pickAccount(entry) {
    showAccount = false;
    await switchAccount(entry);
  }

  function openSkin() {
    showAccount = false;
    serverFocus.set(null);
    view.set('skin');
  }

  function openProfileSettings() {
    showAccount = false;
    openSettings('profile');
  }

  function openAddAccount() {
    showAccount = false;
    loginOpen.set(true);
  }

  async function doLogout() {
    showAccount = false;
    await logout();
  }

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
      showAccount = false;
      closeLogin();
    }
  }
</script>

<svelte:window on:click={() => { showLang = false; showAccount = false; }} on:keydown={onWindowKey} />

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
        on:click|stopPropagation={() => { showAccount = false; showLang = !showLang; }}
      >
        <Icon name="globe" size={15} /> {langLabels[$lang]}
      </button>
      {#if showLang}
        <div class="anim-dropdown absolute right-0 top-full mt-2 w-36 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden z-50 shadow-2xl">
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
      {@const curKey = accountKey($account)}
      <div class="relative" on:click|stopPropagation>
        <button
          class="btn-press pl-2 pr-2.5 py-1.5 bg-[#1f1f1f] border rounded-xl text-sm text-white hover:bg-[#2a2a2a] flex items-center gap-2 transition-colors
            {showAccount ? 'border-[#00ff88]/60 bg-[#2a2a2a]' : 'border-[#2a2a2a]'}"
          on:click|stopPropagation={() => { showLang = false; showAccount = !showAccount; }}
          aria-expanded={showAccount}
        >
          <span class="relative w-5 h-5 shrink-0">
            {#if !avatarFail[curKey]}
              <img
                src={avatarUrl($account, 32)}
                alt=""
                class="w-5 h-5 rounded object-cover bg-[#2a2a2a] [image-rendering:pixelated]"
                on:error={() => markAvatarFail(curKey)}
              />
            {:else}
              <span class="w-5 h-5 rounded bg-[#2a2a2a] text-[11px] font-bold text-gray-200 flex items-center justify-center">
                {$account.name.charAt(0).toUpperCase()}
              </span>
            {/if}
            <span class="absolute -bottom-0.5 -right-0.5 w-2 h-2 rounded-full border border-[#1f1f1f] {$account.type === 'microsoft' ? 'bg-[#00ff88]' : 'bg-gray-500'}"></span>
          </span>
          <span class="max-w-32 truncate font-medium">{$account.name}</span>
          <span class="text-gray-400 transition-transform duration-200 {showAccount ? 'rotate-180 text-white' : ''}">
            <Icon name="chevron" size={14} />
          </span>
        </button>

        {#if showAccount}
          <div class="anim-dropdown absolute right-0 top-full mt-2 w-72 bg-[#161616] border border-[#2a2a2a] rounded-2xl overflow-hidden z-50 shadow-2xl">
            <!-- Hesap karti -->
            <div class="p-3.5 bg-[#1a1a1a] border-b border-[#222] flex items-center gap-3">
              <div class="relative w-10 h-10 shrink-0">
                {#if !avatarFail[curKey]}
                  <img
                    src={avatarUrl($account, 64)}
                    alt={$account.name}
                    class="w-10 h-10 rounded-lg object-cover bg-[#2a2a2a] [image-rendering:pixelated]"
                    on:error={() => markAvatarFail(curKey)}
                  />
                {:else}
                  <span class="w-10 h-10 rounded-lg bg-[#2a2a2a] text-sm font-bold text-gray-200 flex items-center justify-center">
                    {$account.name.charAt(0).toUpperCase()}
                  </span>
                {/if}
                <span class="absolute -bottom-0.5 -right-0.5 w-2.5 h-2.5 rounded-full border-2 border-[#1a1a1a] {$account.type === 'microsoft' ? 'bg-[#00ff88]' : 'bg-gray-500'}"></span>
              </div>
              <div class="min-w-0 flex-1">
                <div class="flex items-center gap-1.5">
                  <span class="text-white text-sm font-bold truncate">{$account.name}</span>
                  <span class="text-[10px] font-bold px-1.5 py-0.5 rounded-full shrink-0
                    {$account.type === 'microsoft' ? 'bg-[#00ff88]/15 text-[#00ff88]' : 'bg-[#2a2a2a] text-gray-400'}">
                    {$account.type === 'microsoft' ? 'Microsoft' : 'Offline'}
                  </span>
                </div>
                {#if $account.uuid}
                  <button
                    class="mt-1 inline-flex items-center gap-1 text-[11px] font-mono text-gray-500 hover:text-gray-200 transition-colors max-w-full"
                    on:click={copyUuid}
                    title={$t('account.copyUuid')}
                  >
                    <span class="truncate">{$account.uuid}</span>
                    <span class="shrink-0 {copiedUuid ? 'text-[#00ff88]' : ''}">
                      <Icon name={copiedUuid ? 'check' : 'copy'} size={11} />
                    </span>
                  </button>
                {:else}
                  <div class="text-[11px] text-gray-500 mt-0.5">{$t('panel.offlineAccount')}</div>
                {/if}
              </div>
            </div>

            <!-- Hizli kisayollar -->
            <div class="p-1.5 border-b border-[#222]">
              <button
                class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-medium text-gray-200 hover:bg-[#222] hover:text-white transition-colors"
                on:click={openSkin}
              >
                <span class="text-gray-400"><Icon name="user" size={14} /></span>
                <span>{$t('account.changeSkin')}</span>
              </button>
              <button
                class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-medium text-gray-200 hover:bg-[#222] hover:text-white transition-colors"
                on:click={openProfileSettings}
              >
                <span class="text-gray-400"><Icon name="gear" size={14} /></span>
                <span>{$t('account.settings')}</span>
              </button>
            </div>

            <!-- Kayitli hesaplar / hesap degistir -->
            <div class="p-1.5 border-b border-[#222]">
              <div class="px-2.5 pt-1 pb-1.5 text-[10px] font-bold uppercase tracking-wider text-gray-500">
                {$t('account.accounts')}
              </div>
              <div class="max-h-40 overflow-y-auto space-y-0.5">
                {#each $savedAccounts as item (item.key)}
                  {@const isCur = item.key === curKey}
                  <div class="group flex items-center gap-1 rounded-xl {isCur ? 'bg-[#00ff88]/10' : 'hover:bg-[#222]'} transition-colors">
                    <button
                      class="flex-1 min-w-0 flex items-center gap-2.5 px-2.5 py-1.5 text-left"
                      on:click={() => isCur ? (showAccount = false) : pickAccount(item)}
                    >
                      <span class="relative w-5 h-5 shrink-0">
                        {#if !avatarFail[item.key]}
                          <img
                            src={avatarUrl(item, 32)}
                            alt=""
                            class="w-5 h-5 rounded object-cover bg-[#2a2a2a] [image-rendering:pixelated]"
                            on:error={() => markAvatarFail(item.key)}
                          />
                        {:else}
                          <span class="w-5 h-5 rounded bg-[#2a2a2a] text-[10px] font-bold text-gray-300 flex items-center justify-center">
                            {item.name.charAt(0).toUpperCase()}
                          </span>
                        {/if}
                        <span class="absolute -bottom-0.5 -right-0.5 w-1.5 h-1.5 rounded-full {item.type === 'microsoft' ? 'bg-[#00ff88]' : 'bg-gray-500'}"></span>
                      </span>
                      <span class="min-w-0 flex-1">
                        <span class="block text-xs font-semibold truncate {isCur ? 'text-[#00ff88]' : 'text-gray-200'}">{item.name}</span>
                        <span class="block text-[10px] text-gray-500">{item.type === 'microsoft' ? 'Microsoft' : 'Offline'}</span>
                      </span>
                      {#if isCur}
                        <span class="text-[#00ff88] shrink-0"><Icon name="check" size={13} /></span>
                      {/if}
                    </button>
                    {#if !isCur && item.type === 'offline'}
                      <button
                        class="opacity-0 group-hover:opacity-100 p-1.5 mr-1 rounded-lg text-gray-500 hover:text-red-400 transition-opacity"
                        on:click|stopPropagation={() => forgetAccount(item.key)}
                        aria-label={$t('library.delete')}
                        title={$t('library.delete')}
                      >
                        <Icon name="x" size={12} />
                      </button>
                    {/if}
                  </div>
                {/each}
              </div>
              <button
                class="w-full mt-1 flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-semibold text-gray-300 hover:bg-[#222] hover:text-white transition-colors"
                on:click={openAddAccount}
              >
                <span class="text-[#00ff88]"><Icon name="plus" size={14} /></span>
                <span>{$t('account.addAccount')}</span>
              </button>
            </div>

            <!-- Cikis yap (en altta) -->
            <div class="p-1.5">
              <button
                class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl text-xs font-semibold text-red-400 hover:bg-red-500/15 hover:text-red-300 transition-colors"
                on:click={doLogout}
              >
                <Icon name="logout" size={14} />
                <span>{$t('account.logout')}</span>
              </button>
            </div>
          </div>
        {/if}
      </div>
    {:else}
      <button
        class="btn-press px-4 py-1.5 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88]"
        on:click={() => loginOpen.set(true)}
      >
        {$t('account.loginMs')}
      </button>
    {/if}
    {#if isTauri}
      <div class="w-[136px] shrink-0" aria-hidden="true"></div>
    {/if}
  </div>
</header>

{#if isTauri}
  <div class="fixed top-0 right-0 z-[70] flex items-center h-11 bg-[#141414] border-l border-b border-[#222] rounded-bl-xl overflow-hidden shadow-lg select-none">
    <button
      class="w-12 h-full text-gray-300 hover:text-white hover:bg-[#222] transition-colors flex items-center justify-center"
      on:click={minWin}
      aria-label="Minimize"
    >
      <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
        <line x1="3" y1="8" x2="13" y2="8" />
      </svg>
    </button>
    <button
      class="w-12 h-full text-gray-300 hover:text-white hover:bg-[#222] transition-colors flex items-center justify-center"
      on:click={maxWin}
      aria-label={maximized ? 'Restore' : 'Maximize'}
    >
      {#if maximized}
        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <rect x="3" y="5" width="8" height="8" rx="1.4" />
          <path d="M5.5 5V4.2A1.2 1.2 0 0 1 6.7 3h5.1A1.2 1.2 0 0 1 13 4.2v5.1a1.2 1.2 0 0 1-1.2 1.2H11" />
        </svg>
      {:else}
        <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
          <rect x="3" y="3" width="10" height="10" rx="1.6" />
        </svg>
      {/if}
    </button>
    <button
      class="w-12 h-full text-gray-300 hover:bg-red-500 hover:text-gray-50 transition-colors flex items-center justify-center"
      on:click={closeWin}
      aria-label="Close"
    >
      <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
        <path d="M3.75 3.75 12.25 12.25M12.25 3.75 3.75 12.25" />
      </svg>
    </button>
  </div>
{/if}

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
