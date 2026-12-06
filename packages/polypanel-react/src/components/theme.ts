import { type CSSProperties, useEffect } from 'react';

import type { Color, PanelTheme } from '../types';

// Tailwind can't generate classes for a color chosen at runtime, so the panel's primary palette is
// set as CSS variables that `bg-(--polypanel-primary-600)` and friends read.
const palettes: Record<string, [string, string, string, string, string]> = {
    amber: ['#fffbeb', '#fef3c7', '#f59e0b', '#d97706', '#b45309'],
    orange: ['#fff7ed', '#ffedd5', '#f97316', '#ea580c', '#c2410c'],
    rose: ['#fff1f2', '#ffe4e6', '#f43f5e', '#e11d48', '#be123c'],
    emerald: ['#ecfdf5', '#d1fae5', '#10b981', '#059669', '#047857'],
    teal: ['#f0fdfa', '#ccfbf1', '#14b8a6', '#0d9488', '#0f766e'],
    sky: ['#f0f9ff', '#e0f2fe', '#0ea5e9', '#0284c7', '#0369a1'],
    blue: ['#eff6ff', '#dbeafe', '#3b82f6', '#2563eb', '#1d4ed8'],
    indigo: ['#eef2ff', '#e0e7ff', '#6366f1', '#4f46e5', '#4338ca'],
    violet: ['#f5f3ff', '#ede9fe', '#8b5cf6', '#7c3aed', '#6d28d9'],
};

/** A palette mixed from one hex color, for a primary color that isn't a palette name. */
function mixed(color: string): [string, string, string, string, string] {
    return [
        `color-mix(in oklab, ${color} 8%, white)`,
        `color-mix(in oklab, ${color} 18%, white)`,
        `color-mix(in oklab, ${color} 82%, white)`,
        color,
        `color-mix(in oklab, ${color} 82%, black)`,
    ];
}

export function primaryStyle(color: string, theme?: PanelTheme | null): CSSProperties {
    const [p50, p100, p500, p600, p700] = /^#[0-9a-f]{3,8}$/i.test(color) ? mixed(color) : (palettes[color] ?? palettes.amber);
    return {
        ...themeVariables(theme),
        '--polypanel-primary-50': p50,
        '--polypanel-primary-100': p100,
        '--polypanel-primary-500': p500,
        '--polypanel-primary-600': p600,
        '--polypanel-primary-700': p700,
    } as CSSProperties;
}

/**
 * Set the primary palette on the page's root element too, for what renders outside the layout,
 * such as modals and menus portaled into `document.body`.
 */
export function usePrimaryColor(color: string, theme?: PanelTheme | null) {
    const key = JSON.stringify(theme ?? null);
    useEffect(() => {
        const root = document.documentElement;
        const style = primaryStyle(color, theme) as Record<string, string>;
        for (const [name, value] of Object.entries(style)) root.style.setProperty(name, value);
        return () => {
            for (const name of Object.keys(themeVariables(theme))) root.style.removeProperty(name);
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [color, key]);
}

/** The CSS variables of the panel's theme: its own, and the font. */
function themeVariables(theme?: PanelTheme | null): Record<string, string> {
    if (!theme) return {};
    const variables: Record<string, string> = { ...theme.variables };
    if (theme.font) variables['--font-sans'] = `'${theme.font.family}', ui-sans-serif, system-ui, sans-serif`;
    return variables;
}

export const badgeClasses: Record<Color, string> = {
    primary: 'bg-(--polypanel-primary-50) text-(--polypanel-primary-700) ring-(--polypanel-primary-600)/20',
    success: 'bg-emerald-50 text-emerald-700 ring-emerald-600/20',
    warning: 'bg-amber-50 text-amber-700 ring-amber-600/20',
    danger: 'bg-rose-50 text-rose-700 ring-rose-600/20',
    info: 'bg-sky-50 text-sky-700 ring-sky-600/20',
    gray: 'bg-gray-50 text-gray-600 ring-gray-500/20',
};

export const iconClasses: Record<Color, string> = {
    primary: 'bg-(--polypanel-primary-50) text-(--polypanel-primary-600)',
    success: 'bg-emerald-50 text-emerald-600',
    warning: 'bg-amber-50 text-amber-600',
    danger: 'bg-rose-50 text-rose-600',
    info: 'bg-sky-50 text-sky-600',
    gray: 'bg-gray-100 text-gray-600',
};

export function isColor(value: string): value is Color {
    return value in badgeClasses;
}
