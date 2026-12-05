import { useForm } from '@inertiajs/react';
import { type FormEvent, type ReactNode } from 'react';

import type { FormSchema, RecordData } from '../types';
import { Button, ButtonLink } from './Button';
import { shows } from './conditions';
import { FieldInput } from './fields';
import { useT } from './i18n';
import { Components } from './Schema';

/** Flat on purpose: a recursive value type is too deep for `useForm` to infer. */
type FormValue = string | number | boolean | null | string[] | number[] | Record<string, string>[] | Record<string, string>;


type Props = {
    schema: FormSchema;
    record: RecordData;
    action: string;
    method: 'post' | 'put';
    submitLabel: string;
    cancelUrl: string;
    extraActions?: ReactNode;
};

export function RecordForm({ schema, record, action, method, submitLabel, cancelUrl, extraActions }: Props) {
    const t = useT();
    const form = useForm<Record<string, FormValue>>(record as Record<string, FormValue>);

    const errors = form.errors as Record<string, string | undefined>;

    function submit(event: FormEvent) {
        event.preventDefault();
        form.submit(method, action, { preserveScroll: true });
    }

    return (
        <form onSubmit={submit} className="space-y-6">
            <Components
                fields={schema.fields}
                columns={schema.columns}
                card
                visible={(field) => shows(field, form.data)}
                render={(field) => (
                    <FieldInput
                        field={field}
                        value={form.data[field.name]}
                        error={errors[field.name]}
                        errors={errors}
                        onChange={(value) => form.setData(field.name, value as FormValue)}
                    />
                )}
                errors={errors}
            />
            <div className="flex flex-wrap items-center gap-3">
                <Button type="submit" disabled={form.processing}>
                    {form.processing ? t('Saving…') : submitLabel}
                </Button>
                {extraActions}
                <ButtonLink href={cancelUrl} variant="secondary">
                    {t('Cancel')}
                </ButtonLink>
            </div>
        </form>
    );
}
