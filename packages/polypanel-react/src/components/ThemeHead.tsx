import { Head } from '@inertiajs/react';

import type { PanelTheme } from '../types';

/** The stylesheets of the panel's theme: its font's, then those `.stylesheet(..)` added. */
export function ThemeHead({ theme }: { theme?: PanelTheme | null }) {
    if (!theme || (!theme.font && theme.stylesheets.length === 0)) return null;
    return (
        <Head>
            {theme.font && <link head-key="polypanel-font" rel="stylesheet" href={theme.font.url} />}
            {theme.stylesheets.map((url) => (
                <link key={url} head-key={`polypanel-stylesheet-${url}`} rel="stylesheet" href={url} />
            ))}
        </Head>
    );
}
