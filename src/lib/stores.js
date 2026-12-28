import { writable } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';

// Tauri icinde miyiz? (tarayici onizlemede invoke yok)
const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

// Görünüm: 'library' | 'profiles' | 'mods' | 'modpacks' | 'settings'
export const view = writable('library');

// Basit gorunum gecmisi (ust seritteki geri/ileri oklar icin)
export const histState = writable({ back: false, fwd: false });
const _histGo = (() => {
  let hist = ['library'];
  let hi = 0;
  let lock = false;
  view.subscribe((v) => {
    if (lock) return;
    hist = hist.slice(0, hi + 1);
    hist.push(v);
    if (hist.length > 30) hist.shift();
    hi = hist.length - 1;
    histState.set({ back: hi > 0, fwd: false });
  });
  return (d) => {
    const ni = hi + d;
    if (ni < 0 || ni >= hist.length) return;
    hi = ni;
    lock = true;
    view.set(hist[hi]);
    lock = false;
    histState.set({ back: hi > 0, fwd: hi < hist.length - 1 });
  };
})();
export function goBack() { _histGo(-1); }
export function goFwd() { _histGo(1); }

// Profiller: { id, name, version, loader, createdAt, server, playMinutes }
export const profiles = writable([]);
export const profilesError = writable('');

// Rust Profile -> arayuz modeli (tek yerden, event/icin de kullanilir)
export function mapProfile(p) {
    return {
        id: p.id,
        name: p.name,
        version: p.version,
        loader: p.loader,
        createdAt: p.created_at,
        loader_version: p.loader_version ?? null,
        server: p.server ?? null,
        playMinutes: p.play_minutes ?? 0,
        lastPlayed: p.last_played ?? null
    };
}

// Bir profilin arayuz kopyasini guncelle (game-exit eventi vb.)
export function mergeProfile(p) {
    profiles.update((list) => list.map((x) => (x.id === p.id ? mapProfile(p) : x)));
}

// Calisan oyunlar: { [profileId]: true }
export const runningIds = writable({});

// Basit toast bildirimi: { text, kind: 'ok' | 'crash' }
export const toast = writable(null);
let toastTimer = null;
export function showToast(text, kind = 'ok') {
    toast.set({ text, kind });
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toast.set(null), kind === 'crash' ? 10000 : 6000);
}

export async function loadProfiles() {
    if (!isTauri) return;
    try {
        const list = await invoke('list_profiles');
        profiles.set(list.map(mapProfile));
        profilesError.set('');
    } catch (e) {
        profilesError.set(String(e));
    }
}

export async function addProfile(p) {
    if (!isTauri) {
        // tarayici onizleme: bellek ici
        profiles.update((list) => [...list, { ...p, id: crypto.randomUUID(), createdAt: Date.now() }]);
        return;
    }
    try {
        const created = await invoke('create_profile', {
            input: { name: p.name, version: p.version, loader: p.loader }
        });
        profiles.update((list) => [...list, mapProfile(created)]);
        profilesError.set('');
    } catch (e) {
        profilesError.set(String(e));
    }
}

export async function removeProfile(id) {
    if (!isTauri) {
        profiles.update((list) => list.filter((p) => p.id !== id));
        return;
    }
    try {
        await invoke('delete_profile', { id });
        profiles.update((list) => list.filter((p) => p.id !== id));
        profilesError.set('');
    } catch (e) {
        profilesError.set(String(e));
    }
}

export async function editProfile(p) {
    if (!isTauri) {
        profiles.update((list) => list.map((x) => (x.id === p.id ? { ...x, ...p } : x)));
        return;
    }
    try {
        const updated = await invoke('update_profile', {
            input: { id: p.id, name: p.name, version: p.version, loader: p.loader, server: p.server ?? null }
        });
        profiles.update((list) => list.map((x) => (x.id === updated.id ? mapProfile(updated) : x)));
        profilesError.set('');
    } catch (e) {
        profilesError.set(String(e));
    }
}

// Hesap: { name, uuid?, token?, type: 'offline' | 'microsoft' }
export const account = writable(null);
export const authBusy = writable(false);
export const authError = writable('');
// Secili ornek (detay ekrani icin)
export const selectedInstance = writable(null);

// Giris modalini sag panelden de acabilmek icin paylasilan durum
export const loginOpen = writable(false);

// Ornek olusturma modali (Kutuphane + Profiller'den acilir)
export const createOpen = writable(false);

// Mods aramasina disaridan sorgu tasima (olusturma modali aramasi)
export const modSearchQuery = writable('');

// Sunucu detayi acikken kabuk uyumu (logo kayar, menü yazilari gizlenir)
export const serverFocus = writable(null);
export const serverBackReq = writable(0);

export function openInstance(p) {
    selectedInstance.set(p);
    view.set('instance');
}
// Ayarlar overlay penceresi
export const settingsOpen = writable(false);

// --- Yerel arayuz tercihleri (localStorage) ---
function storedPref(key, fallback) {
    try {
        const v = localStorage.getItem(key);
        return v === null ? fallback : v;
    } catch {
        return fallback;
    }
}

function persistPref(key, value) {
    try {
        localStorage.setItem(key, value);
    } catch {}
}

// Tema: 'dark' | 'light' | 'oled' | 'system'
export const theme = writable(storedPref('fanet-theme', 'system'));
function applyTheme(v) {
    if (typeof document === 'undefined') return;
    const resolved = v === 'system'
        ? (window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark')
        : v;
    document.documentElement.dataset.theme = resolved;
}
let currentTheme = 'system';
theme.subscribe((v) => {
    currentTheme = v;
    persistPref('fanet-theme', v);
    applyTheme(v);
});
if (typeof window !== 'undefined' && window.matchMedia) {
    window.matchMedia('(prefers-color-scheme: light)').addEventListener('change', () => {
        if (currentTheme === 'system') applyTheme('system');
    });
}

// Hareketi azalt (animasyonlari kapat)
export const reducedMotion = writable(storedPref('fanet-reduced-motion', '0') === '1');
reducedMotion.subscribe((v) => {
    persistPref('fanet-reduced-motion', v ? '1' : '0');
    if (typeof document !== 'undefined') {
        document.documentElement.dataset.reducedMotion = v ? '1' : '0';
    }
});

// Sag panel (Playing as + News) gorunurlugu
export const showNews = writable(storedPref('fanet-shownews', '1') === '1');
showNews.subscribe((v) => persistPref('fanet-shownews', v ? '1' : '0'));

// Surum listelerinde snapshot'lari goster
export const showSnapshots = writable(storedPref('fanet-snapshots', '0') === '1');
showSnapshots.subscribe((v) => persistPref('fanet-snapshots', v ? '1' : '0'));

// Silmeden once onay sor
export const confirmDelete = writable(storedPref('fanet-confirmdel', '1') === '1');
confirmDelete.subscribe((v) => persistPref('fanet-confirmdel', v ? '1' : '0'));

// Ilk acilis sihirbazi tamamlandi mi
export const setupDone = writable(storedPref('fanet-setup-done', '0') === '1');
setupDone.subscribe((v) => persistPref('fanet-setup-done', v ? '1' : '0'));

export function mockLogin(name) {
    account.set({ name: name || 'Oyuncu', type: 'offline', loginAt: Date.now() });
}

export async function msLogin() {
    if (!isTauri) return;
    authBusy.set(true);
    authError.set('');
    try {
        const st = await invoke('ms_login', { clientId: null });
        if (st.signed_in) {
            account.set({ name: st.name, uuid: st.uuid, type: 'microsoft', loginAt: Date.now() });
        }
    } catch (e) {
        authError.set(String(e));
    } finally {
        authBusy.set(false);
    }
}

export async function legacyLoginUrl() {
    if (!isTauri) return;
    authError.set('');
    try {
        await invoke('legacy_login_url');
        return true;
    } catch (e) {
        authError.set(String(e));
        return false;
    }
}

export async function legacyLogin(code) {
    if (!isTauri) return;
    authBusy.set(true);
    authError.set('');
    try {
        const st = await invoke('legacy_login', { codeInput: code });
        if (st.signed_in) {
            account.set({ name: st.name, uuid: st.uuid, type: 'microsoft', loginAt: Date.now() });
        }
    } catch (e) {
        authError.set(String(e));
    } finally {
        authBusy.set(false);
    }
}

export async function refreshAuth() {
    if (!isTauri) return;
    try {
        const st = await invoke('auth_status');
        if (st.signed_in) {
            account.set({ name: st.name, uuid: st.uuid, type: 'microsoft', loginAt: Date.now() });
        }
    } catch {}
}

export async function logout() {
    if (isTauri) {
        try { await invoke('ms_logout'); } catch {}
    }
    account.set(null);
}

// Ayarlar (Beta adim 1): RAM / JVM / java yolu, Rust tarafinda settings.json
export const settings = writable({ min_ram_mb: 1024, max_ram_mb: 4096, jvm_args: '', java_path: '', close_on_launch: false, client_id: '', cf_api_key: '', discord_app_id: '' });
export const javas = writable([]);
export const settingsError = writable('');

export async function loadSettings() {
    if (!isTauri) return;
    try {
        const s = await invoke('get_settings');
        settings.set(s);
        settingsError.set('');
    } catch (e) {
        settingsError.set(String(e));
    }
}

export async function saveSettings(s) {
    if (!isTauri) {
        settings.set(s);
        return;
    }
    try {
        await invoke('save_settings', { settings: s });
        settings.set(s);
        settingsError.set('');
    } catch (e) {
        settingsError.set(String(e));
    }
}

export async function loadJavas() {
    if (!isTauri) return;
    try {
        javas.set(await invoke('detect_java'));
    } catch {
        javas.set([]);
    }
}

export async function launchProfile(p, username) {
    // MS oturumu varsa gercek uuid/token, yoksa offline degerler
    let sess = { uuid: null, token: null, user_type: 'mojang' };
    try {
        sess = await invoke('launch_session', { username });
    } catch {}
    const res = await invoke('launch_game', {
        req: {
            profile_id: p.id,
            profile_name: p.name,
            version: p.version,
            loader: p.loader,
            loader_version: p.loader_version ?? null,
            server: p.server ?? null,
            username,
            uuid: sess.uuid,
            token: sess.token,
            user_type: sess.user_type
        }
    });
    runningIds.update((r) => ({ ...r, [p.id]: true }));
    return res;
}
