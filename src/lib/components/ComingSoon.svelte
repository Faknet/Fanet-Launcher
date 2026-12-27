<script>
  import { t } from '../i18n/index.js';
  import Icon from './Icon.svelte';
</script>

<div class="anim-rise flex flex-col items-center justify-center h-full text-center p-12">
  <div class="w-16 h-16 rounded-xl bg-[#1a1a1a] border border-[#2a2a2a] text-gray-500 flex items-center justify-center mb-6">
    <Icon name="package" size={30} />
  </div>
  <h2 class="text-2xl font-bold text-white mb-3">{$t('common.comingSoon')}</h2>
  <p class="text-gray-400 max-w-md">{$t('common.comingSoonDesc')}</p>
</div>
