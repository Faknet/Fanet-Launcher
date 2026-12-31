<script>
  // 3D deri onizleme (skinview3d): interactive=true -> yatay dondurulebilir 3D,
  // interactive=false -> tek kare PNG foto (WebGL aninda kapanir, dondurulemez).
  import { onMount } from 'svelte';
  import { SkinViewer } from 'skinview3d';

  export let skin = null; // doku URL'si (http/data)
  export let cape = null;
  export let model = 'auto-detect'; // | 'default' | 'slim'
  export let width = 220;
  export let height = 320;
  export let interactive = true;
  export let onError = () => {};

  let canvas = null;
  let viewer = null;
  let loaded = { skin: null, cape: null, model: null };
  let snapshot = '';
  let snapGen = 0;

  async function renderSnapshot(src, mod, w, h) {
    const gen = ++snapGen;
    if (!src) {
      snapshot = '';
      return;
    }
    const off = document.createElement('canvas');
    let v = null;
    try {
      v = new SkinViewer({
        canvas: off,
        width: w,
        height: h,
        renderPaused: true,
        preserveDrawingBuffer: true,
        enableControls: false
      });
      await v.loadSkin(src, { model: mod });
      v.render();
      const url = off.toDataURL('image/png');
      if (gen === snapGen) snapshot = url;
    } catch {
      if (gen === snapGen) onError('skin');
    } finally {
      v?.dispose();
    }
  }

  onMount(() => {
    if (!interactive) return;
    viewer = new SkinViewer({ canvas, width, height });
    viewer.controls.enablePan = false;
    viewer.controls.enableZoom = false;
    // Sadece yatay dondurme: kutup acisini kilitle
    viewer.controls.minPolarAngle = Math.PI / 2;
    viewer.controls.maxPolarAngle = Math.PI / 2;
    return () => {
      viewer?.dispose();
      viewer = null;
    };
  });

  $: if (!interactive && typeof document !== 'undefined') {
    if (skin !== loaded.skin || model !== loaded.model) {
      loaded = { skin, cape: null, model };
      renderSnapshot(skin, model, width, height);
    }
  }

  $: if (interactive && viewer && (skin !== loaded.skin || model !== loaded.model)) {
    loaded = { skin, cape: loaded.cape, model };
    if (skin) {
      const r = viewer.loadSkin(skin, { model });
      if (r?.catch) r.catch(() => onError('skin'));
    } else viewer.resetSkin();
  }
  $: if (interactive && viewer && cape !== loaded.cape) {
    loaded = { skin: loaded.skin, cape, model: loaded.model };
    if (cape) {
      const r = viewer.loadCape(cape);
      if (r?.catch) r.catch(() => onError('cape'));
    } else viewer.resetCape();
  }
</script>

{#if interactive}
  <canvas bind:this={canvas} style="width: {width}px; height: {height}px; cursor: grab;"></canvas>
{:else if snapshot}
  <img
    src={snapshot}
    alt=""
    draggable="false"
    class="pointer-events-none select-none object-contain"
    style="width: {width}px; height: {height}px;"
  />
{:else}
  <div style="width: {width}px; height: {height}px;"></div>
{/if}
