import { writable, derived } from 'svelte/store';
import { tr } from './tr.js';
import { en } from './en.js';
import { de } from './de.js';
import { es } from './es.js';

const dicts = { tr, en, de, es };
export const langLabels = { tr: 'TR', en: 'EN', de: 'DE', es: 'ES' };

function detectLang() {
    try {
        const saved = localStorage.getItem('fanet-lang');
        if (saved && dicts[saved]) return saved;
    } catch {}
    const nav = (navigator.language || 'tr').toLowerCase();
    if (nav.startsWith('en')) return 'en';
    if (nav.startsWith('de')) return 'de';
    if (nav.startsWith('es')) return 'es';
    return 'tr';
}

export const lang = writable(detectLang());

lang.subscribe((l) => {
    try { localStorage.setItem('fanet-lang', l); } catch {}
    if (typeof document !== 'undefined') document.documentElement.lang = l;
});

export const t = derived(lang, ($lang) => {
    const dict = dicts[$lang] || tr;
    return (key) => dict[key] ?? tr[key] ?? key;
});

export function setLang(l) {
    if (dicts[l]) lang.set(l);
}
