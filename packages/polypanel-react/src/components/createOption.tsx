import { type FormEvent, useContext, useState } from 'react';
import { createPortal } from 'react-dom';

import type { Field, SelectOption } from '../types';
import { Button } from './Button';
import { shows } from './conditions';
import { FormContext, xsrfToken } from './endpoint';
import { emptyValue, FieldInput, type FieldValue } from './fields';
import { useT } from './i18n';
import { Icon } from './Icon';
import { useModal } from './Modal';
import { Components } from './Schema';

type Props = {
    field: Field;
    /** The field's place in the form's schema. */
    schemaPath?: string;
    /** The value of the field a dependent select depends on, for the new option's parent. */
    parent?: string;
    onCreated: (option: SelectOption) => void;
};

/** A button beside a relationship select that creates a related row in a modal and selects it. */
export function CreateOption({ field, schemaPath, parent, onCreated }: Props) {
    const t = useT();
    const endpoint = useContext(FormContext);
    const [open, setOpen] = useState(false);
    if (!endpoint || endpoint.options === false || !field.createOptionForm || field.disabled) return null;
    return (
        <>
            <button
                type="button"
                onClick={() => setOpen(true)}
                title={t('Create :label', { label: t(field.label) })}
                className="inline-flex shrink-0 items-center justify-center rounded-lg px-2.5 text-gray-500 shadow-sm ring-1 ring-gray-300 ring-inset hover:bg-gray-50 hover:text-gray-700"
            >
                <span className="sr-only">{t('Create :label', { label: t(field.label) })}</span>
                <Icon name="plus" className="size-4" />
            </button>
            {open &&
                createPortal(
                    <CreateOptionModal
                        field={field}
                        url={`${endpoint.url}/options/${encodeURIComponent(schemaPath ?? field.name)}`}
                        query={{ record: endpoint.record === undefined || endpoint.record === null ? undefined : String(endpoint.record), parent }}
                        onClose={() => setOpen(false)}
                        onCreated={(option) => {
                            setOpen(false);
                            onCreated(option);
                        }}
                    />,
                    // Inside the panel's root, which holds its colors.
                    document.querySelector('.polypanel-root') ?? document.body,
                )}
        </>
    );
}

type ModalProps = {
    field: Field;
    url: string;
    query: Record<string, string | undefined>;
    onClose: () => void;
    onCreated: (option: SelectOption) => void;
};

function CreateOptionModal({ field, url, query, onClose, onCreated }: ModalProps) {
    const t = useT();
    useModal(onClose);
    const schema = field.createOptionForm!;
    const [values, setValues] = useState<Record<string, FieldValue>>(() => Object.fromEntries(leaves(schema.fields).map((child) => [child.name, emptyValue(child)])));
    const [errors, setErrors] = useState<Record<string, string | undefined>>({});
    const [processing, setProcessing] = useState(false);

    async function submit(event: FormEvent) {
        event.preventDefault();
        // The modal renders outside the page's form, but React still bubbles its events there.
        event.stopPropagation();
        setProcessing(true);
        const params = new URLSearchParams();
        for (const [key, value] of Object.entries(query)) if (value) params.set(key, value);
        try {
            const response = await fetch(`${url}?${params.toString()}`, {
                method: 'POST',
                credentials: 'same-origin',
                headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-XSRF-TOKEN': xsrfToken() },
                body: JSON.stringify(values),
            });
            const body = await response.json().catch(() => ({}));
            if (response.ok && body.option) {
                onCreated(body.option as SelectOption);
                return;
            }
            const found: Record<string, string> = {};
            for (const [key, messages] of Object.entries((body.errors ?? {}) as Record<string, string | string[]>)) {
                found[key] = Array.isArray(messages) ? messages[0] : messages;
            }
            setErrors(Object.keys(found).length ? found : { _: body.message ?? t('Something went wrong.') });
        } finally {
            setProcessing(false);
        }
    }

    return (
        <div className="fixed inset-0 z-[60] flex items-start justify-center overflow-y-auto p-4 sm:items-center" role="dialog" aria-modal="true" aria-labelledby="polypanel-create-option-heading">
            <div className="fixed inset-0 bg-black/50" onClick={onClose} />
            <form onSubmit={submit} noValidate className="relative w-full max-w-lg rounded-2xl bg-surface p-6 shadow-xl">
                <h3 id="polypanel-create-option-heading" className="text-base font-semibold text-gray-950">
                    {t('Create :label', { label: t(field.label) })}
                </h3>
                <div className="mt-5">
                    <Components
                        fields={schema.fields}
                        columns={schema.columns}
                        errors={errors}
                        visible={(child) => shows(child, values)}
                        render={(child) => (
                            <FieldInput
                                field={child}
                                idPrefix="create-option"
                                value={values[child.name]}
                                error={errors[child.name]}
                                errors={errors}
                                onChange={(value) => setValues((current) => ({ ...current, [child.name]: value }))}
                            />
                        )}
                    />
                    {errors._ && <p className="mt-4 text-sm text-rose-600">{errors._}</p>}
                </div>
                <div className="mt-6 flex justify-end gap-3">
                    <Button variant="secondary" onClick={onClose}>
                        {t('Cancel')}
                    </Button>
                    <Button type="submit" disabled={processing}>
                        {processing ? t('Saving…') : t('Create')}
                    </Button>
                </div>
            </form>
        </div>
    );
}

/** The value fields inside `fields`, through layouts. */
function leaves(fields: Field[]): Field[] {
    return fields.flatMap((child) => (child.schema && child.kind !== 'repeater' ? leaves(child.schema) : [child]));
}
