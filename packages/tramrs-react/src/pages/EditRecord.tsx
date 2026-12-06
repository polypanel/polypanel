import { router } from '@inertiajs/react';
import { useState } from 'react';

import { Button, ButtonLink } from '../components/Button';
import { Emphasis, useLanguage, useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import { ConfirmModal } from '../components/Modal';
import { RelationManagers } from '../components/RelationManagers';
import { RecordForm } from '../components/RecordForm';
import type { FormSchema, PanelProps, RecordData, RelationGroupSchema, RelationManagerSchema, ResourceProps, SubNavigationItem } from '../types';

type Props = {
    panel: PanelProps;
    resource: ResourceProps;
    form: FormSchema;
    record: RecordData;
    recordTitle: string | null;
    recordUrl: string;
    relationManagers?: RelationManagerSchema[];
    relationGroups?: RelationGroupSchema[];
    subNavigation?: SubNavigationItem[];
};

export default function EditRecord({ panel, resource, form, record, recordTitle, recordUrl, relationManagers, relationGroups, subNavigation }: Props) {
    const [confirming, setConfirming] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const t = useT();
    const { locale } = useLanguage();
    const label = t(resource.label);
    const name = recordTitle ?? `${label} #${String(record[resource.primaryKey])}`;

    return (
        <Layout
            panel={panel}
            title={t('Edit :label', { label: name })}
            breadcrumbs={[...(resource.breadcrumbs ?? []).map((crumb) => ({ ...crumb, label: t(crumb.label) })), { label: t(resource.pluralLabel), url: resource.url }, { label: name }, { label: t('Edit') }]}
            subNavigation={subNavigation}
            actions={
                <>
                    {resource.canView && (
                        <ButtonLink href={recordUrl} variant="secondary" icon="eye">
                            {t('View')}
                        </ButtonLink>
                    )}
                    {resource.canDelete && (
                        <Button variant="danger" icon="trash" onClick={() => setConfirming(true)}>
                            {t('Delete')}
                        </Button>
                    )}
                </>
            }
        >
            <RecordForm schema={form} record={record} action={recordUrl} method="put" submitLabel={t('Save changes')} cancelUrl={resource.url} liveUrl={`${resource.url}/form-state`} recordKey={record[resource.primaryKey]} endpoint={resource.url} />
            <RelationManagers managers={relationManagers} groups={relationGroups} />

            {confirming && (
                <ConfirmModal
                    title={t('Delete :label', { label: locale === 'en' ? label.toLowerCase() : label })}
                    confirmLabel={t('Delete')}
                    processing={deleting}
                    onCancel={() => setConfirming(false)}
                    onConfirm={() => {
                        setDeleting(true);
                        router.delete(recordUrl, { onFinish: () => setDeleting(false) });
                    }}
                >
                    <Emphasis text={t(resource.softDeletes ? ':name will move to the trash, where you can restore it.' : "Are you sure you want to delete :name? This can't be undone.")} name={name} />
                </ConfirmModal>
            )}
        </Layout>
    );
}
