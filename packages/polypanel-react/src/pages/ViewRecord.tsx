import { router } from '@inertiajs/react';
import { useState } from 'react';

import { ActionList } from '../components/actions';
import { Button, ButtonLink } from '../components/Button';
import { Entry } from '../components/entries';
import { Icon } from '../components/Icon';
import { Emphasis, useLanguage, useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import { ConfirmModal } from '../components/Modal';
import { RelationManager, RelationManagers } from '../components/RelationManagers';
import { shows } from '../components/conditions';
import { Components } from '../components/Schema';
import type { ActionSchema, Field, FormSchema, PanelProps, RecordData, RelationGroupSchema, RelationManagerSchema, ResourceProps, SubNavigationItem } from '../types';

type Props = {
    panel: PanelProps;
    resource: ResourceProps;
    infolist: FormSchema;
    record: RecordData;
    recordTitle: string | null;
    recordUrl: string;
    relationManagers?: RelationManagerSchema[];
    relationGroups?: RelationGroupSchema[];
    subNavigation?: SubNavigationItem[];
    actions: ActionSchema[];
    hiddenActions: string[];
};

export default function ViewRecord({ panel, resource, infolist, record, recordTitle, recordUrl, relationManagers, relationGroups, subNavigation, actions, hiddenActions }: Props) {
    const [confirming, setConfirming] = useState(false);
    const [deleting, setDeleting] = useState(false);
    const t = useT();
    const { locale } = useLanguage();
    const label = t(resource.label);
    const lower = (text: string) => (locale === 'en' ? text.toLowerCase() : text);
    const name = recordTitle ?? `${label} #${String(record[resource.primaryKey])}`;
    // Relation managers the infolist shows in place, rather than under the page.
    const embedded = new Set<string>();
    const collect = (fields: Field[]) => fields.forEach((field) => (field.kind === 'relation_table' ? embedded.add(field.name) : collect(field.schema ?? [])));
    collect(infolist.fields);
    const below = relationManagers?.filter((manager) => !embedded.has(manager.name));

    function entry(field: Field) {
        if (field.kind !== 'relation_table') return <Entry field={field} record={record} />;
        const manager = relationManagers?.find((candidate) => candidate.name === field.name);
        return manager ? <RelationManager manager={manager} readOnly /> : null;
    }

    return (
        <Layout
            panel={panel}
            title={name}
            breadcrumbs={[...(resource.breadcrumbs ?? []).map((crumb) => ({ ...crumb, label: t(crumb.label) })), { label: t(resource.pluralLabel), url: resource.url }, { label: name }, { label: t('View') }]}
            subNavigation={subNavigation}
            actions={
                <>
                    <ActionList
                        // A copy needs permission to create.
                        actions={actions.filter((action) => !hiddenActions.includes(action.name) && (!action.replicate || resource.canCreate))}
                        url={resource.url}
                        scope="record"
                        payload={{ _record: record[resource.primaryKey] }}
                        record={record}
                        bindKeys
                    />
                    {resource.canRestore && (
                        <Button variant="secondary" icon="arrow-uturn-left" onClick={() => router.post(`${recordUrl}/restore`, {}, { preserveScroll: true })}>
                            {t('Restore')}
                        </Button>
                    )}
                    {resource.canForceDelete && (
                        <Button variant="danger" icon="trash" onClick={() => setConfirming(true)}>
                            {t('Force delete')}
                        </Button>
                    )}
                    {resource.canEdit && (
                        <ButtonLink href={`${recordUrl}/edit`} icon="pencil-square">
                            {t('Edit')}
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
            {resource.trashed && (
                <div className="flex items-center gap-2 rounded-lg bg-amber-50 px-4 py-3 text-sm text-amber-800 ring-1 ring-amber-600/20">
                    <Icon name="exclamation-triangle" className="size-5" />
                    {t('This :label is in the trash.', { label: lower(label) })}
                </div>
            )}
            <Components fields={infolist.fields} columns={infolist.columns} card errors={{}} visible={(field) => shows(field, record)} render={entry} />
            <RelationManagers managers={below} groups={relationGroups} readOnly />

            {confirming && (
                <ConfirmModal
                    title={t(resource.trashed ? 'Force delete :label' : 'Delete :label', { label: lower(label) })}
                    confirmLabel={resource.trashed ? t('Force delete') : t('Delete')}
                    processing={deleting}
                    onCancel={() => setConfirming(false)}
                    onConfirm={() => {
                        setDeleting(true);
                        router.delete(resource.trashed ? `${recordUrl}/force` : recordUrl, { onFinish: () => setDeleting(false) });
                    }}
                >
                    {resource.softDeletes && !resource.trashed ? (
                        <Emphasis text={t(':name will move to the trash, where you can restore it.')} name={name} />
                    ) : (
                        <Emphasis text={t(resource.softDeletes ? "Are you sure you want to delete :name for good? This can't be undone." : "Are you sure you want to delete :name? This can't be undone.")} name={name} />
                    )}
                </ConfirmModal>
            )}
        </Layout>
    );
}
