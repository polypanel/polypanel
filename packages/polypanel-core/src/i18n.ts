import type { Language } from './types';

export type Translate = (text: string, params?: Record<string, string | number>) => string;

export const DEFAULT_LANGUAGE: Language = {
    locale: 'en',
    direction: 'ltr',
    locales: [],
    localeUrl: '',
    translations: {},
};

/** Right-to-left base language subtags supported first-class by PolyPanel. */
export const RTL_LOCALES: readonly string[] = ['ar', 'he', 'fa', 'ur', 'ps', 'sd', 'yi', 'ckb'];

/** Whether `locale` (such as `ar`, `ar-EG`, or `ar_SA`) uses a right-to-left layout direction. */
export function isRtlLocale(locale: string): boolean {
    const primary = locale.trim().toLowerCase().split(/[-_]/)[0] ?? '';
    return RTL_LOCALES.includes(primary);
}

/** Resolve layout direction (`rtl` or `ltr`) for `locale`. */
export function localeDirection(locale: string): 'ltr' | 'rtl' {
    return isRtlLocale(locale) ? 'rtl' : 'ltr';
}

/** `text` from `translations`, with `:name` placeholders filled from `params`. */
export function translate(translations: Record<string, string>, text: string, params: Record<string, string | number> = {}): string {
    let result = translations[text] ?? text;
    for (const name of Object.keys(params).sort((a, b) => b.length - a.length)) {
        result = result.split(`:${name}`).join(String(params[name]));
    }
    return result;
}
