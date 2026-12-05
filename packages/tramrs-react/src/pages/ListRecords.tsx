import { Link, router } from '@inertiajs/react';
import { useEffect, useMemo, useRef, useState } from 'react';

import { ActionButton, ActionGroup } from '../components/actions';
import { Button, ButtonAnchor, ButtonLink } from '../components/Button';
import { EditableCell, isEditable } from '../components/EditableCell';
import { CellValue, get, pageLabel } from '../components/format';
import { Icon } from '../components/Icon';
import { Emphasis, useLanguage, useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import { ConfirmModal } from '../components/Modal';
import type { Column, ListQuery, Paginator, PanelProps, RecordData, ResourceProps, TableSchema } from '../types';

type Props = {
    panel: PanelProps;
    resource: ResourceProps;
    table: TableSchema;
    records: Paginator;
    summaries?: Record<string, { label: string; value: number | string | null }[]>;
    query: ListQuery;
};

type PendingDelete = { ids: unknown[]; label: string; force?: boolean } | null;

type RowPermissions = { trashed: boolean; view: boolean; edit: boolean; delete: boolean; restore: boolean; forceDelete: boolean };

export default function ListRecords({ panel, resource, table, records, summaries = {}, query }: Props) {
    const t = useT();
    const { locale } = useLanguage();
    // English labels read better lowercased mid-sentence; other languages keep their case.
    const lower = (text: string) => (locale === 'en' ? text.toLowerCase() : text);
    const label = t(resource.label);
    const pluralLabel = t(resource.pluralLabel);
    const [search, setSearch] = useState(query.search);
    const [selected, setSelected] = useState<unknown[]>([]);
    const [pendingDelete, setPendingDelete] = useState<PendingDelete>(null);
    const [deleting, setDeleting] = useState(false);
    const [hidden, setHidden] = useState<string[]>([]);
    const [panelOpen, setPanelOpen] = useState<'filters' | 'columns' | null>(null);
    const firstRender = useRef(true);
    const [reordering, setReordering] = useState(false);
    const [order, setOrder] = useState<RecordData[]>(records.data);
    const [dragging, setDragging] = useState<number | null>(null);
    useEffect(() => setOrder(records.data), [records.data]);
    const canReorder = table.reorderColumn !== null && resource.canReorder;

    const key = resource.primaryKey;
    const columns = table.columns.filter((column) => !hidden.includes(column.name));
    const activeFilters = Object.values(query.filters).filter(Boolean).length;
    const canBulkDelete = table.bulkDelete && resource.canDelete;
    const selectable = !reordering && (canBulkDelete || table.bulkActions.length > 0 || resource.softDeletes || table.exportable);
    const rows = reordering ? order : records.data;

    function toggleReordering() {
        if (!reordering && table.reorderColumn && (query.sort !== table.reorderColumn || query.direction !== 'asc')) {
            visit({ sort: table.reorderColumn, direction: 'asc' });
        }
        setSelected([]);
        setReordering(!reordering);
    }

    /** Move the dragged row over `index`, as the pointer passes rows. */
    function dragOver(index: number) {
        if (dragging === null || dragging === index) return;
        const next = [...order];
        const [moved] = next.splice(dragging, 1);
        next.splice(index, 0, moved);
        setOrder(next);
        setDragging(index);
    }

    function saveOrder() {
        setDragging(null);
        router.post(`${resource.url}/reorder`, { ids: order.map((record) => record[key]) } as never, { preserveScroll: true, preserveState: true });
    }

    const pageIds = useMemo(() => records.data.map((record) => record[key]), [records.data, key]);
    const allSelected = pageIds.length > 0 && pageIds.every((id) => selected.includes(id));

    function visit(changes: Partial<ListQuery> & { page?: number }) {
        const next = { ...query, ...changes };
        const params: Record<string, unknown> = {
            search: next.search || undefined,
            sort: next.sort,
            direction: next.direction,
            per_page: next.perPage,
            page: changes.page,
        };
        for (const [name, value] of Object.entries(next.filters)) {
            if (value) params[`filters[${name}]`] = value;
        }
        router.get(resource.url, params as never, { preserveState: true, preserveScroll: true, replace: true });
    }

    /** The CSV export of what the table shows (search, filters, sort), or of the selected rows. */
    function exportUrl(ids?: unknown[]): string {
        const params = new URLSearchParams();
        if (query.search) params.set('search', query.search);
        if (query.sort) params.set('sort', query.sort);
        if (query.direction) params.set('direction', query.direction);
        for (const [name, value] of Object.entries(query.filters)) if (value) params.set(`filters[${name}]`, value);
        if (ids) params.set('ids', ids.map(String).join(','));
        const search = params.toString();
        return `${resource.url}/export${search ? `?${search}` : ''}`;
    }

    useEffect(() => {
        if (firstRender.current) {
            firstRender.current = false;
            return;
        }
        const timer = setTimeout(() => visit({ search }), 350);
        return () => clearTimeout(timer);
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [search]);

    useEffect(() => setSelected([]), [records.current_page, records.total]);

    function sortBy(name: string) {
        const direction = query.sort === name && query.direction === 'asc' ? 'desc' : 'asc';
        visit({ sort: name, direction });
    }

    function setFilter(name: string, value: string) {
        visit({ filters: { ...query.filters, [name]: value } });
    }

    function toggle(id: unknown) {
        setSelected((current) => (current.includes(id) ? current.filter((item) => item !== id) : [...current, id]));
    }

    function confirmDelete() {
        if (!pendingDelete) return;
        setDeleting(true);
        const options = {
            preserveScroll: true,
            onFinish: () => {
                setDeleting(false);
                setPendingDelete(null);
                setSelected([]);
            },
        };
        const single = pendingDelete.ids.length === 1;
        if (pendingDelete.force) {
            if (single) router.delete(`${resource.url}/${String(pendingDelete.ids[0])}/force`, options);
            else router.post(`${resource.url}/bulk-force-delete`, { ids: pendingDelete.ids } as never, options);
        } else if (single) {
            router.delete(`${resource.url}/${String(pendingDelete.ids[0])}`, options);
        } else {
            router.post(`${resource.url}/bulk-delete`, { ids: pendingDelete.ids } as never, options);
        }
    }

    function restore(ids: unknown[]) {
        const options = { preserveScroll: true, onSuccess: () => setSelected([]) };
        if (ids.length === 1) router.post(`${resource.url}/${String(ids[0])}/restore`, {}, options);
        else router.post(`${resource.url}/bulk-restore`, { ids } as never, options);
    }

    const showingTrashed = resource.softDeletes && Boolean(query.filters.trashed);

    function title(record: RecordData): string {
        return String(get(record, table.columns[0]?.name ?? key) ?? record[key]);
    }

    return (
        <Layout
            panel={panel}
            title={pluralLabel}
            breadcrumbs={[{ label: pluralLabel, url: resource.url }, { label: t('List') }]}
            actions={
                <>
                    {table.headerActions.map((action) => (
                        <ActionButton key={action.name} action={action} url={resource.url} scope="header" />
                    ))}
                    {table.exportable && (
                        <ButtonAnchor variant="secondary" icon="arrow-down-tray" href={exportUrl()}>
                            {t('Export')}
                        </ButtonAnchor>
                    )}
                    {resource.canCreate && (
                        <ButtonLink href={`${resource.url}/create`} icon="plus">
                            {t('New :label', { label: lower(label) })}
                        </ButtonLink>
                    )}
                </>
            }
        >
            <div className="overflow-hidden rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-gray-200 px-4 py-3">
                    <div className="flex items-center gap-3">
                        {selected.length > 0 &&
                            table.bulkActions.map((action) => (
                                <ActionButton
                                    key={action.name}
                                    action={action}
                                    url={resource.url}
                                    scope="bulk"
                                    payload={{ _ids: selected }}
                                    onDone={() => action.deselect && setSelected([])}
                                />
                            ))}
                        {table.exportable && selected.length > 0 && (
                            <ButtonAnchor variant="secondary" icon="arrow-down-tray" href={exportUrl(selected)}>
                                {t('Export selected')}
                            </ButtonAnchor>
                        )}
                        {showingTrashed && selected.length > 0 && (
                            <>
                                <Button variant="secondary" icon="arrow-uturn-left" onClick={() => restore(selected)}>
                                    {t('Restore selected')}
                                </Button>
                                <Button variant="danger" icon="trash" onClick={() => setPendingDelete({ ids: selected, label: t(':count selected', { count: selected.length }), force: true })}>
                                    {t('Force delete selected')}
                                </Button>
                            </>
                        )}
                        {canBulkDelete && selected.length > 0 && query.filters.trashed !== 'only' && (
                            <Button
                                variant="danger"
                                icon="trash"
                                onClick={() => setPendingDelete({ ids: selected, label: t(':count selected', { count: selected.length }) })}
                            >
                                {t('Delete selected (:count)', { count: selected.length })}
                            </Button>
                        )}
                    </div>
                    <div className="relative flex items-center gap-2">
                        {canReorder && (
                            <Button variant={reordering ? 'primary' : 'secondary'} icon="arrows-up-down" onClick={toggleReordering}>
                                {reordering ? t('Done reordering') : t('Reorder')}
                            </Button>
                        )}
                        {table.searchable && (
                            <label className="relative">
                                <span className="sr-only">{t('Search')}</span>
                                <Icon name="magnifying-glass" className="pointer-events-none absolute top-2.5 start-3 size-4 text-gray-400" />
                                <input
                                    type="search"
                                    value={search}
                                    onChange={(event) => setSearch(event.target.value)}
                                    placeholder={t('Search')}
                                    className="w-64 rounded-lg border-0 py-2 pe-3 ps-9 text-sm ring-1 ring-gray-300 ring-inset focus:ring-2 focus:ring-(--tram-primary-600)"
                                />
                            </label>
                        )}
                        {table.filters.length > 0 && (
                            <button
                                type="button"
                                onClick={() => setPanelOpen(panelOpen === 'filters' ? null : 'filters')}
                                className="relative rounded-lg p-2 text-gray-500 hover:bg-gray-100"
                            >
                                <span className="sr-only">{t('Filters')}</span>
                                <Icon name="funnel" />
                                {activeFilters > 0 && (
                                    <span className="absolute -top-1 -end-1 grid size-4 place-items-center rounded-full bg-(--tram-primary-600) text-[10px] font-bold text-white">
                                        {activeFilters}
                                    </span>
                                )}
                            </button>
                        )}
                        {table.columns.some((column) => column.toggleable) && (
                            <button
                                type="button"
                                onClick={() => setPanelOpen(panelOpen === 'columns' ? null : 'columns')}
                                className="rounded-lg p-2 text-gray-500 hover:bg-gray-100"
                            >
                                <span className="sr-only">{t('Columns')}</span>
                                <Icon name="view-columns" />
                            </button>
                        )}

                        {panelOpen === 'filters' && (
                            <div className="absolute top-full end-0 z-20 mt-2 w-72 space-y-4 rounded-xl bg-surface p-4 shadow-lg ring-1 ring-gray-950/5">
                                <div className="flex items-center justify-between">
                                    <p className="text-sm font-semibold">{t('Filters')}</p>
                                    <button type="button" onClick={() => visit({ filters: {} })} className="text-sm font-medium text-rose-600">
                                        {t('Reset')}
                                    </button>
                                </div>
                                {table.filters.map((filter) => (
                                    <label key={filter.name} className="block">
                                        <span className="text-sm font-medium text-gray-700">{t(filter.label)}</span>
                                        <select
                                            value={query.filters[filter.name] ?? ''}
                                            onChange={(event) => setFilter(filter.name, event.target.value)}
                                            className="mt-1 block w-full rounded-lg border-0 px-3 py-2 text-sm ring-1 ring-gray-300 ring-inset focus:ring-2 focus:ring-(--tram-primary-600)"
                                        >
                                            <option value="">{filter.type === 'select' && filter.placeholder ? t(filter.placeholder) : t('All')}</option>
                                            {filter.type === 'select' ? (
                                                filter.options.map((option) => (
                                                    <option key={option.value} value={option.value}>
                                                        {t(option.label)}
                                                    </option>
                                                ))
                                            ) : (
                                                <>
                                                    <option value="true">{t('Yes')}</option>
                                                    <option value="false">{t('No')}</option>
                                                </>
                                            )}
                                        </select>
                                    </label>
                                ))}
                            </div>
                        )}

                        {panelOpen === 'columns' && (
                            <div className="absolute top-full end-0 z-20 mt-2 w-56 space-y-2 rounded-xl bg-surface p-4 shadow-lg ring-1 ring-gray-950/5">
                                {table.columns
                                    .filter((column) => column.toggleable)
                                    .map((column) => (
                                        <label key={column.name} className="flex items-center gap-2 text-sm">
                                            <input
                                                type="checkbox"
                                                checked={!hidden.includes(column.name)}
                                                onChange={() =>
                                                    setHidden((current) =>
                                                        current.includes(column.name)
                                                            ? current.filter((name) => name !== column.name)
                                                            : [...current, column.name],
                                                    )
                                                }
                                                className="rounded border-gray-300 text-(--tram-primary-600)"
                                            />
                                            {t(column.label)}
                                        </label>
                                    ))}
                            </div>
                        )}
                    </div>
                </div>

                <div className="overflow-x-auto">
                    <table className="min-w-full divide-y divide-gray-200 text-sm">
                        <thead className="bg-gray-50">
                            <tr>
                                {reordering && (
                                    <th className="w-10 px-4 py-3">
                                        <span className="sr-only">{t('Drag to reorder')}</span>
                                    </th>
                                )}
                                {selectable && (
                                    <th className="w-10 px-4 py-3">
                                        <input
                                            type="checkbox"
                                            aria-label={t('Select all')}
                                            checked={allSelected}
                                            onChange={() => setSelected(allSelected ? [] : pageIds)}
                                            className="rounded border-gray-300 text-(--tram-primary-600)"
                                        />
                                    </th>
                                )}
                                {columns.map((column) => (
                                    <th key={column.name} scope="col" className="px-4 py-3 text-start font-semibold whitespace-nowrap text-gray-950">
                                        {column.sortable ? (
                                            <button type="button" onClick={() => sortBy(column.name)} className="group inline-flex items-center gap-1">
                                                {t(column.label)}
                                                <Icon
                                                    name={query.sort === column.name ? (query.direction === 'asc' ? 'chevron-up' : 'chevron-down') : 'chevron-up-down'}
                                                    className={`size-4 ${query.sort === column.name ? 'text-gray-900' : 'text-gray-400 group-hover:text-gray-600'}`}
                                                />
                                            </button>
                                        ) : (
                                            t(column.label)
                                        )}
                                    </th>
                                ))}
                                <th className="sticky end-0 bg-gray-50 px-4 py-3">
                                    <span className="sr-only">{t('Actions')}</span>
                                </th>
                            </tr>
                        </thead>
                        <tbody className="divide-y divide-gray-200">
                            {records.data.length === 0 && (
                                <tr>
                                    <td colSpan={columns.length + 2} className="px-4 py-16 text-center">
                                        <Icon name="x-mark" className="mx-auto size-8 rounded-full bg-gray-100 p-1.5 text-gray-500" />
                                        <p className="mt-3 font-semibold text-gray-950">{t('No :label', { label: lower(pluralLabel) })}</p>
                                        {(query.search || activeFilters > 0) && (
                                            <p className="mt-1 text-gray-500">{t('Try changing your search or filters.')}</p>
                                        )}
                                    </td>
                                </tr>
                            )}
                            {rows.map((record, index) => {
                                const id = record[key];
                                const can = (record._can as RowPermissions | undefined) ?? {
                                    trashed: false,
                                    view: resource.canView,
                                    edit: resource.canEdit,
                                    delete: resource.canDelete,
                                    restore: false,
                                    forceDelete: false,
                                };
                                return (
                                    <tr
                                        key={String(id)}
                                        draggable={reordering}
                                        onDragStart={(event) => {
                                            event.dataTransfer.effectAllowed = 'move';
                                            setDragging(index);
                                        }}
                                        onDragOver={(event) => {
                                            if (!reordering) return;
                                            event.preventDefault();
                                            dragOver(index);
                                        }}
                                        onDrop={(event) => event.preventDefault()}
                                        onDragEnd={() => reordering && saveOrder()}
                                        className={`group hover:bg-gray-50 ${dragging === index ? 'opacity-50' : ''} ${reordering ? 'cursor-grab' : ''} ${can.trashed ? 'text-gray-500' : ''} ${table.striped && index % 2 === 1 ? 'bg-gray-50/60' : ''} ${selected.includes(id) ? 'bg-(--tram-primary-50)' : ''}`}
                                    >
                                        {reordering && (
                                            <td className="w-10 px-4 py-3 text-gray-400">
                                                <Icon name="bars-3" className="size-5" />
                                            </td>
                                        )}
                                        {selectable && (
                                            <td className="px-4 py-3">
                                                <input
                                                    type="checkbox"
                                                    aria-label={t('Select :title', { title: title(record) })}
                                                    checked={selected.includes(id)}
                                                    onChange={() => toggle(id)}
                                                    className="rounded border-gray-300 text-(--tram-primary-600)"
                                                />
                                            </td>
                                        )}
                                        {columns.map((column) => (
                                            <td key={column.name} className="px-4 py-3 whitespace-nowrap text-gray-700">
                                                <div className="text-gray-950">
                                                    {isEditable(column) && can.edit && !column.name.includes('.') ? (
                                                        <EditableCell
                                                            column={column}
                                                            value={get(record, column.name)}
                                                            url={`${resource.url}/${String(id)}`}
                                                            label={`${column.label}: ${title(record)}`}
                                                        />
                                                    ) : (
                                                        <CellValue column={column} value={get(record, column.name)} record={record} />
                                                    )}
                                                </div>
                                                {column.description && (
                                                    <div className="text-xs text-gray-500">{String(get(record, column.description) ?? '')}</div>
                                                )}
                                            </td>
                                        ))}
                                        <td className="sticky end-0 bg-surface px-4 py-3 text-end whitespace-nowrap shadow-[-8px_0_8px_-8px_rgb(0_0_0/0.08)] rtl:shadow-[8px_0_8px_-8px_rgb(0_0_0/0.08)] group-hover:bg-gray-50">
                                            <div className="inline-flex items-center gap-3">
                                                {can.view && (
                                                    <Link
                                                        href={`${resource.url}/${String(id)}`}
                                                        className="inline-flex items-center gap-1 font-medium text-gray-500 hover:text-gray-700"
                                                    >
                                                        <Icon name="eye" className="size-4" />
                                                        {t('View')}
                                                    </Link>
                                                )}
                                                {can.edit && (
                                                    <Link
                                                        href={`${resource.url}/${String(id)}/edit`}
                                                        className="inline-flex items-center gap-1 font-medium text-(--tram-primary-600) hover:text-(--tram-primary-700)"
                                                    >
                                                        <Icon name="pencil-square" className="size-4" />
                                                        {t('Edit')}
                                                    </Link>
                                                )}
                                                {can.delete && (
                                                    <button
                                                        type="button"
                                                        onClick={() => setPendingDelete({ ids: [id], label: title(record) })}
                                                        className="inline-flex items-center gap-1 font-medium text-rose-600 hover:text-rose-700"
                                                    >
                                                        <Icon name="trash" className="size-4" />
                                                        {t('Delete')}
                                                    </button>
                                                )}
                                                {can.restore && (
                                                    <button type="button" onClick={() => restore([id])} className="inline-flex items-center gap-1 font-medium text-gray-700 hover:text-gray-950">
                                                        <Icon name="arrow-uturn-left" className="size-4" />
                                                        {t('Restore')}
                                                    </button>
                                                )}
                                                {can.forceDelete && (
                                                    <button
                                                        type="button"
                                                        onClick={() => setPendingDelete({ ids: [id], label: title(record), force: true })}
                                                        className="inline-flex items-center gap-1 font-medium text-rose-600 hover:text-rose-700"
                                                    >
                                                        <Icon name="trash" className="size-4" />
                                                        {t('Force delete')}
                                                    </button>
                                                )}
                                                <ActionGroup
                                                    actions={table.actions.filter((action) => !((record._hiddenActions as string[] | undefined) ?? []).includes(action.name))}
                                                    url={resource.url}
                                                    payload={{ _record: id }}
                                                />
                                            </div>
                                        </td>
                                    </tr>
                                );
                            })}
                        </tbody>
                        {records.data.length > 0 && columns.some((column) => summaries[column.name]?.length) && (
                            <tfoot className="border-t border-gray-200 bg-gray-50">
                                <tr>
                                    {selectable && <td />}
                                    {columns.map((column) => (
                                        <td key={column.name} className="px-4 py-3 align-top whitespace-nowrap">
                                            {(summaries[column.name] ?? []).map((summary) => (
                                                <div key={summary.label} className="text-xs">
                                                    <span className="text-gray-500">{t(summary.label)}: </span>
                                                    <span className="font-semibold text-gray-950">
                                                        <SummaryValue column={column} label={summary.label} value={summary.value} />
                                                    </span>
                                                </div>
                                            ))}
                                        </td>
                                    ))}
                                    <td className="sticky end-0 bg-gray-50" />
                                </tr>
                            </tfoot>
                        )}
                    </table>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-3 border-t border-gray-200 px-4 py-3 text-sm text-gray-700">
                    <p>
                        {records.total > 0 ? t('Showing :from to :to of :total results', { from: records.from ?? 0, to: records.to ?? 0, total: records.total }) : t('No results')}
                    </p>
                    <div className="flex items-center gap-3">
                        <label className="flex items-center gap-2">
                            <span>{t('Per page')}</span>
                            <select
                                value={query.perPage}
                                onChange={(event) => visit({ perPage: Number(event.target.value), page: 1 })}
                                className="rounded-lg border-0 py-1.5 pe-8 ps-3 text-sm ring-1 ring-gray-300 ring-inset"
                            >
                                {table.perPageOptions.map((option) => (
                                    <option key={option} value={option}>
                                        {option}
                                    </option>
                                ))}
                            </select>
                        </label>
                        {records.last_page > 1 && (
                            <nav className="isolate inline-flex -space-x-px rounded-lg shadow-sm">
                                {records.links.map((link, index) => (
                                    <button
                                        key={`${link.label}-${index}`}
                                        type="button"
                                        disabled={!link.url || link.active}
                                        onClick={() => link.page && visit({ page: link.page })}
                                        className={`px-3 py-1.5 ring-1 ring-gray-300 ring-inset first:rounded-s-lg last:rounded-e-lg disabled:cursor-default ${
                                            link.active ? 'z-10 bg-(--tram-primary-600) text-white ring-(--tram-primary-600)' : 'bg-surface hover:bg-gray-50 disabled:text-gray-400'
                                        }`}
                                    >
                                        {pageLabel(link.label, t)}
                                    </button>
                                ))}
                            </nav>
                        )}
                    </div>
                </div>
            </div>

            {pendingDelete && (
                <ConfirmModal
                    title={t(pendingDelete.force ? 'Force delete :label' : 'Delete :label', { label: lower(pendingDelete.ids.length === 1 ? label : pluralLabel) })}
                    confirmLabel={pendingDelete.force ? t('Force delete') : t('Delete')}
                    processing={deleting}
                    onConfirm={confirmDelete}
                    onCancel={() => setPendingDelete(null)}
                >
                    {resource.softDeletes && !pendingDelete.force ? (
                        <Emphasis text={t(':name will move to the trash, where you can restore it.')} name={pendingDelete.label} />
                    ) : (
                        <Emphasis text={t(resource.softDeletes ? "Are you sure you want to delete :name for good? This can't be undone." : "Are you sure you want to delete :name? This can't be undone.")} name={pendingDelete.label} />
                    )}
                </ConfirmModal>
            )}
        </Layout>
    );
}

/** A summary in the column's own format when it's money or a number, else as a plain number. */
function SummaryValue({ column, label, value }: { column: Column; label: string; value: number | string | null }) {
    const keepsFormat = (column.format.type === 'money' || column.format.type === 'number') && label !== 'Count';
    if (keepsFormat) return <CellValue column={column} value={value} />;
    return <>{value === null ? '—' : new Intl.NumberFormat(undefined, { maximumFractionDigits: 2 }).format(Number(value))}</>;
}
