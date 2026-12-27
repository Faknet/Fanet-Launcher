<script>
  // 3D deri onizleme (skinview3d): yalnizca yatay dondurme.
  import { onMount } from 'svelte';
  import { SkinViewer } from 'skinview3d';

  export let skin = null; // doku URL'si (http/data)
  export let cape = null;
  export let model = 'auto-detect'; // | 'default' | 'slim'
  export let width = 220;
  export let height = 320;
  export let onError = () => {};

  let canvas = null;
  let viewer = null;
  let loaded = { skin: null, cape: null, model: null };

  onMount(() => {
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

  $: if (viewer && (skin !== loaded.skin || model !== loaded.model)) {
    loaded = { skin, cape: loaded.cape, model };
    if (skin) {
      const r = viewer.loadSkin(skin, { model });
      if (r?.catch) r.catch(() => onError('skin'));
    } else viewer.resetSkin();
  }
  $: if (viewer && cape !== loaded.cape) {
    loaded = { skin: loaded.skin, cape, model: loaded.model };
    if (cape) {
      const r = viewer.loadCape(cape);
      if (r?.catch) r.catch(() => onError('cape'));
    } else viewer.resetCape();
  }
</script>

<canvas bind:this={canvas} style="width: {width}px; height: {height}px; cursor: grab;"></canvas>
