import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/react';
import { registerPlugin } from '@polypanel/react';

import storeTools from './plugins/store-tools';

registerPlugin(storeTools);

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#d97706',
    },
});

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
