import { createContext, type FormEvent, useMemo, useRef, useState } from 'react';

import type { Field } from '../types';
import { xsrfToken } from './endpoint';

/** What a form gives the wizard inside it. */
export type WizardControl = {
    /** Whether the form edits a record, whose steps were all filled in already: users may go to any of them. */
    editing: boolean;
    /** Ask the server whether the steps up to `step` (a step's name) are valid; shows their errors when not. */
    check: (step: string) => Promise<boolean>;
    /** Tell the form whether the wizard is on its last step, where the form's submit button shows. */
    setLast: (last: boolean) => void;
    /** Set by the wizard: go to the next step, as pressing Enter in a field does before the last step. */
    next: { current: (() => void) | null };
};

export const WizardContext = createContext<WizardControl | null>(null);

/** Whether `fields` hold a wizard, through layouts. */
export function hasWizard(fields: Field[]): boolean {
    return fields.some((field) => field.kind === 'wizard' || hasWizard(field.schema ?? []));
}

type Errors = Record<string, string>;

/**
 * Send a form the way it is saved, with `_step`, so the server validates only the wizard's steps
 * up to that one. Answers `null` when they're valid, or the errors by field.
 */
export async function checkStep(url: string, method: string, data: Record<string, unknown>, step: string): Promise<Errors | null> {
    const response = await fetch(url, {
        method: method.toUpperCase(),
        credentials: 'same-origin',
        headers: {
            'Content-Type': 'application/json',
            Accept: 'application/json',
            'X-Requested-With': 'XMLHttpRequest',
            'X-XSRF-TOKEN': xsrfToken(),
        },
        body: JSON.stringify({ ...data, _step: step }),
    });
    if (response.ok) return null;
    const body = await response.json().catch(() => ({}));
    const errors: Errors = {};
    for (const [name, messages] of Object.entries((body.errors ?? {}) as Record<string, string | string[]>)) {
        errors[name] = Array.isArray(messages) ? messages[0] : messages;
    }
    return errors;
}

type Options = {
    fields: Field[];
    url: string;
    method: string;
    editing?: boolean;
    /** The form's values as they are now. */
    data: () => Record<string, unknown>;
    setErrors: (errors: Errors) => void;
    clearErrors: () => void;
};

/**
 * For a form that may hold a wizard: the control to provide in `WizardContext`, whether to show
 * the submit button, and a guard for the form's submit event that moves to the next step instead
 * until the last one.
 */
export function useWizard({ fields, url, method, editing = false, data, setErrors, clearErrors }: Options) {
    const present = hasWizard(fields);
    const [last, setLast] = useState(false);
    const next = useRef<(() => void) | null>(null);
    const options = useRef({ url, method, data, setErrors, clearErrors });
    options.current = { url, method, data, setErrors, clearErrors };

    const control = useMemo<WizardControl>(
        () => ({
            editing,
            async check(step) {
                const { url, method, data, setErrors, clearErrors } = options.current;
                const errors = await checkStep(url, method, data(), step).catch(() => ({}) as Errors);
                if (errors === null) {
                    clearErrors();
                    return true;
                }
                setErrors(errors);
                return false;
            },
            setLast,
            next,
        }),
        [editing],
    );

    return {
        control: present ? control : null,
        /** Whether the form's submit button shows: always without a wizard, else on its last step. */
        showSubmit: !present || last,
        /** Call first in the form's submit handler; `true` when it moved to the next step instead. */
        advance(event: FormEvent): boolean {
            if (!present || last) return false;
            event.preventDefault();
            next.current?.();
            return true;
        },
    };
}
