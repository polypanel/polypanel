import { useEffect, useState } from 'react';

import { Icon } from './Icon';

export type ThemeMode = 'light' | 'dark' | 'system';

const KEY = 'polypanel.theme';

function stored(): ThemeMode {
    if (typeof window === 'undefined') return 'system';
    const value = window.localStorage.getItem(KEY);
    return value === 'light' || value === 'dark' ? value : 'system';
}

/** Put the `dark` class on <html> for `mode`, following the OS when it's `system`. */
export function applyTheme(mode: ThemeMode) {
    const dark = mode === 'dark' || (mode === 'system' && window.matchMedia('(prefers-color-scheme: dark)').matches);
    document.documentElement.classList.toggle('dark', dark);
}

/** The saved theme, applied to the page and kept in step with the OS while it's `system`. */
export function useTheme(): [ThemeMode, (mode: ThemeMode) => void] {
    const [mode, setMode] = useState<ThemeMode>(stored);

    useEffect(() => {
        applyTheme(mode);
        if (mode !== 'system') return;
        const media = window.matchMedia('(prefers-color-scheme: dark)');
        const follow = () => applyTheme('system');
        media.addEventListener('change', follow);
        return () => media.removeEventListener('change', follow);
    }, [mode]);

    function choose(next: ThemeMode) {
        if (next === 'system') window.localStorage.removeItem(KEY);
        else window.localStorage.setItem(KEY, next);
        setMode(next);
    }

    return [mode, choose];
}

const options: { mode: ThemeMode; icon: string; label: string }[] = [
    { mode: 'light', icon: 'sun', label: 'Light' },
    { mode: 'dark', icon: 'moon', label: 'Dark' },
    { mode: 'system', icon: 'computer-desktop', label: 'System' },
];

/** A light, dark, and system switch for the top bar. */
export function ThemeMenu({ labels }: { labels?: Partial<Record<ThemeMode, string>> & { theme?: string } }) {
    const [mode, choose] = useTheme();
    const [open, setOpen] = useState(false);
    const current = options.find((option) => option.mode === mode) ?? options[2];

    return (
        <div className="relative">
            <button type="button" onClick={() => setOpen(!open)} aria-haspopup="menu" aria-expanded={open} className="rounded-lg p-2 text-gray-500 hover:bg-gray-100 hover:text-gray-700">
                <span className="sr-only">{labels?.theme ?? 'Theme'}</span>
                <Icon name={current.icon} className="size-5" />
            </button>
            {open && (
                <>
                    <div className="fixed inset-0 z-40" onClick={() => setOpen(false)} />
                    <div role="menu" className="absolute end-0 z-50 mt-2 w-40 rounded-lg bg-surface p-1 shadow-lg ring-1 ring-gray-950/10">
                        {options.map((option) => (
                            <button
                                key={option.mode}
                                type="button"
                                role="menuitemradio"
                                aria-checked={mode === option.mode}
                                onClick={() => {
                                    choose(option.mode);
                                    setOpen(false);
                                }}
                                className={`flex w-full items-center gap-2 rounded-md px-3 py-2 text-sm hover:bg-gray-50 ${mode === option.mode ? 'font-medium text-(--polypanel-primary-600)' : 'text-gray-700'}`}
                            >
                                <Icon name={option.icon} className="size-4" />
                                {labels?.[option.mode] ?? option.label}
                            </button>
                        ))}
                    </div>
                </>
            )}
        </div>
    );
}
