<script>
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { account, loginOpen } from '../stores.js';
  import { t } from '../i18n/index.js';
  import Icon from '../components/Icon.svelte';
  import SkinViewer from '../components/SkinViewer.svelte';

  const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

  let skins = [];
  let paths = {}; // id -> asset URL
  let cape = null;
  let selectedId = null;
  let busy = false;
  let msg = '';
  let msgOk = false;
  let confirmDel = null;
  let editing = null; // { id, variant }
  let editBusy = false;

  $: active = skins.find((s) => s.active) ?? null;
  $: shown = skins.find((s) => s.id === selectedId) ?? active;
  $: shownUrl = shown && paths[shown.id];
  $: shownModel = shown ? (shown.variant === 'slim' ? 'slim' : 'default') : 'auto-detect';

  async function load() {
    if (!isTauri) return;
    try {
      skins = await invoke('list_skins');
    } catch {
      skins = [];
    }
    const p = {};
    for (const s of skins) {
      try {
        p[s.id] = await invoke('skin_image', { id: s.id });
      } catch {}
    }
    paths = p;
    try {
      cape = await invoke('active_cape');
    } catch {
      cape = null;
    }
  }

  onMount(() => { load(); });

  function say(text, ok = true) {
    msg = text;
    msgOk = ok;
  }

  async function addSkin() {
    if (!isTauri || busy) return;
    busy = true;
    try {
      const entry = await invoke('add_skin', { variant: 'classic' });
      selectedId = entry.id;
      await load();
    } catch (e) {
      if (String(e) !== 'iptal') say(String(e), false);
    } finally {
      busy = false;
    }
  }

  async function wear(id) {
    if (!isTauri || busy) return;
    busy = true;
    try {
      await invoke('wear_skin', { id });
      selectedId = id;
      await load();
    } catch (e) {
      say(String(e), false);
    } finally {
      busy = false;
    }
  }

  async function delSkin(id) {
    if (confirmDel !== id) {
      confirmDel = id;
      return;
    }
    confirmDel = null;
    try {
      await invoke('delete_skin', { id });
      if (selectedId === id) selectedId = null;
      await load();
    } catch (e) {
      say(String(e), false);
    }
  }

  function openEdit(s) {
    editing = { id: s.id, variant: s.variant };
    confirmDel = null;
  }

  async function replaceTexture() {
    if (!editing || editBusy) return;
    editBusy = true;
    try {
      await invoke('replace_skin', { id: editing.id });
      await load();
    } catch (e) {
      if (String(e) !== 'iptal') say(String(e), false);
    } finally {
      editBusy = false;
    }
  }

  async function saveEdit() {
    if (!editing || editBusy) return;
    editBusy = true;
    try {
      await invoke('set_skin_variant', { id: editing.id, variant: editing.variant });
      const cur = skins.find((s) => s.id === editing.id);
      if (cur?.active) await invoke('wear_skin', { id: editing.id });
      editing = null;
      await load();
    } catch (e) {
      say(String(e), false);
    } finally {
      editBusy = false;
    }
  }
</script>

<div class="p-6">
  <h2 class="text-xl font-bold text-white mb-5">{$t('skin.selector')}</h2>
  {#if !$account}
    <p class="text-sm text-gray-400 mb-4">{$t('skin.msOnly')}</p>
    <button
      class="btn-press px-4 py-2 bg-white text-black rounded-xl text-sm font-semibold hover:bg-[#00ff88]"
      on:click={() => loginOpen.set(true)}
    >
      {$t('account.loginMs')}
    </button>
  {:else if $account.type !== 'microsoft'}
    <p class="text-sm text-gray-400">{$t('skin.msOnly')}</p>
  {:else}
    <div class="flex gap-5 flex-wrap">
      <div class="shrink-0 text-center">
        {#if $account}
          <div class="text-sm font-mono text-gray-300 bg-[#1a1a1a] border border-[#2a2a2a] rounded-lg px-3 py-1.5 inline-block mb-2">{$account.name}</div>
        {/if}
        <div class="bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl overflow-hidden">
          {#if shownUrl}
            <SkinViewer
              skin={shownUrl}
              {cape}
              model={shownModel}
              width={240}
              height={340}
              onError={(what) => say(`3D yuklenemedi (${what})`, false)}
            />
          {:else}
            <div class="w-60 h-80 flex items-center justify-center text-gray-600 text-sm">{$t('skin.empty')}</div>
          {/if}
        </div>
        <div class="text-xs text-gray-500 mt-2">{$t('skin.dragRotate')}</div>
        {#if shown}
          <button
            class="btn-press mt-2 px-4 py-2 bg-[#1a1a1a] border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white inline-flex items-center gap-2"
            on:click={() => openEdit(shown)}
          >
            <Icon name="pencil" size={14} /> {$t('skin.editSkin')}
          </button>
        {/if}
        {#if msg}<p class="text-xs mt-2 {msgOk ? 'text-[#00ff88]' : 'text-red-400'}">{msg}</p>{/if}
      </div>
      <div class="flex-1 min-w-64 max-w-3xl">
        <h3 class="text-sm font-bold text-gray-300 mb-3">{$t('skin.saved')}</h3>
        {#if skins.length === 0}
          <p class="text-xs text-gray-500 mb-3">{$t('skin.empty')}</p>
        {/if}
        <div class="grid grid-cols-2 md:grid-cols-3 gap-3">
          <button
            class="btn-press min-h-44 bg-[#1a1a1a] border border-dashed border-[#3a3a3a] rounded-xl p-4 flex flex-col items-center justify-center gap-1.5 text-gray-400 hover:border-[#00ff88] hover:text-white disabled:opacity-50"
            disabled={busy}
            on:click={addSkin}
          >
            <Icon name="plus" size={22} />
            <span class="text-sm font-bold text-white">{$t('skin.addSkin')}</span>
            <span class="text-[11px]">PNG</span>
          </button>
          {#each skins as s (s.id)}
            <div
              class="relative bg-[#1a1a1a] border rounded-xl overflow-hidden group
                {s.active ? 'border-[#3a3a3a]' : 'border-[#2a2a2a] hover:border-[#3a3a3a]'}"
            >
              <button class="w-full text-left" on:click={() => wear(s.id)} title={s.variant}>
                {#if paths[s.id]}
                  <SkinViewer skin={paths[s.id]} model={s.variant === 'slim' ? 'slim' : 'default'} width={140} height={170} />
                {:else}
                  <div class="w-full h-40 flex items-center justify-center text-gray-600 text-xs">…</div>
                {/if}
              </button>
              {#if s.active}
                <span class="absolute top-2 right-2 w-6 h-6 rounded-full bg-white text-black flex items-center justify-center">
                  <Icon name="check" size={13} />
                </span>
                <div class="absolute bottom-2 left-2 right-2 opacity-0 group-hover:opacity-100 transition-opacity">
                  <button
                    class="btn-press w-full px-3 py-1.5 bg-[#00ff88] text-black rounded-lg text-xs font-bold"
                    on:click={() => openEdit(s)}
                  >
                    {$t('skin.editSkin')}
                  </button>
                </div>
              {:else}
                <div class="absolute bottom-2 left-2 right-2 opacity-0 group-hover:opacity-100 transition-opacity flex gap-1.5">
                  <button
                    class="btn-press flex-1 px-3 py-1.5 bg-[#00ff88] text-black rounded-lg text-xs font-bold"
                    on:click={() => openEdit(s)}
                  >
                    {$t('skin.editSkin')}
                  </button>
                  <button
                    class="btn-press px-3 py-1.5 {confirmDel === s.id ? 'bg-red-500 text-white' : 'bg-[#2a2a2a] text-red-400'} rounded-lg text-xs font-bold"
                    on:click={() => delSkin(s.id)}
                    title={$t('library.delete')}
                  >
                    <Icon name="trash" size={13} />
                  </button>
                </div>
              {/if}
            </div>
          {/each}
        </div>
      </div>
    </div>
  {/if}
</div>

{#if editing}
  {@const es = skins.find((s) => s.id === editing.id)}
  <div class="fixed inset-0 bg-black/70 backdrop-blur-sm flex items-center justify-center z-50 anim-fade p-4" on:click={() => (editing = null)}>
    <div class="anim-modal bg-[#141414] border border-[#2a2a2a] rounded-xl w-[36rem] max-w-[94vw] max-h-[88vh] overflow-y-auto shadow-2xl" on:click|stopPropagation>
      <div class="flex items-center justify-between px-6 py-4 border-b border-[#2a2a2a]">
        <h3 class="text-white font-bold text-lg">{$t('skin.editing')}</h3>
        <button class="btn-press w-8 h-8 rounded-full bg-[#0a0a0a] text-gray-400 hover:text-white flex items-center justify-center" on:click={() => (editing = null)} aria-label="Close">
          <Icon name="x" size={14} />
        </button>
      </div>
      <div class="flex gap-6 px-6 py-5 flex-wrap">
        <div class="shrink-0 mx-auto">
          {#if es && paths[es.id]}
            <SkinViewer skin={paths[es.id]} {cape} model={editing.variant === 'slim' ? 'slim' : 'default'} width={200} height={280} />
          {/if}
          <div class="text-xs text-gray-500 mt-2 text-center">{$t('skin.dragRotate')}</div>
        </div>
        <div class="flex-1 min-w-52">
          <h4 class="text-white text-sm font-bold mb-2">{$t('skin.texture')}</h4>
          <button
            class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white flex items-center gap-2 disabled:opacity-50 mb-5"
            disabled={editBusy}
            on:click={replaceTexture}
          >
            <Icon name="upload" size={15} /> {$t('skin.replace')}
          </button>
          <h4 class="text-white text-sm font-bold mb-2">{$t('skin.armStyle')}</h4>
          <div class="flex gap-4 mb-6">
            {#each [['classic', $t('skin.wide')], ['slim', $t('skin.slim')]] as [v, label]}
              <button class="flex items-center gap-2 text-sm {editing.variant === v ? 'text-white font-bold' : 'text-gray-400'}" on:click={() => (editing = { ...editing, variant: v })}>
                <span class="w-4 h-4 rounded-full border flex items-center justify-center {editing.variant === v ? 'border-[#00ff88]' : 'border-gray-500'}">
                  {#if editing.variant === v}<span class="w-2 h-2 rounded-full bg-[#00ff88]"></span>{/if}
                </span>
                {label}
              </button>
            {/each}
          </div>
          <div class="flex justify-end gap-2">
            <button
              class="btn-press px-4 py-2 border border-[#2a2a2a] rounded-xl text-sm text-white hover:border-white"
              on:click={() => (editing = null)}
            >
              {$t('library.cancel')}
            </button>
            <button
              class="btn-press px-5 py-2 bg-[#00ff88] text-black rounded-xl text-sm font-bold hover:brightness-110 disabled:opacity-50"
              disabled={editBusy}
              on:click={saveEdit}
            >
              {$t('skin.saveSkin')}
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
{/if}
