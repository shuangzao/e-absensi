import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

// Build panel admin Inertia React ke public/build (manifest dibaca
// helper vite() laravel-rust di resources/views/app.html).
export default defineConfig({
    plugins: [react()],
    build: {
        outDir: 'public/build',
        emptyOutDir: true,
        manifest: 'manifest.json',
        rollupOptions: {
            input: 'resources/js/app.jsx',
        },
    },
});
