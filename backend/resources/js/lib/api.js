// Klien API dashboard bersama: satu-satunya jalur fetch mutasi
// panel admin (HR, workflow, lifecycle, survei, unggah).
//
// Kontrak CSRF (selaras server, jangan ubah sepihak):
// - Cookie XSRF-TOKEN diterbitkan grup web framework (non-HttpOnly,
//   nilai ter-URL-encode di document.cookie).
// - Mutasi mengirim header X-XSRF-TOKEN = nilai cookie yang
//   di-decodeURIComponent — persis cara @inertiajs/core membaca
//   cookie yang sama untuk rute web, dan nilai yang dibandingkan
//   server (request.cookie) dengan header double-submit.
// - TIDAK mengirim X-CSRF-TOKEN dari meta csrf-token: meta di
//   dokumen awal menjadi stale sesudah login/rotasi sesi/navigasi
//   SPA (head tidak dimuat ulang), dan framework membaca header
//   itu sebagai token sesi polos — nilai stale/terenkripsi di sana
//   justru menggagalkan pemeriksaan sebelum X-XSRF-TOKEN dibaca.
// - Token dibaca segar dari cookie pada SETIAP permintaan, tidak
//   pernah disimpan di variabel modul/state.
// - Bila server tetap menjawab 419 / 403 csrf_mismatch (sesi
//   berotasi di tab lain, halaman dibuka sebelum login), cookie
//   disegarkan lewat GET halaman web lalu mutasi diulang SEKALI
//   dengan token baru. Gagal kedua kali diteruskan apa adanya.

export function csrfToken() {
    const match = document.cookie.match(/(?:^|;\s*)XSRF-TOKEN=([^;]+)/);
    if (!match) return null;
    try {
        return decodeURIComponent(match[1]);
    } catch {
        return match[1];
    }
}

export function csrfHeaders() {
    const token = csrfToken();
    return token ? { 'X-XSRF-TOKEN': token } : {};
}

let refreshPromise = null;

// Segarkan cookie XSRF-TOKEN dari sesi saat ini. GET /admin/login
// melewati grup web (middleware sesi + CSRF framework menerbitkan
// cookie baru) dan tidak mengubah data. Hasilnya diabaikan selain
// Set-Cookie; kegagalan jaringan tidak menggagalkan pemanggil.
export function refreshCsrf() {
    if (!refreshPromise) {
        refreshPromise = fetch('/admin/login', {
            credentials: 'same-origin',
            headers: { Accept: 'text/html', 'X-Requested-With': 'XMLHttpRequest' },
        }).catch(() => null).finally(() => { refreshPromise = null; });
    }
    return refreshPromise;
}

export function isCsrfFailure(status, body) {
    return status === 419
        || (status === 403 && body?.code === 'csrf_mismatch');
}

export function serverMessage(body, status) {
    if (body?.errors && typeof body.errors === 'object') {
        const parts = Object.values(body.errors).flat().filter(Boolean);
        if (parts.length) return parts.join(' ');
    }
    if (body?.message) return body.message;
    if (status === 419) return 'Token CSRF kedaluwarsa. Muat ulang halaman lalu coba lagi.';
    if (status === 401) return 'Sesi admin berakhir. Masuk ulang.';
    if (status === 403) return 'Peran akun ini tidak berhak melakukan aksi tersebut.';
    if (status === 429) return 'Terlalu banyak percobaan. Tunggu sebentar lalu coba lagi.';
    return `Server menjawab ${status}.`;
}

// Cache GET opsi picker (/api/hr/options): diminta hampir semua
// halaman HR untuk dropdown karyawan/divisi/kantor. TTL 60 detik +
// dedupe permintaan bersamaan; dibuang setiap mutasi berhasil agar
// pilihan tidak basi sesudah data berubah. Data tabel TIDAK di-cache.
const OPTIONS_TTL_MS = 60000;
let optionsCache = null; // { at, value }
let optionsInflight = null;

// fetch JSON same-origin. Mengembalikan { res, body }; melempar
// hanya pada kegagalan jaringan. Mutasi tanpa cookie XSRF
// menyegarkan cookie dulu (halaman dibuka sebelum login), dan
// kegagalan CSRF diulang sekali sesudah refresh.
export async function apiFetch(path, options = {}, retried = false) {
    const method = options.method ?? 'GET';
    const cacheable = method === 'GET' && path === '/api/hr/options';
    if (cacheable && optionsCache
        && Date.now() - optionsCache.at < OPTIONS_TTL_MS) {
        return optionsCache.value;
    }
    if (cacheable && optionsInflight) return optionsInflight;
    const run = apiFetchUncached(path, options, retried);
    if (cacheable) {
        optionsInflight = run.then((value) => {
            if (value.res?.ok) optionsCache = { at: Date.now(), value };
            return value;
        }).finally(() => { optionsInflight = null; });
        return optionsInflight;
    }
    return run;
}

async function apiFetchUncached(path, options = {}, retried = false) {
    const method = options.method ?? 'GET';
    const mutating = !['GET', 'HEAD', 'OPTIONS'].includes(method);
    if (mutating && !csrfToken()) await refreshCsrf();
    const headers = { Accept: 'application/json', 'X-Requested-With': 'XMLHttpRequest' };
    if (mutating) {
        if (options.body !== undefined && !(options.body instanceof FormData)) {
            headers['Content-Type'] = 'application/json';
        }
        Object.assign(headers, csrfHeaders());
    }
    const res = await fetch(path, {
        credentials: 'same-origin',
        ...options,
        method,
        headers: { ...headers, ...(options.headers ?? {}) },
    });
    let body = null;
    try { body = await res.json(); } catch { /* bukan JSON */ }
    if (mutating && !retried && isCsrfFailure(res.status, body)) {
        await refreshCsrf();
        return apiFetchUncached(path, options, true);
    }
    if (mutating && res.ok) optionsCache = null;
    return { res, body };
}

// Pembungkus { ok, res, body, message } untuk halaman yang tidak
// perlu membedakan status HTTP sendiri.
export async function apiJson(path, options = {}) {
    try {
        const { res, body } = await apiFetch(path, options);
        return {
            ok: res.ok,
            res,
            body,
            message: res.ok
                ? (body?.message ?? '')
                : (res.status === 404 || res.status === 501
                    ? 'Endpoint ini belum tersedia di server; perubahan tidak tersimpan.'
                    : serverMessage(body, res.status)),
        };
    } catch {
        return {
            ok: false,
            res: null,
            body: null,
            message: 'Tidak bisa menghubungi server. Periksa koneksi lalu coba lagi.',
        };
    }
}

export function apiGet(path) {
    return apiJson(path);
}

export function apiPost(path, payload) {
    return apiJson(path, { method: 'POST', body: JSON.stringify(payload ?? {}) });
}
