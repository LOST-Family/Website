import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { ViteImageOptimizer } from 'vite-plugin-image-optimizer';

// https://vite.dev/config/
export default defineConfig({
    // Eigener Bündelpfad für die neue Fassung (Umzug 30.11.2026): alte und neue
    // Seite laufen eine Weile nebeneinander unter lost-family.de (Vorschau per
    // Keks), und Cloudflare soll nie ein Bündel der einen für die andere halten.
    build: { assetsDir: '_app' },
    plugins: [
        svelte(),
        tailwindcss(),
        ViteImageOptimizer({
            png: {
                quality: 80,
            },
            jpeg: {
                quality: 80,
            },
            jpg: {
                quality: 80,
            },
            webp: {
                lossless: true,
            },
            avif: {
                lossless: true,
            },
        }),
    ],
});
