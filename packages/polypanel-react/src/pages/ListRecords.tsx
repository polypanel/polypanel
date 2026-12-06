import { Link, router, usePage, usePoll } from '@inertiajs/react';
import { type MouseEvent, type ReactNode, useEffect, useMemo, useRef, useState } from 'react';

import { ActionButton, ActionList } from '../components/actions';
import { Button, ButtonAnchor, ButtonLink } from '../components/Button';
import { EditableCell, isEditable } from '../components/EditableCell';
import { countActive, FilterIndicators, FilterPanel } from '../components/filters';
import { alignment, CellValue, cellTooltip, columnGroups, get, pageLabel } from '../components/format';
import { Icon } from '../components/Icon';
import { ImportButton } from '../components/importer';
import { Emphasis, useLanguage, useT } from '../components/i18n';
import { Layout } from '../components/Layout';
import { ConfirmModal } from '../components/Modal';
import { RecordModal, type RecordModalState } from '../components/RecordModal';
import type { ActionSchema, Breakpoint, Column, FilterIndicator, FormSchema, ListQuery, Paginator, PanelProps, RecordData, ResourceProps, SubNavigationItem, TableSchema } from '../types';

type Props = {
    panel: PanelProps;
    resource: ResourceProps;
    table: TableSchema;
    /** Missing while a table that defers loading fetches its rows. */
    records?: Paginator;
    summaries?: Record<string, { label: string; value: number | string | null }[]>;
    indicators?: FilterIndicator[];
    query: ListQuery;
    /** A simple resource's create form, for its modal. */
    createForm?: { form: FormSchema; record: RecordData } | null;
    /** A nested resource's parent record's sub-navigation. */
    subNavigation?: SubNavigationItem[];
};

/** Elements in a row whose clicks are their own, not the row's. */
const interactive = 'a, button, input, select, textarea, label, [role="switch"], [contenteditable="true"]';

/** The query string of a list query, as the list page and its export read it. */
function listParams(query: ListQuery, table: TableSchema, page?: number): Record<string, string | number | undefined> {
    const params: Record<string, string | number | undefined> = {
        search: query.search || undefined,
        sort: query.sort,
        direction: query.direction,
        per_page: query.perPage,
        // `none` only matters when the table starts grouped.
        group: query.group ?? (table.defaultGroup ? 'none' : undefined),
        group_direction: query.group ? query.groupDirection : undefined,
        page,
    };
    for (const [name, value] of Object.entries(query.filters)) {
        if (value) params[`filters[${name}]`] = value;
    }
    for (const [name, value] of Object.entries(query.columnSearch ?? {})) {
        if (value) params[`column_search[${name}]`] = value;
    }
    return params;
}

/** Classes for each breakpoint, spelled out so Tailwind finds them. */
const tableFrom: Record<Breakpoint, string> = { sm: 'hidden sm:block', md: 'hidden md:block', lg: 'hidden lg:block', xl: 'hidden xl:block' };
const cardsBelow: Record<Breakpoint, string> = { sm: 'sm:hidden', md: 'md:hidden', lg: 'lg:hidden', xl: 'xl:hidden' };
const cellFrom: Record<Breakpoint, string> = { sm: 'hidden sm:table-cell', md: 'hidden md:table-cell', lg: 'hidden lg:table-cell', xl: 'hidden xl:table-cell' };
const gridColumns: Record<Breakpoint, string[]> = {
    sm: ['sm:grid-cols-1', 'sm:grid-cols-2', 'sm:grid-cols-3', 'sm:grid-cols-4'],
    md: ['md:grid-cols-1', 'md:grid-cols-2', 'md:grid-cols-3', 'md:grid-cols-4'],
    lg: ['lg:grid-cols-1', 'lg:grid-cols-2', 'lg:grid-cols-3', 'lg:grid-cols-4'],
    xl: ['xl:grid-cols-1', 'xl:grid-cols-2', 'xl:grid-cols-3', 'xl:grid-cols-4'],
};

/** A column's cell classes for the screens it shows on. */
const shownFrom = (column: Column) => (column.visibleFrom ? cellFrom[column.visibleFrom] : '');

type PendingDelete = { ids: unknown[]; label: string; force?: boolean } | null;

type RowPermissions = { trashed: boolean; view: boolean; edit: boolean; delete: boolean; restore: boolean; forceDelete: boolean };

export default function ListRecords({ panel, resource, table, records: loaded, summaries = {}, indicators = [], query, createForm, subNavigation }: Props) {
    const t = useT();
    // A table that defers loading renders before its rows arrive.
    const loading = loaded === undefined;
    const records = useMemo<Paginator>(
        () => loaded ?? { data: [], current_page: 1, last_page: 1, per_page: query.perPage, total: 0, from: null, to: null, links: [] },
        [loaded, query.perPage],
    );
    const { locale } = useLanguage();
    // English labels read better lowercased mid-sentence; other languages keep their case.
    const lower = (text: string) => (locale === 'en' ? text.toLowerCase() : text);
    const label = t(resource.label);
    const pluralLabel = t(resource.pluralLabel);
    const [search, setSearch] = useState(query.search);
    // Each column's own search box, sent a moment after typing stops.
    const [columnSearch, setColumnSearch] = useState<Record<string, string>>(query.columnSearch ?? {});
    const columnSearchTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
    function searchColumn(name: string, term: string) {
        const next = { ...columnSearch, [name]: term };
        setColumnSearch(next);
        clearTimeout(columnSearchTimer.current);
        columnSearchTimer.current = setTimeout(() => visit({ columnSearch: next, page: 1 }), 350);
    }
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
    const activeFilters = countActive(table.filters, query.filters);
    const [collapsed, setCollapsed] = useState<string[]>([]);
    const groups = table.groups ?? [];
    const group = groups.find((candidate) => candidate.column === query.group);
    const storageKey = `polypanel-table:${resource.url}`;
    const toolbar = useRef<HTMLDivElement>(null);
    const simple = resource.simple === true;
    const [modal, setModal] = useState<RecordModalState>(null);

    // A simple resource's create and edit pages lead here, with `?create=1` or `?edit={key}`, as
    // does copying a record: open that modal, and take the parameter out of the address so a
    // reload doesn't reopen it.
    const pageUrl = usePage().url;
    useEffect(() => {
        if (!simple) return;
        const params = new URLSearchParams(pageUrl.split('?')[1] ?? '');
        const edit = params.get('edit');
        if (params.has('create') && createForm) setModal({ mode: 'create' });
        else if (edit !== null) setModal({ mode: 'edit', id: edit });
        else return;
        params.delete('create');
        params.delete('edit');
        const search = params.toString();
        router.replace({ url: `${window.location.pathname}${search ? `?${search}` : ''}`, preserveState: true, preserveScroll: true, preserveFlash: true });
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [pageUrl]);

    /** Actions this viewer can run: a copy needs permission to create. */
    const runnable = (actions: ActionSchema[]) => actions.filter((action) => !action.replicate || resource.canCreate);

    // The filter and column dropdowns close on a click outside them, or Escape.
    useEffect(() => {
        if (!panelOpen) return;
        const close = (event: Event) => {
            if (event instanceof KeyboardEvent ? event.key === 'Escape' : !toolbar.current?.contains(event.target as Node)) setPanelOpen(null);
        };
        document.addEventListener('mousedown', close);
        document.addEventListener('keydown', close);
        return () => {
            document.removeEventListener('mousedown', close);
            document.removeEventListener('keydown', close);
        };
    }, [panelOpen]);
    const canBulkDelete = table.bulkDelete && resource.canDelete;
    const selectable = !reordering && (canBulkDelete || table.bulkActions.length > 0 || resource.softDeletes || table.exportable);
    const rows = reordering ? order : records.data;
    // Dragging rows into order needs the table's rows and columns.
    const layout = reordering ? { type: 'table' as const } : (table.layout ?? { type: 'table' as const });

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
        router.get(resource.url, listParams(next, table, changes.page) as never, { preserveState: true, preserveScroll: true, replace: true });
    }

    // Keep the table as the user left it, for the rest of the tab's session: opened without a
    // query string, as from the sidebar, the list goes back to the saved one.
    const opened = useRef(false);
    useEffect(() => {
        if (!table.persistState) return;
        const current = listParams(query, table);
        try {
            if (!opened.current) {
                opened.current = true;
                const saved = JSON.parse(sessionStorage.getItem(storageKey) ?? 'null') as Record<string, unknown> | null;
                if (window.location.search === '' && saved && JSON.stringify(saved) !== JSON.stringify(current)) {
                    router.get(resource.url, saved as never, { replace: true });
                    return;
                }
            }
            sessionStorage.setItem(storageKey, JSON.stringify(current));
        } catch {
            // Storage may be full or turned off; the table works without it.
        }
    }, [query, table, storageKey, resource.url]);

    /** The CSV export of what the table shows (search, filters, sort), or of the selected rows. */
    function exportUrl(ids?: unknown[]): string {
        const params = new URLSearchParams();
        for (const [name, value] of Object.entries(listParams(query, table))) {
            if (value !== undefined && value !== '') params.set(name, String(value));
        }
        if (ids) params.set('ids', ids.map(String).join(','));
        const search = params.toString();
        return `${resource.url}/export${search ? `?${search}` : ''}`;
    }

    /** An export button: a download, or a queued export when it holds more rows than the table exports at once. */
    function exportButton(label: string, rows: number, ids?: unknown[]) {
        const limit = table.queueExportsOver;
        if (limit !== undefined && limit !== null && rows > limit) {
            return (
                <Button variant="secondary" icon="arrow-down-tray" onClick={() => router.post(exportUrl(ids), {}, { preserveScroll: true, preserveState: true })}>
                    {label}
                </Button>
            );
        }
        return (
            <ButtonAnchor variant="secondary" icon="arrow-down-tray" href={exportUrl(ids)}>
                {label}
            </ButtonAnchor>
        );
    }

    /** What the viewer may do with a row. */
    function permissions(record: RecordData): RowPermissions {
        return (
            (record._can as RowPermissions | undefined) ?? {
                trashed: false,
                view: resource.canView,
                edit: resource.canEdit,
                delete: resource.canDelete,
                restore: false,
                forceDelete: false,
            }
        );
    }

    /** Go where a click on a row or card leads, unless it was on something with a click of its own. */
    function open(event: MouseEvent, record: RecordData, url: string | null) {
        if (!url || (event.target as Element).closest(interactive) || window.getSelection()?.toString()) return;
        const id = record[key];
        if (event.metaKey || event.ctrlKey) window.open(url, '_blank');
        else if (simple && url === `${resource.url}/${String(id)}/edit`) setModal({ mode: 'edit', id });
        else router.visit(url);
    }

    /** Where clicking a row goes, if anywhere. */
    function rowUrl(record: RecordData, can: RowPermissions): string | null {
        if (reordering || table.recordUrls === 'none') return null;
        if (table.recordUrls === 'custom') return typeof record._url === 'string' ? record._url : null;
        const id = String(record[key]);
        if (can.trashed) return null;
        if (can.view) return `${resource.url}/${id}`;
        if (can.edit) return `${resource.url}/${id}/edit`;
        return null;
    }

    function removeFilters(keys: string[]) {
        const filters = { ...query.filters };
        for (const name of keys) delete filters[name];
        visit({ filters, page: 1 });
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

    // A new page, search, or filter starts a new selection; polling keeps it.
    const queryKey = JSON.stringify([query, records.current_page]);
    useEffect(() => setSelected([]), [queryKey]);

    // Polling reloads the rows, and what depends on them, in the background.
    const poller = usePoll((table.poll ?? 60) * 1000, { only: ['records', 'summaries', 'indicators'] }, { autoStart: false });
    useEffect(() => {
        if (!table.poll || reordering) return;
        poller.start();
        return poller.stop;
        // eslint-disable-next-line react-hooks/exhaustive-deps
    }, [table.poll, reordering]);

    function sortBy(name: string) {
        const direction = query.sort === name && query.direction === 'asc' ? 'desc' : 'asc';
        visit({ sort: name, direction });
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

    function createButton() {
        const text = t('New :label', { label: lower(label) });
        if (simple && createForm) {
            return (
                <Button icon="plus" onClick={() => setModal({ mode: 'create' })}>
                    {text}
                </Button>
            );
        }
        return (
            <ButtonLink href={`${resource.url}/create`} icon="plus">
                {text}
            </ButtonLink>
        );
    }

    function title(record: RecordData): string {
        return String(get(record, table.columns[0]?.name ?? key) ?? record[key]);
    }

    /** What a cell shows: an editable control when the viewer may edit it, else the value. */
    function cell(column: Column, record: RecordData, can: RowPermissions) {
        const id = record[key];
        return (
            <>
                <div className={`text-gray-950 ${alignment(column).flex}`}>
                    {isEditable(column) && can.edit && !column.name.includes('.') ? (
                        <EditableCell column={column} value={get(record, column.name)} url={`${resource.url}/${String(id)}`} label={`${column.label}: ${title(record)}`} />
                    ) : (
                        <CellValue column={column} value={get(record, column.name)} record={record} />
                    )}
                </div>
                {column.description && <div className="text-xs text-gray-500">{String(get(record, column.description) ?? '')}</div>}
            </>
        );
    }

    /** A row's links and buttons: view, edit, delete, restore, and the table's record actions. */
    function rowActions(record: RecordData, can: RowPermissions) {
        const id = record[key];
        return (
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
                {can.edit &&
                    (simple ? (
                        <button
                            type="button"
                            onClick={() => setModal({ mode: 'edit', id })}
                            className="inline-flex items-center gap-1 font-medium text-(--polypanel-primary-600) hover:text-(--polypanel-primary-700)"
                        >
                            <Icon name="pencil-square" className="size-4" />
                            {t('Edit')}
                        </button>
                    ) : (
                        <Link
                            href={`${resource.url}/${String(id)}/edit`}
                            className="inline-flex items-center gap-1 font-medium text-(--polypanel-primary-600) hover:text-(--polypanel-primary-700)"
                        >
                            <Icon name="pencil-square" className="size-4" />
                            {t('Edit')}
                        </Link>
                    ))}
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
                <ActionList
                    actions={runnable(table.actions).filter((action) => !((record._hiddenActions as string[] | undefined) ?? []).includes(action.name))}
                    url={resource.url}
                    scope="record"
                    payload={{ _record: id }}
                    record={record}
                    ungrouped="menu"
                />
            </div>
        );
    }

    /** The table without rows: why, and what to do next. */
    function emptyState() {
        return (
            <EmptyState
                heading={table.emptyState?.heading ? t(table.emptyState.heading) : t('No :label', { label: lower(pluralLabel) })}
                description={table.emptyState?.description ? t(table.emptyState.description) : null}
                icon={table.emptyState?.icon ?? 'x-mark'}
                filtered={Boolean(query.search) || activeFilters > 0 || Object.values(query.columnSearch ?? {}).some(Boolean)}
                onClear={() => {
                    setSearch('');
                    setColumnSearch({});
                    visit({ search: '', filters: {}, columnSearch: {}, page: 1 });
                }}
            >
                {(table.emptyState?.actions.length ?? 0) > 0
                    ? table.emptyState?.actions.map((action) => <ActionButton key={action.name} action={action} url={resource.url} scope="header" />)
                    : resource.canCreate && createButton()}
            </EmptyState>
        );
    }

    /** The rows as cards, each with its columns stacked: on phones, or on every screen. */
    function cards() {
        const grid = Object.entries(table.contentGrid ?? {})
            .map(([breakpoint, count]) => gridColumns[breakpoint as Breakpoint]?.[Math.min(4, Math.max(1, count)) - 1] ?? '')
            .join(' ');
        const sortable = columns.filter((column) => column.sortable);
        return (
            <div className="space-y-4 p-4" aria-busy={loading}>
                {(selectable || sortable.length > 0) && (
                    <div className="flex flex-wrap items-center gap-3 text-sm">
                        {selectable && (
                            <label className="flex items-center gap-2 text-gray-700">
                                <input type="checkbox" checked={allSelected} onChange={() => setSelected(allSelected ? [] : pageIds)} className="rounded border-gray-300 text-(--polypanel-primary-600)" />
                                {t('Select all')}
                            </label>
                        )}
                        {sortable.length > 0 && (
                            <div className="ms-auto flex items-center gap-2">
                                <label className="flex items-center gap-2">
                                    <span className="text-gray-500">{t('Sort by')}</span>
                                    <select
                                        value={query.sort ?? ''}
                                        onChange={(event) => visit({ sort: event.target.value, direction: 'asc' })}
                                        className="rounded-lg border-0 py-1.5 pe-8 ps-3 text-sm ring-1 ring-gray-300 ring-inset"
                                    >
                                        {!sortable.some((column) => column.name === query.sort) && <option value="">—</option>}
                                        {sortable.map((column) => (
                                            <option key={column.name} value={column.name}>
                                                {t(column.label)}
                                            </option>
                                        ))}
                                    </select>
                                </label>
                                <button
                                    type="button"
                                    onClick={() => visit({ direction: query.direction === 'asc' ? 'desc' : 'asc' })}
                                    className="rounded-lg p-1.5 text-gray-500 ring-1 ring-gray-300 ring-inset hover:bg-gray-50"
                                >
                                    <span className="sr-only">{t(query.direction === 'asc' ? 'Ascending' : 'Descending')}</span>
                                    <Icon name={query.direction === 'asc' ? 'arrow-up' : 'arrow-down'} className="size-4" />
                                </button>
                            </div>
                        )}
                    </div>
                )}
                {!loading && records.data.length === 0 && <div className="py-12 text-center text-sm">{emptyState()}</div>}
                <ul className={`grid grid-cols-1 gap-4 ${grid}`}>
                    {loading && [0, 1, 2].map((card) => <li key={card} aria-hidden="true" className="h-32 animate-pulse rounded-xl bg-gray-100" />)}
                    {rows.map((record, index) => {
                        const id = record[key];
                        const recordGroup = group ? (record._group as { key: string; title: string } | undefined) : undefined;
                        const startsGroup = recordGroup && (index === 0 || (rows[index - 1]._group as { key: string } | undefined)?.key !== recordGroup.key);
                        const folded = recordGroup !== undefined && collapsed.includes(recordGroup.key);
                        const can = permissions(record);
                        const url = rowUrl(record, can);
                        const header = startsGroup && recordGroup && group && (
                            <li key={`group-${recordGroup.key}`} className="col-span-full text-sm font-semibold text-gray-950">
                                {group.collapsible ? (
                                    <button
                                        type="button"
                                        aria-expanded={!folded}
                                        onClick={() => setCollapsed((current) => (folded ? current.filter((name) => name !== recordGroup.key) : [...current, recordGroup.key]))}
                                        className="inline-flex items-center gap-2"
                                    >
                                        <Icon name={folded ? 'chevron-down' : 'chevron-up'} className="size-4 text-gray-400" />
                                        {t(group.label)}: {recordGroup.title}
                                    </button>
                                ) : (
                                    <>
                                        {t(group.label)}: {recordGroup.title}
                                    </>
                                )}
                            </li>
                        );
                        if (folded) return header || null;
                        return [
                            header,
                            <li
                                key={String(id)}
                                onClick={(event) => open(event, record, url)}
                                className={`flex flex-col rounded-xl bg-surface p-4 text-sm shadow-sm ring-1 ${selected.includes(id) ? 'ring-2 ring-(--polypanel-primary-600)' : 'ring-gray-950/10'} ${url ? 'cursor-pointer hover:bg-gray-50' : ''} ${can.trashed ? 'text-gray-500' : ''}`}
                            >
                                <div className="flex flex-1 items-start gap-3">
                                    {selectable && (
                                        <input
                                            type="checkbox"
                                            aria-label={t('Select :title', { title: title(record) })}
                                            checked={selected.includes(id)}
                                            onChange={() => toggle(id)}
                                            className="mt-0.5 rounded border-gray-300 text-(--polypanel-primary-600)"
                                        />
                                    )}
                                    <dl className="min-w-0 flex-1 space-y-2">
                                        {columns.map((column) => (
                                            <div key={column.name} className="flex items-start justify-between gap-4">
                                                {column.label && <dt className="shrink-0 text-gray-500">{t(column.label)}</dt>}
                                                <dd className="min-w-0 text-end break-words" title={cellTooltip(column, get(record, column.name), t)}>
                                                    {cell(column, record, can)}
                                                </dd>
                                            </div>
                                        ))}
                                    </dl>
                                </div>
                                <div className="mt-3 flex justify-end border-t border-gray-200 pt-3">{rowActions(record, can)}</div>
                            </li>,
                        ];
                    })}
                </ul>
            </div>
        );
    }

    return (
        <Layout
            panel={panel}
            title={pluralLabel}
            breadcrumbs={[...(resource.breadcrumbs ?? []).map((crumb) => ({ ...crumb, label: t(crumb.label) })), { label: pluralLabel, url: resource.url }, { label: t('List') }]}
            subNavigation={subNavigation}
            actions={
                <>
                    <ActionList actions={table.headerActions} url={resource.url} scope="header" bindKeys />
                    {table.importer && resource.canCreate && <ImportButton importer={table.importer} url={resource.url} label={pluralLabel} />}
                    {table.exportable && exportButton(t('Export'), records.total)}
                    {resource.canCreate && createButton()}
                </>
            }
        >
            <div className="rounded-xl bg-surface shadow-sm ring-1 ring-gray-950/5">
                <div className="flex flex-wrap items-center justify-between gap-3 border-b border-gray-200 px-4 py-3">
                    <div className="flex items-center gap-3">
                        {selected.length > 0 && (
                            <ActionList actions={table.bulkActions} url={resource.url} scope="bulk" payload={{ _ids: selected }} onDone={(action) => action.deselect && setSelected([])} />
                        )}
                        {table.exportable && selected.length > 0 && exportButton(t('Export selected'), selected.length, selected)}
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
                    <div ref={toolbar} className="relative flex flex-wrap items-center gap-2">
                        {canReorder && (
                            <Button variant={reordering ? 'primary' : 'secondary'} icon="arrows-up-down" onClick={toggleReordering}>
                                {reordering ? t('Done reordering') : t('Reorder')}
                            </Button>
                        )}
                        {groups.length > 0 && (
                            <div className="flex items-center">
                                <label>
                                    <span className="sr-only">{t('Group by')}</span>
                                    <select
                                        value={query.group ?? ''}
                                        onChange={(event) => visit({ group: event.target.value || null, groupDirection: 'asc', page: 1 })}
                                        className={`rounded-lg border-0 py-2 ps-3 pe-8 text-sm ring-1 ring-gray-300 ring-inset focus:ring-2 focus:ring-(--polypanel-primary-600) ${group ? 'rounded-e-none' : ''}`}
                                    >
                                        <option value="">{t('No grouping')}</option>
                                        {groups.map((option) => (
                                            <option key={option.column} value={option.column}>
                                                {t('Group by :label', { label: t(option.label) })}
                                            </option>
                                        ))}
                                    </select>
                                </label>
                                {group && (
                                    <button
                                        type="button"
                                        onClick={() => visit({ groupDirection: query.groupDirection === 'desc' ? 'asc' : 'desc', page: 1 })}
                                        className="-ms-px rounded-e-lg p-2 text-gray-500 ring-1 ring-gray-300 ring-inset hover:bg-gray-50"
                                    >
                                        <span className="sr-only">{query.groupDirection === 'desc' ? t('Groups in descending order') : t('Groups in ascending order')}</span>
                                        <Icon name={query.groupDirection === 'desc' ? 'chevron-down' : 'chevron-up'} className="size-5" />
                                    </button>
                                )}
                            </div>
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
                                    className="w-64 rounded-lg border-0 py-2 pe-3 ps-9 text-sm ring-1 ring-gray-300 ring-inset focus:ring-2 focus:ring-(--polypanel-primary-600)"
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
                                    <span className="absolute -top-1 -end-1 grid size-4 place-items-center rounded-full bg-(--polypanel-primary-600) text-[10px] font-bold text-white">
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
                            <FilterPanel filters={table.filters} values={query.filters} onChange={(filters) => visit({ filters, page: 1 })} onReset={() => visit({ filters: {}, page: 1 })} />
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
                                                className="rounded border-gray-300 text-(--polypanel-primary-600)"
                                            />
                                            {t(column.label)}
                                        </label>
                                    ))}
                            </div>
                        )}
                    </div>
                </div>

                <FilterIndicators indicators={indicators} onRemove={removeFilters} onClear={() => visit({ filters: {}, page: 1 })} />

                {layout.type !== 'table' && <div className={layout.type === 'split' ? cardsBelow[layout.from] : ''}>{cards()}</div>}

                {layout.type !== 'stack' && (
                    <div className={`overflow-x-auto ${layout.type === 'split' ? tableFrom[layout.from] : ''}`}>
                        <table className="min-w-full divide-y divide-gray-200 text-sm">
                            <thead className="bg-gray-50">
                                {columns.some((column) => column.group) && (
                                    <tr className="border-b border-gray-200">
                                        {(reordering || selectable) && <td colSpan={(reordering ? 1 : 0) + (selectable ? 1 : 0)} />}
                                        {columnGroups(columns).map((run, index) =>
                                            run.label ? (
                                                <th key={index} colSpan={run.span} scope="colgroup" className="border-x border-gray-200 px-4 pt-3 pb-2 text-center text-xs font-semibold tracking-wide text-gray-600 uppercase first:border-s-0">
                                                    {t(run.label)}
                                                </th>
                                            ) : (
                                                <td key={index} colSpan={run.span} />
                                            ),
                                        )}
                                        <td className="sticky end-0 bg-gray-50" />
                                    </tr>
                                )}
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
                                                className="rounded border-gray-300 text-(--polypanel-primary-600)"
                                            />
                                        </th>
                                    )}
                                    {columns.map((column) => (
                                        <th key={column.name} scope="col" className={`px-4 py-3 font-semibold whitespace-nowrap text-gray-950 ${alignment(column).text} ${shownFrom(column)}`}>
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
                                {table.searchableIndividually && (
                                    <tr>
                                        {reordering && <td />}
                                        {selectable && <td />}
                                        {columns.map((column) => (
                                            <td key={column.name} className={`px-4 pb-3 ${shownFrom(column)}`}>
                                                {column.searchableIndividually && (
                                                    <input
                                                        type="search"
                                                        aria-label={t('Search :column', { column: t(column.label) })}
                                                        placeholder={t('Search :column', { column: t(column.label) })}
                                                        value={columnSearch[column.name] ?? ''}
                                                        onChange={(event) => searchColumn(column.name, event.target.value)}
                                                        className="block w-full min-w-28 rounded-md border-0 px-2.5 py-1 text-xs font-normal text-gray-950 shadow-sm ring-1 ring-gray-300 ring-inset placeholder:text-gray-400 focus:ring-2 focus:ring-(--polypanel-primary-600)"
                                                    />
                                                )}
                                            </td>
                                        ))}
                                        <td className="sticky end-0 bg-gray-50" />
                                    </tr>
                                )}
                            </thead>
                            <tbody className="divide-y divide-gray-200">
                                {loading &&
                                    [0, 1, 2].map((row) => (
                                        <tr key={row} aria-hidden="true">
                                            <td colSpan={columns.length + 3} className="px-4 py-4">
                                                <div className="h-4 animate-pulse rounded bg-gray-200" />
                                            </td>
                                        </tr>
                                    ))}
                                {!loading && records.data.length === 0 && (
                                    <tr>
                                        <td colSpan={columns.length + 3} className="px-4 py-16 text-center">
                                            {emptyState()}
                                        </td>
                                    </tr>
                                )}
                                {rows.map((record, index) => {
                                    const id = record[key];
                                    const recordGroup = group ? (record._group as { key: string; title: string } | undefined) : undefined;
                                    const previousGroup = index > 0 ? (rows[index - 1]._group as { key: string } | undefined) : undefined;
                                    const startsGroup = recordGroup && (index === 0 || previousGroup?.key !== recordGroup.key);
                                    const folded = recordGroup !== undefined && collapsed.includes(recordGroup.key);
                                    const can = permissions(record);
                                    const url = rowUrl(record, can);
                                    const header = startsGroup && recordGroup && group && (
                                        <tr key={`group-${recordGroup.key}`} className="bg-gray-50">
                                            <th colSpan={columns.length + 3} scope="colgroup" className="px-4 py-2 text-start text-sm font-semibold text-gray-950">
                                                {group.collapsible ? (
                                                    <button
                                                        type="button"
                                                        aria-expanded={!folded}
                                                        onClick={() => setCollapsed((current) => (folded ? current.filter((name) => name !== recordGroup.key) : [...current, recordGroup.key]))}
                                                        className="inline-flex items-center gap-2"
                                                    >
                                                        <Icon name={folded ? 'chevron-down' : 'chevron-up'} className="size-4 text-gray-400" />
                                                        {t(group.label)}: {recordGroup.title}
                                                    </button>
                                                ) : (
                                                    <>
                                                        {t(group.label)}: {recordGroup.title}
                                                    </>
                                                )}
                                            </th>
                                        </tr>
                                    );
                                    if (folded) return header || null;
                                    return [
                                        header,
                                        <tr
                                            key={String(id)}
                                            onClick={(event) => open(event, record, url)}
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
                                            className={`group hover:bg-gray-50 ${url ? 'cursor-pointer' : ''} ${dragging === index ? 'opacity-50' : ''} ${reordering ? 'cursor-grab' : ''} ${can.trashed ? 'text-gray-500' : ''} ${table.striped && index % 2 === 1 ? 'bg-gray-50/60' : ''} ${selected.includes(id) ? 'bg-(--polypanel-primary-50)' : ''}`}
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
                                                        className="rounded border-gray-300 text-(--polypanel-primary-600)"
                                                    />
                                                </td>
                                            )}
                                            {columns.map((column) => (
                                                <td key={column.name} title={cellTooltip(column, get(record, column.name), t)} className={`px-4 py-3 whitespace-nowrap text-gray-700 ${alignment(column).text} ${shownFrom(column)}`}>
                                                    {cell(column, record, can)}
                                                </td>
                                            ))}
                                            <td className="sticky end-0 bg-surface px-4 py-3 text-end whitespace-nowrap shadow-[-8px_0_8px_-8px_rgb(0_0_0/0.08)] rtl:shadow-[8px_0_8px_-8px_rgb(0_0_0/0.08)] group-hover:bg-gray-50">
                                                {rowActions(record, can)}
                                            </td>
                                        </tr>,
                                    ];
                                })}
                            </tbody>
                            {records.data.length > 0 && columns.some((column) => summaries[column.name]?.length) && (
                                <tfoot className="border-t border-gray-200 bg-gray-50">
                                    <tr>
                                        {selectable && <td />}
                                        {columns.map((column) => (
                                            <td key={column.name} className={`px-4 py-3 align-top whitespace-nowrap ${shownFrom(column)}`}>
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
                )}

                <div className="flex flex-wrap items-center justify-between gap-3 border-t border-gray-200 px-4 py-3 text-sm text-gray-700">
                    <p>
                        {loading ? t('Loading…') : records.total > 0 ? t('Showing :from to :to of :total results', { from: records.from ?? 0, to: records.to ?? 0, total: records.total }) : t('No results')}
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
                                            link.active ? 'z-10 bg-(--polypanel-primary-600) text-white ring-(--polypanel-primary-600)' : 'bg-surface hover:bg-gray-50 disabled:text-gray-400'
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

            {modal && <RecordModal resource={resource} state={modal} createForm={createForm} onClose={() => setModal(null)} />}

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

type EmptyStateProps = {
    heading: string;
    description: string | null;
    icon: string;
    /** Whether a search or filters hid every row. */
    filtered: boolean;
    onClear: () => void;
    children: ReactNode;
};

/** What the table shows without rows: why, and what to do next. */
function EmptyState({ heading, description, icon, filtered, onClear, children }: EmptyStateProps) {
    const t = useT();
    return (
        <div className="mx-auto max-w-sm">
            <Icon name={filtered ? 'funnel' : icon} className="mx-auto size-10 rounded-full bg-gray-100 p-2 text-gray-500" />
            <p className="mt-3 font-semibold text-gray-950">{heading}</p>
            {filtered ? (
                <>
                    <p className="mt-1 text-gray-500">{t('Try changing your search or filters.')}</p>
                    <div className="mt-4">
                        <Button variant="secondary" onClick={onClear}>
                            {t('Clear search and filters')}
                        </Button>
                    </div>
                </>
            ) : (
                <>
                    {description && <p className="mt-1 text-gray-500">{description}</p>}
                    <div className="mt-4 flex flex-wrap justify-center gap-3">{children}</div>
                </>
            )}
        </div>
    );
}
