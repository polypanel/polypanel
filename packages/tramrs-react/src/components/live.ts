import { createContext, useEffect, useRef } from 'react';

import type { Field } from '../types';
import { xsrfToken } from './endpoint';

/**
 * Live fields: a field with `live` sends the form's values to the server when it changes (or
 * loses focus), where its `after_state_updated` hook runs, and the form takes the values the hook
 * changed. The form provides `LiveContext`; each field reports its own changes, at any depth, by
 * its path in the form's values, such as `variants.0.sku` inside a repeater.
 */
export type Live = {
    /** `path` changed from `old`; `typed` waits for a pause in typing before asking the server. */
    update: (path: string, field: Field, old: unknown, typed: boolean) => void;
};

export const LiveContext = createContext<Live | null>(null);

/** Text-like fields wait until the user stops typing before a live update. */
export const typedKinds = ['text', 'email', 'number', 'textarea', 'markdown_editor', 'color_picker', 'code_editor', 'one_time_code'];

type Options = {
    /** The form's `form-state` URL; without one, fields aren't live. */
    url?: string;
    /** The form's current values, read when the request is sent. */
    data: () => Record<string, unknown>;
    /** Apply the top-level values the hook changed. */
    apply: (changes: Record<string, unknown>) => void;
    /** Sent along: the record being edited, and anything else the endpoint needs. */
    extra?: Record<string, unknown>;
};

/** The `Live` a form provides to its fields. */
export function useLive({ url, data, apply, extra = {} }: Options): Live | null {
    const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
    const latest = useRef({ data, apply, extra });
    latest.current = { data, apply, extra };
    useEffect(() => () => clearTimeout(timer.current), []);

    if (!url) return null;

    function send(path: string, old: unknown) {
        const { data: read, apply: take, extra: more } = latest.current;
        fetch(url!, {
            method: 'POST',
            credentials: 'same-origin',
            headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
            body: JSON.stringify({ ...more, field: path, data: read(), old }),
        })
            .then((response) => (response.ok ? response.json() : null))
            .then((body: { changes?: Record<string, unknown> } | null) => {
                const changes = body?.changes ?? {};
                if (Object.keys(changes).length > 0) take(changes);
            })
            .catch(() => {});
    }

    return {
        update(path, _field, old, typed) {
            clearTimeout(timer.current);
            if (typed) timer.current = setTimeout(() => send(path, old), 500);
            else send(path, old);
        },
    };
}
