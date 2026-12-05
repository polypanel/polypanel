import { usePage } from '@inertiajs/react';
import { Fragment, useEffect } from 'react';

import type { Language } from '../types';

export type Translate = (text: string, params?: Record<string, string | number>) => string;

const english: Language = { locale: 'en', direction: 'ltr', locales: [], localeUrl: '', translations: {} };

/** `text` from `translations`, with `:name` placeholders filled from `params`. */
export function translate(translations: Record<string, string>, text: string, params: Record<string, string | number> = {}): string {
    let result = translations[text] ?? text;
    for (const name of Object.keys(params).sort((a, b) => b.length - a.length)) {
        result = result.split(`:${name}`).join(String(params[name]));
    }
    return result;
}

/** The panel's language, as the current page's `panel.language` prop gives it. */
export function useLanguage(): Language {
    const page = usePage<{ panel?: { language?: Language } }>();
    return page.props.panel?.language ?? english;
}

/**
 * The translator for the panel's language: `t('Delete selected (:count)', { count: 3 })`.
 * Text without a translation is shown as written, so labels from Rust can go through it too.
 */
export function useT(): Translate {
    const { translations } = useLanguage();
    return (text, params) => translate(translations, text, params);
}

/** Keep <html lang dir> in step with the panel's language, for right-to-left layouts. */
export function useDocumentLanguage() {
    const { locale, direction } = useLanguage();
    useEffect(() => {
        document.documentElement.lang = locale;
        document.documentElement.dir = direction;
    }, [locale, direction]);
}

/** A translated sentence with `:name` shown in bold, as in "Delete <strong>Keyboard</strong>?". */
export function Emphasis({ text, name }: { text: string; name: string }) {
    const parts = text.split(':name');
    return (
        <>
            {parts.map((part, index) => (
                <Fragment key={index}>
                    {index > 0 && <strong>{name}</strong>}
                    {part}
                </Fragment>
            ))}
        </>
    );
}
