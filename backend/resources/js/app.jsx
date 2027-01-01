import '@astryxdesign/core/reset.css';
import '@astryxdesign/core/astryx.css';
import '../css/app.css';
import { createInertiaApp, http } from '@inertiajs/react';
import { Theme, defineTheme } from '@astryxdesign/core/theme';
import { createRoot } from 'react-dom/client';
import { csrfToken, refreshCsrf } from './lib/api.js';

// Lazy per halaman: chunk HR tidak membebani login/dashboard.
const pages = import.meta.glob('./pages/**/*.jsx');

// Tema Astryx E-Absensi: token bawaan Astryx, mode terang mengikuti
// identitas panel (Threads-like light). Versi dipin di package.json.
// Dashboard belum mendukung mode gelap (token CSS panel terang);
// jangan setengah-setengah — mode tetap light sampai token gelap
// diaudit penuh.
const eAbsensiTheme = defineTheme({ name: 'e-absensi' });

// CSRF rute web (Inertia): @inertiajs/core membaca cookie
// XSRF-TOKEN segar pada tiap permintaan dan mengirimnya sebagai
// X-XSRF-TOKEN (di-decode). Yang dijaga di sini:
// 1. Mutasi tanpa cookie (halaman dibuka sebelum login, cookie
//    kedaluwarsa) menyegarkan cookie dulu dari grup web, agar
//    form pertama sesudah login tidak gagal 419.
// 2. Jawaban 419 (sesi berotasi di tab lain) menyegarkan cookie
//    lalu memuat ulang halaman SEKALI (jeda anti-loop 60 detik)
//    agar token, sesi, dan data yang tampil kembali selaras —
//    bukan modal error mentah framework.
http.onRequest(async (config) => {
    const method = String(config?.method ?? 'get').toLowerCase();
    if (!['get', 'head', 'options'].includes(method) && !csrfToken()) {
        await refreshCsrf();
    }
    return config;
});
http.onError(async (error) => {
    const status = error?.response?.status ?? error?.status;
    if (status !== 419) return;
    await refreshCsrf();
    const KEY = 'eabsensi-csrf-reload-at';
    const last = Number(sessionStorage.getItem(KEY) ?? 0);
    if (Date.now() - last > 60000) {
        sessionStorage.setItem(KEY, String(Date.now()));
        window.location.reload();
    }
});

createInertiaApp({
    resolve: async (name) => {
        const load = pages[`./pages/${name}.jsx`];
        if (!load) throw new Error(`Halaman Inertia tidak ditemukan: ${name}`);
        return (await load()).default;
    },
    setup({ el, App, props }) {
        createRoot(el).render(
            <Theme theme={eAbsensiTheme} mode="light">
                <App {...props} />
            </Theme>,
        );
    },
    progress: { color: '#0a0a0a', delay: 100 },
});
