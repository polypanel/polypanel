import { useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { Button } from '../components/Button';
import { useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import { useUnsavedChangesAlert } from '../components/unsaved';
import type { PanelProps } from '../types';
import { TenantForm } from './RegisterTenant';

type Props = {
    panel: PanelProps;
    /** What a tenant is called, such as "Team". */
    label: string;
    tenant: { name: string; slug: string };
    url: string;
};

/** The current tenant's name and slug, for its members to change. */
export default function EditTenantProfile({ panel, label, tenant, url }: Props) {
    const t = useT();
    const form = useForm({ name: tenant.name, slug: tenant.slug });
    useUnsavedChangesAlert(form.isDirty);
    const title = t(':label settings', { label: t(label) });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(url, {
            preserveScroll: true,
            onSuccess: (page) => {
                const saved = (page.props as unknown as Props).tenant;
                form.setDefaults(saved);
                form.reset();
            },
        });
    }

    return (
        <Layout panel={panel} title={title} breadcrumbs={[{ label: title }]}>
            <TenantForm form={form} onSubmit={submit} heading={title} description={t('The name everyone in it sees, and its links.')}>
                <Button type="submit" disabled={form.processing}>
                    {form.processing ? t('Saving…') : t('Save changes')}
                </Button>
            </TenantForm>
        </Layout>
    );
}
