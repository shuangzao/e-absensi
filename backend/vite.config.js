import { readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// Pra-kompresi aset build (.gz + .br di samping berkas asli) agar
// nginx bisa menyajikan gzip_static/brotli_static tanpa kompresi
// ulang per request. Tanpa dependensi baru (zlib bawaan Node).
function precompress() {
    return {
        name: 'e-absensi-precompress',
        apply: 'build',
        closeBundle() {
            const dir = 'public/build/assets';
            let files = [];
            try { files = readdirSync(dir); } catch { return; }
            for (const name of files) {
                if (!/\.(js|css|json|svg)$/.test(name)) continue;
                const path = join(dir, name);
                if (statSync(path).size < 1024) continue;
                const data = readFileSync(path);
                writeFileSync(`${path}.gz`, gzipSync(data, { level: 9 }));
                writeFileSync(`${path}.br`, brotliCompressSync(data, {
                    params: { [constants.BROTLI_PARAM_QUALITY]: 11 },
                }));
            }
        },
    };
}

// Build panel admin Inertia React ke public/build (manifest dibaca
// helper vite() laravel-rust di resources/views/app.html).
// Halaman di-lazy-load per rute (import.meta.glob di app.jsx);
// vendor dipisah agar cache browser awet antar rilis panel:
// react/inertia/astryx jarang berubah dibanding halaman HR.
export default defineConfig({
    plugins: [react(), precompress()],
    build: {
        outDir: 'public/build',
        emptyOutDir: true,
        manifest: 'manifest.json',
        sourcemap: false,
        chunkSizeWarningLimit: 900,
        rollupOptions: {
            input: 'resources/js/app.jsx',
            output: {
                manualChunks(id) {
                    if (!id.includes('node_modules')) return undefined;
                    // Astryx TIDAK digabung manual: komponen HR harus
                    // tetap lazy per halaman, bukan membebani login.
                    if (id.includes('@inertiajs')) return 'vendor-inertia';
                    if (id.includes('/react') || id.includes('scheduler')) {
                        return 'vendor-react';
                    }
                    return undefined;
                },
            },
        },
    },
});
