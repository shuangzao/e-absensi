import '@astryxdesign/core/reset.css';
import '@astryxdesign/core/astryx.css';
import '../css/app.css';
import { createInertiaApp } from '@inertiajs/react';
import { Theme, defineTheme } from '@astryxdesign/core/theme';
import { createRoot } from 'react-dom/client';

// Lazy per halaman: chunk HR tidak membebani login/dashboard.
const pages = import.meta.glob('./pages/**/*.jsx');

// Tema Astryx E-Absensi: token bawaan Astryx, mode terang mengikuti
// identitas panel (Threads-like light). Versi dipin di package.json.
const eAbsensiTheme = defineTheme({ name: 'e-absensi' });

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
