import { writable, get } from 'svelte/store';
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
export const profilesLoaded = writable(!isTauri);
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

// Surum kurulum durumu ve profil indirme ilerlemesi (tum gorunumler arasi ortak)
export const installedVersions = writable({});
// { [profileId]: { phase, done, total, pct, stage: 'downloading' | 'morphing' } }
export const instanceDl = writable({});

const activeVersionDls = new Map(); // version -> Promise<void>
const activeProfileDls = new Set(); // profileId
const checkedVersionSet = new Set();

export function onDlProgress(payload) {
    const { version, phase, done, total, pct: rawPct } = payload || {};
    if (!version) return;
    if (phase === 'done') {
        installedVersions.update((m) => ({ ...m, [version]: true }));
    }
    const curProfiles = get(profiles) || [];
    instanceDl.update((map) => {
        let changed = false;
        const next = { ...map };
        for (const [pid, st] of Object.entries(map)) {
            if (st.stage !== 'downloading') continue;
            const prof = curProfiles.find((x) => x.id === pid);
            if (!prof || prof.version !== version) continue;
            const hasLoader = prof.loader !== 'vanilla' && !prof.loader_version;
            const base = typeof rawPct === 'number' ? rawPct : 0;
            const scaled = hasLoader
                ? Math.round(4 + base * 0.86)
                : Math.round(4 + base * 0.94);
            const pct = Math.max(st.pct || 0, Math.min(hasLoader ? 90 : 98, scaled));
            next[pid] = { ...st, phase, done, total, pct };
            changed = true;
        }
        return changed ? next : map;
    });
}

export async function checkVersionInstalled(version) {
    if (!isTauri || !version || checkedVersionSet.has(version)) return;
    checkedVersionSet.add(version);
    try {
        const st = await invoke('install_status', { version });
        installedVersions.update((m) => ({ ...m, [version]: !!st.installed }));
    } catch {
        checkedVersionSet.delete(version);
    }
}

async function ensureVersionDownloaded(version) {
    if (activeVersionDls.has(version)) {
        return activeVersionDls.get(version);
    }
    const job = (async () => {
        const entry = await invoke('resolve_version', { version });
        await invoke('download_minecraft', { version, manifestUrl: entry.url });
        installedVersions.update((m) => ({ ...m, [version]: true }));
    })();
    activeVersionDls.set(version, job);
    try {
        await job;
    } finally {
        activeVersionDls.delete(version);
    }
}

export async function downloadInstance(p, { silent = true } = {}) {
    if (!isTauri || !p?.id || !p?.version) return false;
    if (activeProfileDls.has(p.id)) return true;
    activeProfileDls.add(p.id);
    const needLoader = p.loader !== 'vanilla' && !p.loader_version;
    try {
        let alreadyInstalled = !!get(installedVersions)[p.version];
        if (!alreadyInstalled) {
            try {
                const st = await invoke('install_status', { version: p.version });
                alreadyInstalled = !!st.installed;
                installedVersions.update((m) => ({ ...m, [p.version]: alreadyInstalled }));
            } catch {}
        }
        if (alreadyInstalled && !needLoader) {
            return true;
        }

        instanceDl.update((m) => ({
            ...m,
            [p.id]: {
                phase: alreadyInstalled ? 'loader' : 'client',
                done: 0,
                total: 1,
                pct: alreadyInstalled ? 35 : 5,
                stage: 'downloading'
            }
        }));

        if (!alreadyInstalled) {
            await ensureVersionDownloaded(p.version);
        }

        if (needLoader) {
            instanceDl.update((m) => ({
                ...m,
                [p.id]: {
                    phase: 'loader',
                    done: 0,
                    total: 1,
                    pct: Math.max(m[p.id]?.pct || 0, 92),
                    stage: 'downloading'
                }
            }));
            const updated = await invoke('install_loader', { profileId: p.id });
            mergeProfile(updated);
        }

        // Bar %100'e tam dolsun, ardindan iki taraftan kuculup Play ikonuna donussun
        instanceDl.update((m) => ({
            ...m,
            [p.id]: { phase: 'done', done: 1, total: 1, pct: 100, stage: 'downloading' }
        }));
        const rm = get(reducedMotion);
        if (!rm) {
            await new Promise((r) => setTimeout(r, 200));
            instanceDl.update((m) => ({
                ...m,
                [p.id]: { phase: 'done', done: 1, total: 1, pct: 100, stage: 'morphing' }
            }));
            await new Promise((r) => setTimeout(r, 560));
        }
        instanceDl.update((m) => {
            const n = { ...m };
            delete n[p.id];
            return n;
        });
        return true;
    } catch (e) {
        instanceDl.update((m) => {
            const n = { ...m };
            delete n[p.id];
            return n;
        });
        if (!silent) throw e;
        showToast(`${p.name}: ${e}`, 'crash');
        return false;
    } finally {
        activeProfileDls.delete(p.id);
    }
}

// Basit toast bildirimi: { text, kind: 'ok' | 'crash' }
export const toast = writable(null);
let toastTimer = null;
export function showToast(text, kind = 'ok') {
    toast.set({ text, kind });
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => toast.set(null), kind === 'crash' ? 10000 : 6000);
}

export async function loadProfiles() {
    if (!isTauri) {
        profilesLoaded.set(true);
        return;
    }
    try {
        const list = await invoke('list_profiles');
        profiles.set(list.map(mapProfile));
        profilesError.set('');
    } catch (e) {
        profilesError.set(String(e));
    } finally {
        profilesLoaded.set(true);
    }
}

export async function addProfile(p) {
    if (!isTauri) {
        // tarayici onizleme: bellek ici
        const local = { ...p, id: crypto.randomUUID(), createdAt: Date.now() };
        profiles.update((list) => [...list, local]);
        return local;
    }
    try {
        const created = await invoke('create_profile', {
            input: { name: p.name, version: p.version, loader: p.loader }
        });
        const mapped = mapProfile(created);
        profiles.update((list) => [...list, mapped]);
        profilesError.set('');
        // Yeni olusturulan ornegi arka planda otomatik indir
        downloadInstance(mapped);
        return mapped;
    } catch (e) {
        profilesError.set(String(e));
        return null;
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

// Sunucu listesi ve kart ozetleri onbellegi (sekme degisince yeniden tarama/flash olmaz)
export const serverCache = writable({
    loaded: false,
    servers: [],
    running: {},
    installed: {},
    eulas: {},
    addrs: {},
    stats: {},
    icons: {}
});

export function openInstance(p) {
    selectedInstance.set(p);
    view.set('instance');
}
// Ayarlar overlay penceresi ve hedef sekmesi
export const settingsOpen = writable(false);
export const settingsSection = writable('appearance');
export function openSettings(section = 'appearance') {
    settingsSection.set(section);
    settingsOpen.set(true);
}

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

// Kayitli hesap listesi (token/sir icermez — yalnizca ad, tip ve uuid; MS sirri keyring'de)
function loadSavedAccounts() {
    try {
        const raw = localStorage.getItem('fanet-accounts');
        const arr = raw ? JSON.parse(raw) : [];
        return Array.isArray(arr) ? arr.filter((x) => x && x.name && x.type) : [];
    } catch {
        return [];
    }
}

export const savedAccounts = writable(loadSavedAccounts());
savedAccounts.subscribe((list) => {
    try { localStorage.setItem('fanet-accounts', JSON.stringify(list)); } catch {}
});

export function accountKey(a) {
    if (!a) return '';
    return `${a.type}:${String(a.uuid || a.name).toLowerCase()}`;
}

function rememberAccount(a) {
    if (!a?.name || !a?.type) return;
    const key = accountKey(a);
    const entry = { key, name: a.name, type: a.type, uuid: a.uuid || null };
    savedAccounts.update((list) => {
        const rest = list.filter((x) => x.key !== key);
        return [entry, ...rest].slice(0, 12);
    });
    persistPref('fanet-last-account', key);
}

export function forgetAccount(key) {
    savedAccounts.update((list) => list.filter((x) => x.key !== key));
    if (storedPref('fanet-last-account', '') === key) {
        persistPref('fanet-last-account', '');
    }
}

export function mockLogin(name) {
    const clean = (name || 'Oyuncu').trim() || 'Oyuncu';
    const acc = { name: clean, type: 'offline', loginAt: Date.now() };
    account.set(acc);
    rememberAccount(acc);
}

export async function msLogin() {
    if (!isTauri) return;
    authBusy.set(true);
    authError.set('');
    try {
        const st = await invoke('ms_login', { clientId: null });
        if (st.signed_in) {
            const acc = { name: st.name, uuid: st.uuid, type: 'microsoft', loginAt: Date.now() };
            account.set(acc);
            rememberAccount(acc);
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
            const acc = { name: st.name, uuid: st.uuid, type: 'microsoft', loginAt: Date.now() };
            account.set(acc);
            rememberAccount(acc);
        }
    } catch (e) {
        authError.set(String(e));
    } finally {
        authBusy.set(false);
    }
}

export async function switchAccount(entry) {
    if (!entry) return;
    if (entry.type === 'offline') {
        mockLogin(entry.name);
        return;
    }
    if (isTauri) {
        try {
            const st = await invoke('auth_status');
            if (st.signed_in && (!entry.uuid || st.uuid === entry.uuid || st.name === entry.name)) {
                const acc = { name: st.name, uuid: st.uuid, type: 'microsoft', loginAt: Date.now() };
                account.set(acc);
                rememberAccount(acc);
                return;
            }
        } catch {}
    }
    await msLogin();
}

export async function refreshAuth() {
    const lastKey = storedPref('fanet-last-account', '');
    if (isTauri) {
        try {
            const st = await invoke('auth_status');
            if (st.signed_in) {
                const msAcc = { name: st.name, uuid: st.uuid, type: 'microsoft', loginAt: Date.now() };
                // MS hesabini listede tut; son secilen offline hesap degilse MS'i aktif et
                const saved = get(savedAccounts);
                const lastOffline = lastKey.startsWith('offline:') && saved.find((x) => x.key === lastKey);
                if (lastOffline) {
                    const msKey = accountKey(msAcc);
                    savedAccounts.update((list) => {
                        if (list.some((x) => x.key === msKey)) return list;
                        return [...list, { key: msKey, name: msAcc.name, type: 'microsoft', uuid: msAcc.uuid }];
                    });
                    account.set({ name: lastOffline.name, type: 'offline', loginAt: Date.now() });
                } else {
                    account.set(msAcc);
                    rememberAccount(msAcc);
                }
                return;
            }
        } catch {}
    }
    if (lastKey.startsWith('offline:')) {
        const saved = get(savedAccounts).find((x) => x.key === lastKey);
        if (saved) {
            account.set({ name: saved.name, type: 'offline', loginAt: Date.now() });
        }
    }
}

export async function logout() {
    const cur = get(account);
    if (cur?.type === 'microsoft') {
        if (isTauri) {
            try { await invoke('ms_logout'); } catch {}
        }
        forgetAccount(accountKey(cur));
    }
    persistPref('fanet-last-account', '');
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
