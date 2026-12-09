import { copyFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

function spa404Fallback() {
    return {
        name: 'spa-404-fallback',
        closeBundle() {
            const distIndex = join(process.cwd(), 'dist', 'index.html');
            const dist404 = join(process.cwd(), 'dist', '404.html');
            if (existsSync(distIndex)) {
                copyFileSync(distIndex, dist404);
            }
        },
    };
}

export default defineConfig({
    base: '/',
    plugins: [react(), spa404Fallback()],
    server: {
        host: '127.0.0.1',
        port: 4173,
    },
});
