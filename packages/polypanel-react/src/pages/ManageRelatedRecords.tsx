import { useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import { RelationManager } from '../components/RelationManagers';
import type { PanelProps, RecordData, RelationManagerSchema, ResourceProps, SubNavigationItem } from '../types';

type Props = {
    panel: PanelProps;
    resource: ResourceProps;
    record: RecordData;
    recordTitle: string | null;
    recordUrl: string;
    relationManager: RelationManagerSchema;
    subNavigation?: SubNavigationItem[];
};

/** A page with one of a record's relation managers, beside the record's sub-navigation. */
export default function ManageRelatedRecords({ panel, resource, record, recordTitle, relationManager, subNavigation }: Props) {
    const t = useT();
    const name = recordTitle ?? `${t(resource.label)} #${String(record[resource.primaryKey])}`;
    const title = t(relationManager.title);
    const crumbs = (resource.breadcrumbs ?? []).map((crumb) => ({ ...crumb, label: t(crumb.label) }));

    return (
        <Layout panel={panel} title={title} breadcrumbs={[...crumbs, { label: t(resource.pluralLabel), url: resource.url }, { label: name }, { label: title }]} subNavigation={subNavigation}>
            <RelationManager manager={relationManager} readOnly={!resource.canEdit} />
        </Layout>
    );
}
