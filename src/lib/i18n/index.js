import { writable, derived } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
import { tr } from './tr.js';
import { en } from './en.js';
import { de } from './de.js';
import { es } from './es.js';

const dicts = { tr, en, de, es };
export const langLabels = { tr: 'TR', en: 'EN', de: 'DE', es: 'ES' };
const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

function detectLang() {
    try {
        const saved = localStorage.getItem('fanet-lang');
        if (saved && dicts[saved]) return saved;
    } catch {}
    const nav = ((navigator.languages && navigator.languages[0]) || navigator.language || 'en').toLowerCase();
    if (nav.startsWith('tr')) return 'tr';
    if (nav.startsWith('de')) return 'de';
    if (nav.startsWith('es')) return 'es';
    return 'en';
}

export const lang = writable(detectLang());

function syncTray(l) {
    if (!isTauri) return;
    const d = dicts[l] || tr;
    invoke('set_tray_lang', {
        openLabel: d['tray.open'] ?? tr['tray.open'],
        quitLabel: d['tray.quit'] ?? tr['tray.quit']
    }).catch(() => {});
}

lang.subscribe((l) => {
    try { localStorage.setItem('fanet-lang', l); } catch {}
    if (typeof document !== 'undefined') document.documentElement.lang = l;
    syncTray(l);
});

export const t = derived(lang, ($lang) => {
    const dict = dicts[$lang] || tr;
    return (key) => dict[key] ?? tr[key] ?? key;
});

export function setLang(l) {
    if (dicts[l]) lang.set(l);
}
