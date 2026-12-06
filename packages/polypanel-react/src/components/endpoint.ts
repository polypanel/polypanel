import { createContext } from 'react';

/**
 * Where a form's fields reach the server: the resource's (or relation manager's) URL, under which
 * `upload` stores files and `options/{field}` searches a select's options.
 */
export type FormEndpoint = {
    url: string;
    /** The key of the record being edited, if any. */
    record?: unknown;
    /** The URL of each file the record holds, by path: the record's `_files`. */
    files?: Record<string, string>;
    /** Whether selects may search `options/{field}` here; an action's form has no such route. */
    options?: boolean;
};

export const FormContext = createContext<FormEndpoint | null>(null);

export function xsrfToken(): string {
    const match = document.cookie.match(/(?:^|; )XSRF-TOKEN=([^;]*)/);
    return match ? decodeURIComponent(match[1]) : '';
}

/** Split a record's `_files` from its values, so the form doesn't send it back. */
export function withoutFiles<T extends Record<string, unknown>>(record: T): [T, Record<string, string>] {
    const { _files, ...values } = record;
    return [values as T, (_files as Record<string, string> | undefined) ?? {}];
}

/**
 * Send JSON to one of the panel's routes, such as a plugin's, with the CSRF token, and answer the
 * JSON it returns. Fails on a response that isn't a success.
 */
export async function fetchJson<T = unknown>(url: string, options: { method?: string; body?: unknown } = {}): Promise<T> {
    const response = await fetch(url, {
        method: options.method ?? 'GET',
        credentials: 'same-origin',
        headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
        body: options.body === undefined ? undefined : JSON.stringify(options.body),
    });
    if (!response.ok) throw new Error(`${options.method ?? 'GET'} ${url} answered ${response.status}`);
    return (await response.json()) as T;
}
