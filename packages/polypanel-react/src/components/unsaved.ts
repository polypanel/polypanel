import { router, usePage } from '@inertiajs/react';
import { useEffect, useRef } from 'react';

import type { PanelProps } from '../types';
import { useT } from './i18n';

/**
 * Ask before leaving the page while `dirty`, when the panel has unsaved changes alerts: on closing
 * the tab or reloading, the browser's own prompt; on following a link in the panel, a
 * confirmation. Submitting the form, and visits that stay on the page, such as a relation
 * manager's table, go ahead.
 */
export function useUnsavedChangesAlert(dirty: boolean) {
    const t = useT();
    const panel = usePage().props.panel as PanelProps | undefined;
    const enabled = panel?.layout?.unsavedChangesAlerts === true;
    const latest = useRef(dirty);
    latest.current = dirty;

    useEffect(() => {
        if (!enabled) return;
        const beforeUnload = (event: BeforeUnloadEvent) => {
            if (!latest.current) return;
            event.preventDefault();
            event.returnValue = '';
        };
        window.addEventListener('beforeunload', beforeUnload);
        const stop = router.on('before', (event) => {
            const visit = event.detail.visit;
            if (!latest.current || visit.method !== 'get' || visit.prefetch) return;
            if (visit.url.pathname === window.location.pathname) return;
            if (!window.confirm(t('You have unsaved changes. Leave this page and lose them?'))) {
                event.preventDefault();
            }
        });
        return () => {
            window.removeEventListener('beforeunload', beforeUnload);
            stop();
        };
    }, [enabled, t]);
}
