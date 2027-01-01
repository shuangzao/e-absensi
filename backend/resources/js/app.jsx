import '@astryxdesign/core/reset.css';
import '@astryxdesign/core/astryx.css';
import '../css/app.css';
import { createInertiaApp, http } from '@inertiajs/react';
import { Theme, defineTheme } from '@astryxdesign/core/theme';
import { createRoot } from 'react-dom/client';
import { csrfToken, refreshCsrf } from './lib/api.js';

// Lazy per halaman: chunk HR tidak membebani login/dashboard.
const pages = import.meta.glob('./pages/**/*.jsx');

// Tema Astryx E-Absensi (redesign 2027-01-01): komponen Astryx
// dipakai apa adanya, kustomisasi hanya lewat token resmi
// defineTheme — aksen emerald Nezha di atas netral slate/navy,
// radius membulat profesional. Mode terang adalah mode utama
// panel; nilai gelap token disiapkan agar konsisten bila mode
// gelap diaktifkan kelak, tetapi panel belum menawarkan toggle
// gelap (jangan setengah-setengah).
const eAbsensiTheme = defineTheme({
    name: 'e-absensi',
    tokens: {
        '--color-accent': ['#0b6b4f', '#2fbf94'],
        '--color-accent-muted': ['#0b6b4f24', '#2fbf9433'],
        '--color-on-accent': ['#ffffff', '#06231a'],
        '--color-text-accent': ['#0b6b4f', '#4fd3ab'],
        '--color-icon-accent': ['#0b6b4f', '#4fd3ab'],
        '--color-background-body': ['#edf1f5', '#0d1620'],
        '--color-background-surface': ['#ffffff', '#15222f'],
        '--color-background-card': ['#ffffff', '#182635'],
        '--color-background-muted': ['#102a4314', '#ffffff14'],
        '--color-text-primary': ['#14232f', '#e6edf3'],
        '--color-text-secondary': ['#5b6b7a', '#a7b6c4'],
        '--color-border': ['#dbe3ea', '#2a3c4e'],
        '--color-border-emphasized': ['#c3d0dc', '#3a5068'],
        '--radius-container': '18px',
        '--radius-element': '12px',
        '--radius-inner': '10px',
        '--font-family-body': 'Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif',
        '--font-family-heading': 'Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif',
    },
});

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
    progress: { color: '#0b6b4f', delay: 100 },
});
