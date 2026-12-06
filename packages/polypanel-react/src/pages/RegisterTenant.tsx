import { Link, useForm } from '@inertiajs/react';
import type { FormEvent, ReactNode } from 'react';

import { Button } from '../components/Button';
import { inputClasses } from '../components/fields';
import { useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import type { PanelProps } from '../types';

type Props = {
    panel: PanelProps;
    /** What a tenant is called, such as "Team". */
    label: string;
    url: string;
    /** Back to the panel, for users who already belong to a tenant. */
    cancelUrl: string | null;
};

/** A new tenant, such as a team: its name and the slug in its URLs. Its creator becomes its first member. */
export default function RegisterTenant({ panel, label, url, cancelUrl }: Props) {
    const t = useT();
    const form = useForm({ name: '', slug: '' });
    const title = t('Register :label', { label: t(label).toLowerCase() });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(url);
    }

    return (
        <Layout panel={panel} title={title} breadcrumbs={[{ label: title }]}>
            <TenantForm form={form} onSubmit={submit} heading={title} description={t('You will be its first member.')}>
                <Button type="submit" disabled={form.processing}>
                    {form.processing ? t('Creating…') : t('Create')}
                </Button>
                {cancelUrl && (
                    <Link href={cancelUrl} className="text-sm font-medium text-gray-600 hover:text-gray-900">
                        {t('Cancel')}
                    </Link>
                )}
            </TenantForm>
        </Layout>
    );
}

type Form = ReturnType<typeof useForm<{ name: string; slug: string }>>;

/** The name and slug fields of a tenant, in a card. */
export function TenantForm({
    form,
    onSubmit,
    heading,
    description,
    children,
}: {
    form: Form;
    onSubmit: (event: FormEvent) => void;
    heading: string;
    description: string;
    children: ReactNode;
}) {
    const t = useT();
    const field = (name: 'name' | 'slug', label: string, help?: string) => (
        <div>
            <label htmlFor={`tenant_${name}`} className="mb-2 block text-sm font-medium text-gray-950">
                {label}
            </label>
            <input
                id={`tenant_${name}`}
                dir={name === 'slug' ? 'ltr' : undefined}
                value={form.data[name]}
                onChange={(event) => form.setData(name, event.target.value)}
                aria-invalid={Boolean(form.errors[name])}
                aria-describedby={help ? `tenant_${name}_help` : undefined}
                className={`${inputClasses} ${form.errors[name] ? 'ring-rose-500' : ''}`}
            />
            {help && (
                <p id={`tenant_${name}_help`} className="mt-2 text-sm text-gray-500">
                    {help}
                </p>
            )}
            {form.errors[name] && <p className="mt-2 text-sm text-rose-600">{form.errors[name]}</p>}
        </div>
    );

    return (
        <form onSubmit={onSubmit} className="max-w-2xl space-y-6">
            <section className="rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
                <header className="border-b border-gray-200 px-6 py-4">
                    <h2 className="text-base font-semibold">{heading}</h2>
                    <p className="mt-1 text-sm text-gray-500">{description}</p>
                </header>
                <div className="grid gap-6 p-6 sm:grid-cols-2">
                    {field('name', t('Name'))}
                    {field('slug', t('Slug'), t('In its links. Lowercase letters, numbers, and dashes; left empty, it is made from the name.'))}
                </div>
            </section>
            <div className="flex items-center gap-4">{children}</div>
        </form>
    );
}
