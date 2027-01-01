import '@astryxdesign/core/reset.css';
import '@astryxdesign/core/astryx.css';
import '../css/app.css';
import { createInertiaApp, http } from '@inertiajs/react';
import { Theme, defineTheme } from '@astryxdesign/core/theme';
import { InternationalizationProvider } from '@astryxdesign/core/i18n';
import { createRoot } from 'react-dom/client';
import { csrfToken, refreshCsrf } from './lib/api.js';

// Lazy per halaman: chunk HR tidak membebani login/dashboard.
const pages = import.meta.glob('./pages/**/*.jsx');

// Tema Astryx E-Absensi (redesign total 2027-01-01, bahasa desain
// dev.meta.ai atas perintah Dadan): komponen Astryx dipakai apa
// adanya, kustomisasi hanya lewat token resmi defineTheme — aksen
// biru Meta di atas putih + abu netral, kartu datar hairline,
// tipografi sistem (tanpa unduhan webfont, anti-lag). Mode terang
// adalah mode utama panel; nilai gelap disiapkan agar konsisten
// bila mode gelap diaktifkan kelak, panel belum menawarkan toggle.
const eAbsensiTheme = defineTheme({
    name: 'e-absensi',
    tokens: {
        '--color-accent': ['#0064d1', '#4da3ff'],
        '--color-accent-muted': ['#0064d11f', '#4da3ff33'],
        '--color-on-accent': ['#ffffff', '#0a1a2e'],
        '--color-text-accent': ['#0064d1', '#7ab8ff'],
        '--color-icon-accent': ['#0064d1', '#7ab8ff'],
        '--color-background-body': ['#ffffff', '#101214'],
        '--color-background-surface': ['#ffffff', '#1c1e21'],
        '--color-background-card': ['#ffffff', '#242526'],
        '--color-background-muted': ['#1c1e2112', '#ffffff14'],
        '--color-text-primary': ['#1c1e21', '#e4e6eb'],
        '--color-text-secondary': ['#606770', '#b0b3b8'],
        '--color-border': ['#e4e6eb', '#3a3b3c'],
        '--color-border-emphasized': ['#ccd0d5', '#4e4f50'],
        '--radius-container': '16px',
        '--radius-element': '12px',
        '--radius-inner': '10px',
        '--font-family-body': '-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif',
        '--font-family-heading': '-apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif',
    },
});

// Bahasa antarmuka panel: Indonesia. Astryx belum mengirim katalog
// id-ID, jadi teks internal komponen (Required, Select a time,
// Search…, Clear, Close, Loading, pagination, kalender, menu
// mobile) diterjemahkan lewat jalur resmi InternationalizationProvider
// + overrides — bukan modifikasi komponen dan bukan override CSS.
// Kunci yang tidak tercantum jatuh ke katalog Inggris bawaan, jadi
// daftar ini mencakup semua komponen yang dipakai panel.
const ID_OVERRIDES = {
    id: {
        '@astryx.field.required': 'Wajib diisi',
        '@astryx.field.optional': 'Opsional',
        '@astryx.slider.required': 'Wajib diisi',
        '@astryx.fileInput.required': 'Wajib diisi',
        '@astryx.step.optional': 'Opsional',
        '@astryx.selector.placeholder': 'Pilih…',
        '@astryx.selector.searchPlaceholder': 'Cari…',
        '@astryx.selector.searchOptions': 'Cari pilihan',
        '@astryx.selector.emptySearchResults': 'Tidak ada hasil pencarian',
        '@astryx.selector.clearLabel': 'Kosongkan {label}',
        '@astryx.multiSelector.selectPlaceholder': 'Pilih…',
        '@astryx.multiSelector.searchPlaceholder': 'Cari…',
        '@astryx.multiSelector.searchOptions': 'Cari pilihan',
        '@astryx.multiSelector.selectAll': 'Pilih semua',
        '@astryx.multiSelector.clearAll': 'Kosongkan {label}',
        '@astryx.multiSelector.emptySearchResults': 'Tidak ada hasil pencarian',
        '@astryx.multiSelector.selectionCleared': 'Pilihan dikosongkan',
        '@astryx.typeahead.searchPlaceholder': 'Cari…',
        '@astryx.typeahead.emptySearchResults': 'Tidak ada hasil pencarian',
        '@astryx.typeahead.loading': 'Memuat',
        '@astryx.typeahead.searchResults': 'Hasil pencarian',
        '@astryx.typeahead.selectionCleared': '{label} dikosongkan',
        '@astryx.typeahead.clearSelection': 'Kosongkan pilihan',
        '@astryx.dateInput.placeholder': 'Pilih tanggal',
        '@astryx.dateInput.dialogLabel': 'Pilih tanggal',
        '@astryx.dateInput.closeCalendar': 'Tutup kalender',
        '@astryx.dateInput.toggleCalendarClose': 'Tutup kalender',
        '@astryx.dateInput.clear': 'Kosongkan {label}',
        '@astryx.dateInput.doneChoosingMonth': 'Selesai',
        '@astryx.dateInput.chooseMonthYear': '{monthYear}, pilih bulan dan tahun',
        '@astryx.dateRangeInput.dialogLabel': 'Pilih rentang tanggal',
        '@astryx.dateTimeInput.placeholder': 'Pilih tanggal',
        '@astryx.dateTimeInput.timePlaceholder': 'Pilih jam',
        '@astryx.dateTimeInput.dialogLabel': 'Pilih tanggal dan jam',
        '@astryx.timeInput.placeholder': 'Pilih jam',
        '@astryx.timeInput.clearLabel': 'Kosongkan {label}',
        '@astryx.calendar.previousMonth': 'Bulan sebelumnya',
        '@astryx.calendar.nextMonth': 'Bulan berikutnya',
        '@astryx.calendar.rangeStartAnnounce':
            'Tanggal mulai {date}. Pilih tanggal selesai.',
        '@astryx.calendar.rangeClearedAnnounce':
            'Tanggal mulai {date} dikosongkan. Pilih tanggal mulai.',
        '@astryx.fileInput.placeholder': 'Pilih berkas',
        '@astryx.fileInput.placeholderMultiple': 'Pilih berkas',
        '@astryx.fileInput.dropHint': 'Letakkan berkas di sini',
        '@astryx.fileInput.clearLabel': 'Kosongkan {label}',
        '@astryx.textInput.clearLabel': 'Kosongkan {label}',
        '@astryx.numberInput.clearLabel': 'Kosongkan {label}',
        '@astryx.inputClearButton.tooltip': 'Kosongkan',
        '@astryx.token.remove': 'Hapus {label}',
        '@astryx.button.loading': 'Memuat',
        '@astryx.spinner.loading': 'Memuat',
        '@astryx.switch.loading': 'Memuat',
        '@astryx.dialog.close': 'Tutup',
        '@astryx.popover.close': 'Tutup popover',
        '@astryx.alertDialog.cancel': 'Batal',
        '@astryx.searchField.cancel': 'Batal',
        '@astryx.dropdownMenu.label': 'Menu',
        '@astryx.dropdownMenu.back': 'Kembali',
        '@astryx.dropdownMenu.backTo': 'Kembali ke {parent}',
        '@astryx.mobileNav.closeNavigation': 'Tutup navigasi',
        '@astryx.sideNav.heading.openMenu': '{heading}, buka menu',
        '@astryx.sideNav.heading.dialogLabel': 'Menu navigasi',
        '@astryx.sideNavItem.submenuLabel': 'Submenu {label}',
        '@astryx.topNav.heading.openMenu':
            '{hasHeading, select, true {{heading}, } other {}}Buka menu',
        '@astryx.topNav.heading.dialogLabel': 'Menu navigasi',
        '@astryx.pagination.label': 'Navigasi halaman',
        '@astryx.pagination.previous': 'Ke halaman sebelumnya',
        '@astryx.pagination.next': 'Ke halaman berikutnya',
        '@astryx.pagination.previousBy':
            'Mundur {step, number} {step, plural, one {halaman} other {halaman}}',
        '@astryx.pagination.nextBy':
            'Maju {step, number} {step, plural, one {halaman} other {halaman}}',
        '@astryx.pagination.first': 'Ke halaman pertama',
        '@astryx.pagination.last': 'Ke halaman terakhir',
        '@astryx.pagination.goToPage': 'Ke halaman {page, number}',
        '@astryx.pagination.goToPageInput': 'Ke halaman',
        '@astryx.pagination.pageLabel': 'Halaman',
        '@astryx.pagination.pageIndicators': 'Indikator halaman',
        '@astryx.pagination.itemsPerPage': 'Baris per halaman',
        '@astryx.pagination.pageOfTotal':
            'Halaman {current, number} dari {total, number}',
        '@astryx.pagination.pageAnnounce': 'Halaman {current, number}',
        '@astryx.appShell.skipToContent': 'Lewati ke konten',
        '@astryx.appShell.mobileNavigation': 'Navigasi',
        '@astryx.stepper.previousStep': 'Langkah sebelumnya',
        '@astryx.stepper.nextStep': 'Langkah berikutnya',
    },
};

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
            <InternationalizationProvider locale="id-ID"
                overrides={ID_OVERRIDES}>
                <Theme theme={eAbsensiTheme} mode="light">
                    <App {...props} />
                </Theme>
            </InternationalizationProvider>,
        );
    },
    progress: { color: '#0064d1', delay: 100 },
});
