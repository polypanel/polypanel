<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Collection;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Pagination\LengthAwarePaginator;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Hash;
use Illuminate\Support\Facades\Storage;
use Inertia\Inertia;
use Inertia\Response;
use PolyPanel\Actions\Action;
use PolyPanel\Actions\ActionContext;
use PolyPanel\Engine\Dynamic\DynamicModuleResolver;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Engine\SchemaRecord;
use PolyPanel\Forms\Field;
use PolyPanel\Forms\FieldAccess;
use PolyPanel\Forms\FileUpload;
use PolyPanel\Forms\Form;
use PolyPanel\Forms\RichEditor;
use PolyPanel\Forms\Select;
use PolyPanel\Infolists\ImageEntry;
use PolyPanel\Infolists\Infolist;
use PolyPanel\Panel;
use PolyPanel\RelationManagers\RelationManager;
use PolyPanel\Resource;
use PolyPanel\Tables\ImageColumn;
use PolyPanel\Tables\Table;
use PolyPanel\Tenancy\TenantContext;
use Symfony\Component\HttpFoundation\Response as HttpResponse;

class ResourceController
{
    public function __construct(
        private readonly SchemaEngine $engine,
        private readonly DynamicModuleResolver $dynamicResolver,
        private readonly DynamicResourceController $dynamicController,
    ) {}

    public function index(Request $request, string $resourceSlug): Response
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->index($request, $panel, $schema);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        if (! $resource->canViewAny($user)) {
            abort(403);
        }

        $access = $this->fieldAccess($panel, $resource, $user);
        $table = $access->table($resource->table(Table::make()));
        $query = $resource->query();

        $eagerRelations = $this->relationNamesFromPaths(
            array_map(static fn ($col): string => $col->getName(), $table->getColumns())
        );
        if ($eagerRelations !== []) {
            $query->with($eagerRelations);
        }

        $filtersInput = $request->input('filters', []);
        if (! is_array($filtersInput)) {
            $filtersInput = [];
        }

        $trashed = false;
        if ($resource->softDeletes()) {
            $trashedFilter = (string) ($filtersInput['trashed'] ?? '');
            if ($trashedFilter === 'with') {
                $query->withTrashed();
            } elseif ($trashedFilter === 'only') {
                $query->onlyTrashed();
                $trashed = true;
            }
        }

        // Apply allowlisted search across searchable columns (including dotted relation columns).
        $search = trim((string) $request->input('search', ''));
        $searchableColumns = $table->searchableColumns();
        if ($search !== '' && $searchableColumns !== []) {
            $query->where(function (Builder $builder) use ($searchableColumns, $search): void {
                foreach ($searchableColumns as $index => $column) {
                    if (str_contains($column, '.')) {
                        [$relation, $attr] = explode('.', $column, 2);
                        $method = $index === 0 ? 'whereHas' : 'orWhereHas';
                        $builder->{$method}($relation, static function (Builder $relQuery) use ($attr, $search): void {
                            $relQuery->where($attr, 'like', "%{$search}%");
                        });
                    } else {
                        $method = $index === 0 ? 'where' : 'orWhere';
                        $builder->{$method}($column, 'like', "%{$search}%");
                    }
                }
            });
        }

        // Apply defined filters and collect active filter indicators.
        $activeFilters = [];
        $indicators = [];
        foreach ($table->getFilters() as $filter) {
            $value = $filtersInput[$filter->getName()] ?? null;
            if (! is_string($value) || $value === '') {
                continue;
            }
            $filter->apply($query, $value);
            $activeFilters[$filter->getName()] = $value;
            $label = $filter->indicator($value);
            if ($label !== null) {
                $indicators[] = [
                    'label' => $label,
                    'remove' => [$filter->getName()],
                ];
            }
        }

        if ($resource->softDeletes() && isset($filtersInput['trashed']) && in_array($filtersInput['trashed'], ['with', 'only'], true)) {
            $activeFilters['trashed'] = (string) $filtersInput['trashed'];
            $indicators[] = [
                'label' => 'Deleted records: '.($filtersInput['trashed'] === 'only' ? 'Only deleted' : 'With deleted'),
                'remove' => ['trashed'],
            ];
        }

        // Apply allowlisted sorting.
        $sortableColumns = $table->sortableColumns();
        $defaultSort = $table->getDefaultSortColumn() ?? $resource->primaryKey();
        $requestedSort = (string) $request->input('sort', $defaultSort);
        $sort = in_array($requestedSort, $sortableColumns, true) || $requestedSort === $defaultSort
            ? $requestedSort
            : $defaultSort;

        $direction = strtolower((string) $request->input('direction', $table->getDefaultSortDirection()));
        $direction = $direction === 'desc' ? 'desc' : 'asc';

        if (! str_contains($sort, '.')) {
            $query->orderBy($sort, $direction);
        } else {
            $query->orderBy($resource->primaryKey(), $direction);
        }

        // Pagination with allowlisted per-page options.
        $perPageOptions = $table->getPerPageOptions();
        $requestedPerPage = (int) $request->input('per_page', $perPageOptions[0] ?? 10);
        $perPage = in_array($requestedPerPage, $perPageOptions, true)
            ? $requestedPerPage
            : ($perPageOptions[0] ?? 10);

        /** @var LengthAwarePaginator<int, Model> $paginator */
        $paginator = $query->paginate($perPage)->withQueryString();

        $imageColumns = [];
        foreach ($table->getColumns() as $column) {
            if ($column instanceof ImageColumn) {
                $imageColumns[$column->getName()] = $column->getDisk();
            }
        }

        $rows = [];
        foreach ($paginator->items() as $record) {
            $row = $access->redact($record->toArray());
            $this->attachFileUrls($row, $imageColumns);
            $isTrashed = $resource->softDeletes() && method_exists($record, 'trashed') && $record->trashed();
            $row['_can'] = [
                'trashed' => $isTrashed,
                'view' => $resource->canView($user, $record),
                'edit' => ! $isTrashed && $resource->canEdit($user, $record),
                'delete' => ! $isTrashed && $resource->canDelete($user, $record),
                'restore' => $isTrashed && $resource->canRestore($user, $record),
                'forceDelete' => $isTrashed && $resource->canForceDelete($user, $record),
            ];
            $hiddenActions = $this->hiddenActionsFor($table, $record, $user);
            if ($hiddenActions !== []) {
                $row['_hiddenActions'] = $hiddenActions;
            }
            $rows[] = $row;
        }

        $links = [];
        foreach ($paginator->linkCollection() as $link) {
            $links[] = [
                'url' => $link['url'],
                'label' => (string) $link['label'],
                'active' => (bool) $link['active'],
            ];
        }

        $compiled = $this->compiledSchema($panel, $resource);
        $tableSchema = is_array($compiled['table'] ?? null)
            ? $compiled['table']
            : $table->toSchema($resource->softDeletes());

        $props = [
            'panel' => $panel->toProps($request, $resource->slug()),
            'resource' => $resource->toProps($panel, $user, null, $trashed),
            'table' => $access->tableSchema($tableSchema),
            'records' => [
                'data' => $rows,
                'current_page' => $paginator->currentPage(),
                'last_page' => $paginator->lastPage(),
                'per_page' => $paginator->perPage(),
                'from' => $paginator->firstItem(),
                'to' => $paginator->lastItem(),
                'total' => $paginator->total(),
                'links' => $links,
            ],
            'summaries' => (object) [],
            'indicators' => $indicators,
            'query' => [
                'search' => $search,
                'sort' => $sort,
                'direction' => $direction,
                'perPage' => $perPage,
                'filters' => (object) $activeFilters,
            ],
        ];

        if ($resource->simple() && $resource->canCreate($user)) {
            $props['createForm'] = [
                'form' => $this->formSchema($access, $compiled),
                'record' => $access->form->defaults(),
            ];
        }

        return Inertia::render('PolyPanel/ListRecords', $props);
    }

    public function create(Request $request, string $resourceSlug): Response
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->create($request, $panel, $schema);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        if (! $resource->canCreate($user)) {
            abort(403);
        }

        $access = $this->fieldAccess($panel, $resource, $user);
        $compiled = $this->compiledSchema($panel, $resource);

        return Inertia::render('PolyPanel/CreateRecord', [
            'panel' => $panel->toProps($request, $resource->slug()),
            'resource' => $resource->toProps($panel, $user),
            'form' => $this->formSchema($access, $compiled),
            'record' => $access->form->defaults(),
        ]);
    }

    public function store(Request $request, string $resourceSlug): RedirectResponse
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->store($request, $panel, $schema);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        if (! $resource->canCreate($user)) {
            abort(403);
        }

        $access = $this->fieldAccess($panel, $resource, $user);
        $form = $access->form;
        $input = $request->all();
        $rules = $form->validationRules($input, $resource->tableName(), $resource->primaryKey(), null, false);
        $validated = $request->validate($rules);

        $this->verifyUploads($request, $form, $validated, null);
        [$data, $pivots] = $this->prepareFormData(
            $resource->form(Form::make()),
            $validated + $access->protectedDefaults(),
            false,
        );
        $data = $resource->mutateFormDataBeforeCreate($data);

        if ($resource->scopedToTenant() && function_exists('app') && app()->bound(\PolyPanel\Tenancy\TenantContext::class)) {
            /** @var \PolyPanel\Tenancy\TenantContext $tenant */
            $tenant = app(\PolyPanel\Tenancy\TenantContext::class);
            if ($tenant->isSingleDatabase() && $tenant->ownershipColumn() !== null) {
                $data[$tenant->ownershipColumn()] = $tenant->id();
            }
        }

        $modelClass = $resource->model();

        DB::transaction(static function () use ($modelClass, $data, $pivots, $resource): void {
            /** @var Model $record */
            $record = new $modelClass();
            $record->forceFill($data);
            $record->save();
            self::syncPivots($record, $pivots);
            $resource->afterCreate($record);
        });

        $this->flash($request, 'success', "{$resource->label()} created.");

        return redirect()->to($panel->url($resource->slug()));
    }

    public function show(Request $request, string $resourceSlug, string $recordId): Response
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->show($request, $panel, $schema, $recordId);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();
        $record = $this->findRecord($resource, $recordId, includeTrashed: true);

        if (! $resource->canView($user, $record)) {
            abort(403);
        }

        $infolist = $resource->infolist(Infolist::make());
        $access = $this->fieldAccess($panel, $resource, $user)->withInfolist($infolist);
        $compiled = $this->compiledSchema($panel, $resource);
        $infolistSchema = is_array($compiled['infolist'] ?? null)
            ? $compiled['infolist']
            : ($infolist !== null
                ? $infolist->toSchema()
                : $resource->form(Form::make())->toMirroredInfolistSchema());

        $infolistSchema = $access->infolistSchema($infolistSchema);

        $entryPaths = $this->extractEntryNames($infolistSchema['fields'] ?? []);
        $eagerRelations = $this->relationNamesFromPaths($entryPaths);
        if ($eagerRelations !== []) {
            $record->load($eagerRelations);
        }

        $recordData = $access->redact($record->toArray());
        $fileDisks = [];
        if ($infolist !== null) {
            foreach ($this->flattenInfolistEntries($infolist) as $entry) {
                if ($entry instanceof ImageEntry) {
                    $fileDisks[$entry->getName()] = $entry->getDisk();
                }
            }
        }
        foreach ($resource->form(Form::make())->flattenFields() as $field) {
            if ($field instanceof FileUpload && ! isset($fileDisks[$field->getName()])) {
                $fileDisks[$field->getName()] = $field->getDisk();
            }
        }
        $this->attachFileUrls($recordData, $fileDisks);

        $table = $resource->table(Table::make());

        return Inertia::render('PolyPanel/ViewRecord', [
            'panel' => $panel->toProps($request, $resource->slug()),
            'resource' => $resource->toProps($panel, $user, $record),
            'infolist' => $infolistSchema,
            'record' => $recordData,
            'recordTitle' => $access->hides($resource->recordTitleAttribute()) ? null : $resource->recordTitle($record),
            'recordUrl' => $panel->url($resource->slug(), (string) $record->getKey()),
            'actions' => $access->actionSchemas(
                array_map(static fn (Action $action): array => $action->toArray(), $table->getActions())
            ),
            'hiddenActions' => $this->hiddenActionsFor($table, $record, $user),
            'relationManagers' => $this->relationManagersProps($panel, $resource, $record, $user),
        ]);
    }

    public function edit(Request $request, string $resourceSlug, string $recordId): Response
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->edit($request, $panel, $schema, $recordId);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();
        $record = $this->findRecord($resource, $recordId, includeTrashed: false);

        if (! $resource->canEdit($user, $record)) {
            abort(403);
        }

        $access = $this->fieldAccess($panel, $resource, $user);
        $form = $access->form;
        $compiled = $this->compiledSchema($panel, $resource);
        $recordData = $access->redact($record->toArray());

        $fileDisks = [];
        // Never send stored password hashes back to the edit form; load pivot IDs and file URLs.
        foreach ($form->flattenFields() as $field) {
            if ($field->getKind() === 'password') {
                $recordData[$field->getName()] = '';
            }
            if ($field instanceof Select && $field->getPivotRelation() !== null) {
                $rel = $field->getPivotRelation();
                if (method_exists($record, $rel)) {
                    $recordData[$field->getName()] = $record->{$rel}()
                        ->pluck($record->{$rel}()->getRelated()->getQualifiedKeyName())
                        ->map(static fn (mixed $id): string => (string) $id)
                        ->values()
                        ->all();
                }
            }
            if ($field instanceof FileUpload) {
                $fileDisks[$field->getName()] = $field->getDisk();
            }
        }
        $this->attachFileUrls($recordData, $fileDisks);

        return Inertia::render('PolyPanel/EditRecord', [
            'panel' => $panel->toProps($request, $resource->slug()),
            'resource' => $resource->toProps($panel, $user, $record),
            'form' => $this->formSchema($access, $compiled),
            'record' => $recordData,
            'recordTitle' => $access->hides($resource->recordTitleAttribute()) ? null : $resource->recordTitle($record),
            'recordUrl' => $panel->url($resource->slug(), (string) $record->getKey()),
            'relationManagers' => $this->relationManagersProps($panel, $resource, $record, $user),
        ]);
    }

    public function update(Request $request, string $resourceSlug, string $recordId): RedirectResponse
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->update($request, $panel, $schema, $recordId);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();
        $record = $this->findRecord($resource, $recordId, includeTrashed: false);

        if (! $resource->canEdit($user, $record)) {
            abort(403);
        }

        $form = $this->fieldAccess($panel, $resource, $user)->form;
        $input = $request->all();
        $rules = $form->validationRules(
            $input,
            $resource->tableName(),
            $resource->primaryKey(),
            $record->getKey(),
            true
        );
        $validated = $request->validate($rules);

        $this->verifyUploads($request, $form, $validated, $record);
        $previousAttributes = $record->getAttributes();
        [$data, $pivots] = $this->prepareFormData($form, $validated, true);
        $data = $resource->mutateFormDataBeforeSave($data, $record);

        DB::transaction(static function () use ($record, $data, $pivots, $resource): void {
            $record->forceFill($data);
            $record->save();
            self::syncPivots($record, $pivots);
            $resource->afterSave($record);
        });

        $this->cleanupReplacedFiles($form, $previousAttributes, $data);

        $this->flash($request, 'success', "{$resource->label()} saved.");

        return redirect()->to($panel->url($resource->slug()));
    }

    public function destroy(Request $request, string $resourceSlug, string $recordId): RedirectResponse
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->destroy($request, $panel, $schema, $recordId);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();
        $record = $this->findRecord($resource, $recordId, includeTrashed: false);

        if (! $resource->canDelete($user, $record)) {
            abort(403);
        }

        DB::transaction(static function () use ($record, $resource): void {
            $resource->beforeDelete($record);
            $record->delete();
            $resource->afterDelete($record);
        });

        $this->flash($request, 'success', "{$resource->label()} deleted.");

        return redirect()->to($panel->url($resource->slug()));
    }

    public function bulkDestroy(Request $request, string $resourceSlug): RedirectResponse
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->bulkDestroy($request, $panel, $schema);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        $ids = $request->input('ids', []);
        if (! is_array($ids) || $ids === []) {
            return redirect()->to($panel->url($resource->slug()));
        }

        $records = $resource->query()->whereIn($resource->primaryKey(), $ids)->get();
        $deleted = 0;

        DB::transaction(static function () use ($records, $resource, $user, &$deleted): void {
            foreach ($records as $record) {
                if (! $resource->canDelete($user, $record)) {
                    continue;
                }
                $resource->beforeDelete($record);
                $record->delete();
                $resource->afterDelete($record);
                $deleted++;
            }
        });

        $this->flash($request, 'success', "Deleted {$deleted} records.");

        return redirect()->to($panel->url($resource->slug()));
    }

    public function restore(Request $request, string $resourceSlug, string $recordId): RedirectResponse
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->restore($request, $panel, $schema, $recordId);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        if (! $resource->softDeletes()) {
            abort(404);
        }

        $record = $this->findRecord($resource, $recordId, includeTrashed: true);

        if (! $resource->canRestore($user, $record)) {
            abort(403);
        }

        DB::transaction(static function () use ($record, $resource): void {
            if (method_exists($record, 'restore')) {
                $record->restore();
            }
            $resource->afterRestore($record);
        });

        $this->flash($request, 'success', "{$resource->label()} restored.");

        return redirect()->to($panel->url($resource->slug()));
    }

    public function forceDestroy(Request $request, string $resourceSlug, string $recordId): RedirectResponse
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->forceDestroy($request, $panel, $schema, $recordId);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        if (! $resource->softDeletes()) {
            abort(404);
        }

        $record = $this->findRecord($resource, $recordId, includeTrashed: true);

        if (! $resource->canForceDelete($user, $record)) {
            abort(403);
        }

        DB::transaction(static function () use ($record, $resource): void {
            $resource->beforeDelete($record);
            $record->forceDelete();
            $resource->afterDelete($record);
        });

        $this->flash($request, 'success', "{$resource->label()} permanently deleted.");

        return redirect()->to($panel->url($resource->slug()));
    }

    public function updateColumn(Request $request, string $resourceSlug, string $recordId, string $columnName): JsonResponse
    {
        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();
        $record = $this->findRecord($resource, $recordId, includeTrashed: false);

        if (! $resource->canEdit($user, $record)) {
            abort(403);
        }

        $access = $this->fieldAccess($panel, $resource, $user);
        $table = $access->table($resource->table(Table::make()));
        $column = $table->findColumn($columnName);
        if ($column === null || ! $column->isEditable()) {
            abort(404);
        }
        if (! $access->canEdit($column->getName())) {
            abort(403);
        }

        $validated = $request->validate([
            'value' => $column->editableValidationRules(),
        ]);

        $record->forceFill([$column->getName() => $validated['value']]);
        $record->save();

        return response()->json([
            'value' => $record->getAttribute($column->getName()),
        ]);
    }

    public function runAction(Request $request, string $resourceSlug, string $scope, string $actionName): RedirectResponse
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->runAction($request, $panel, $schema, $scope, $actionName);
        }

        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        if (! $resource->canViewAny($user)) {
            abort(403);
        }

        $table = $resource->table(Table::make());
        $action = $table->findAction($scope, $actionName);
        if ($action === null) {
            abort(404);
        }

        $validatedData = [];
        $actionForm = $action->getForm()?->forRoles($panel->rolesFor($user));
        if ($actionForm !== null) {
            $rules = $actionForm->validationRules($request->all(), $resource->tableName(), $resource->primaryKey(), null, false);
            $validatedData = $request->validate($rules);
        }

        if ($scope === 'record') {
            $recordKey = $request->input('_record');
            if ($recordKey === null || $recordKey === '') {
                abort(422, 'Missing _record key.');
            }
            $record = $this->findRecord($resource, (string) $recordKey, includeTrashed: true);
            if (! $resource->canView($user, $record) || ! $action->isVisible($record, $user)) {
                abort(403);
            }

            if ($action->isReplicate()) {
                $validatedData = $this->fieldAccess($panel, $resource, $user)->editable($validatedData);
            }

            DB::transaction(static function () use ($action, $record, $validatedData, $user, $scope): void {
                if ($action->isReplicate()) {
                    $replica = $record->replicate($action->getExcludeAttributes() ?: null);
                    if ($validatedData !== []) {
                        $replica->forceFill($validatedData);
                    }
                    $replica->save();
                    $handler = $action->getHandler();
                    if ($handler !== null) {
                        $handler(new ActionContext($replica, new Collection([$replica]), $validatedData, $user, $scope));
                    }

                    return;
                }

                $handler = $action->getHandler();
                if ($handler !== null) {
                    $handler(new ActionContext($record, new Collection([$record]), $validatedData, $user, $scope));
                }
            });
        } elseif ($scope === 'bulk') {
            $ids = $request->input('_ids', $request->input('ids', []));
            if (! is_array($ids) || $ids === []) {
                return redirect()->back();
            }

            $records = $resource->query()
                ->whereIn($resource->primaryKey(), $ids)
                ->get()
                ->filter(static fn (Model $record): bool => $action->isVisible($record, $user))
                ->values();

            $handler = $action->getHandler();
            if ($handler !== null && $records->isNotEmpty()) {
                DB::transaction(static function () use ($handler, $records, $validatedData, $user, $scope): void {
                    $handler(new ActionContext(null, $records, $validatedData, $user, $scope));
                });
            }
        } elseif ($scope === 'header') {
            if (! $action->isVisible(null, $user)) {
                abort(403);
            }
            $handler = $action->getHandler();
            if ($handler !== null) {
                DB::transaction(static function () use ($handler, $validatedData, $user, $scope): void {
                    $handler(new ActionContext(null, new Collection(), $validatedData, $user, $scope));
                });
            }
        } else {
            abort(404);
        }

        $this->flash($request, 'success', $action->getSuccessNotification());

        return redirect()->to($panel->url($resource->slug()));
    }

    public function export(Request $request, string $resourceSlug): HttpResponse
    {
        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        if (! $resource->canViewAny($user)) {
            abort(403);
        }

        $table = $this->fieldAccess($panel, $resource, $user)->table($resource->table(Table::make()));
        if (! $table->isExportable()) {
            abort(404);
        }

        $query = $resource->query();
        $eagerRelations = $this->relationNamesFromPaths(
            array_map(static fn ($col): string => $col->getName(), $table->getColumns())
        );
        if ($eagerRelations !== []) {
            $query->with($eagerRelations);
        }

        $idsParam = trim((string) $request->input('ids', ''));
        if ($idsParam !== '') {
            $ids = array_values(array_filter(explode(',', $idsParam), static fn (string $v): bool => $v !== ''));
            if ($ids !== []) {
                $query->whereIn($resource->primaryKey(), $ids);
            }
        }

        $search = trim((string) $request->input('search', ''));
        $searchableColumns = $table->searchableColumns();
        if ($search !== '' && $searchableColumns !== []) {
            $query->where(function (Builder $builder) use ($searchableColumns, $search): void {
                foreach ($searchableColumns as $index => $column) {
                    if (str_contains($column, '.')) {
                        [$relation, $attr] = explode('.', $column, 2);
                        $method = $index === 0 ? 'whereHas' : 'orWhereHas';
                        $builder->{$method}($relation, static function (Builder $relQuery) use ($attr, $search): void {
                            $relQuery->where($attr, 'like', "%{$search}%");
                        });
                    } else {
                        $method = $index === 0 ? 'where' : 'orWhere';
                        $builder->{$method}($column, 'like', "%{$search}%");
                    }
                }
            });
        }

        $columns = array_values(array_filter(
            $table->getColumns(),
            static fn ($col): bool => ($col->toArray()['format']['type'] ?? 'text') !== 'image'
        ));

        $lines = [];
        $lines[] = implode(',', array_map(fn ($col): string => $this->csvField($col->getLabel()), $columns));

        foreach ($query->get() as $record) {
            $row = $record->toArray();
            $cells = [];
            foreach ($columns as $col) {
                $val = data_get($row, $col->getName());
                $text = is_bool($val) ? ($val ? 'Yes' : 'No') : ($val === null ? '' : (is_scalar($val) ? (string) $val : (string) json_encode($val)));
                $cells[] = $this->csvField($text);
            }
            $lines[] = implode(',', $cells);
        }

        $csv = implode("\r\n", $lines)."\r\n";
        $filename = $resource->slug().'-'.date('Y-m-d').'.csv';

        return response($csv, 200, [
            'Content-Type' => 'text/csv; charset=utf-8',
            'Content-Disposition' => "attachment; filename=\"{$filename}\"",
        ]);
    }

    /**
     * @return array<int, string>
     */
    private function hiddenActionsFor(Table $table, Model $record, mixed $user): array
    {
        $hidden = [];
        foreach ($table->getActions() as $action) {
            if (! $action->isVisible($record, $user)) {
                $hidden[] = $action->getName();
            }
        }

        return $hidden;
    }

    private function csvField(string $text): string
    {
        if ($text !== '' && in_array($text[0], ['=', '+', '-', '@', "\t", "\r"], true) && ! is_numeric($text)) {
            $text = "'".$text;
        }

        if (strpbrk($text, ",\"\n\r") !== false) {
            return '"'.str_replace('"', '""', $text).'"';
        }

        return $text;
    }

    public function upload(Request $request, string $resourceSlug): JsonResponse
    {
        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        if (! $resource->canCreate($user) && ! $resource->canViewAny($user)) {
            abort(403);
        }

        $fieldName = (string) $request->input('field', '');
        $access = $this->fieldAccess($panel, $resource, $user);
        $form = $access->form;
        $uploadField = null;
        foreach ($form->flattenFields() as $field) {
            if ($field instanceof FileUpload && $field->getName() === $fieldName) {
                $uploadField = $field;
                break;
            }
        }

        if ($uploadField === null) {
            abort(404);
        }
        if (! $access->canEdit($fieldName)) {
            abort(403);
        }

        $fileRules = ['required', 'file'];
        if ($uploadField->isImage()) {
            $fileRules[] = 'image';
        }
        if ($uploadField->getMaxSize() !== null) {
            $fileRules[] = 'max:'.$uploadField->getMaxSize();
        }

        $request->validate(['file' => $fileRules]);

        $file = $request->file('file');
        $disk = $uploadField->getDisk();
        $path = $file->store($uploadField->getDirectory(), $disk);

        if ($request->hasSession()) {
            $key = "polypanel.uploads.{$panel->id()}.{$resource->slug()}";
            /** @var array<int, string> $uploaded */
            $uploaded = $request->session()->get($key, []);
            $uploaded[] = $path;
            $request->session()->put($key, array_values(array_unique($uploaded)));
        }

        return response()->json([
            'path' => $path,
            'name' => $file->getClientOriginalName(),
            'url' => Storage::disk($disk)->url($path),
            'size' => $file->getSize(),
        ]);
    }

    public function options(Request $request, string $resourceSlug, string $fieldName): JsonResponse
    {
        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        if (! $resource->canViewAny($user)) {
            abort(403);
        }

        $select = $this->findSelectField($this->fieldAccess($panel, $resource, $user)->form, $fieldName);
        if ($select === null) {
            abort(404);
        }

        $search = (string) $request->input('q', $request->input('search', ''));

        return response()->json([
            'options' => $select->searchRelationshipOptions($search),
        ]);
    }

    public function createOption(Request $request, string $resourceSlug, string $fieldName): JsonResponse
    {
        [$panel, $resource] = $this->resolve($request, $resourceSlug);
        $user = $request->user();

        if (! $resource->canCreate($user)) {
            abort(403);
        }

        $access = $this->fieldAccess($panel, $resource, $user);
        $select = $this->findSelectField($access->form, $fieldName);
        if ($select === null || ! $select->hasRelationship() || $select->getCreateOptionForm() === null) {
            abort(404);
        }
        if (! $access->canEdit($fieldName)) {
            abort(403);
        }

        $table = (string) $select->getRelationshipTable();
        $keyCol = $select->getRelationshipKeyColumn();
        $titleCol = $select->getRelationshipTitleColumn();
        $modalForm = $select->getCreateOptionForm();
        $rules = $modalForm->validationRules($request->all(), $table, $keyCol, null, false);
        $validated = $request->validate($rules);

        $tenant = app(TenantContext::class);
        $modelClass = $select->getRelationshipModel();
        if ($modelClass !== null && is_subclass_of($modelClass, Model::class)) {
            /** @var Model $created */
            $created = new $modelClass();
            $created->forceFill($tenant->own($validated, $table));
            $created->save();
            $id = $created->getKey();
            $label = (string) ($created->getAttribute($titleCol) ?? $id);
        } else {
            $id = DB::table($table)->insertGetId($tenant->own($validated, $table));
            $label = (string) ($validated[$titleCol] ?? $id);
        }

        return response()->json([
            'value' => (string) $id,
            'label' => $label,
        ], 201);
    }

    /**
     * Resolves a published dynamic schema when no code-defined Resource matches `$resourceSlug`.
     *
     * @return array{0: Panel, 1: SchemaRecord}|null
     */
    private function resolveDynamic(Request $request, string $resourceSlug): ?array
    {
        /** @var Panel $panel */
        $panel = $request->attributes->get('polypanel.panel');
        if ($panel->findResource($resourceSlug) !== null || ! $panel->hasDynamicModules()) {
            return null;
        }

        $schema = $this->dynamicResolver->findBySlug($panel, $resourceSlug);

        return $schema !== null ? [$panel, $schema] : null;
    }

    /**
     * @return array{0: Panel, 1: Resource}
     */
    private function resolve(Request $request, string $resourceSlug): array
    {
        /** @var Panel $panel */
        $panel = $request->attributes->get('polypanel.panel');
        $resource = $panel->findResource($resourceSlug);

        if ($resource === null) {
            abort(404);
        }

        return [$panel, $resource];
    }

    /**
     * What `$user` may see and change of the resource's form fields.
     */
    private function fieldAccess(Panel $panel, Resource $resource, mixed $user): FieldAccess
    {
        return new FieldAccess($resource->form(Form::make()), $panel->rolesFor($user));
    }

    /**
     * @param  array<string, mixed>|null  $compiled
     * @return array<string, mixed>
     */
    private function formSchema(FieldAccess $access, ?array $compiled): array
    {
        return is_array($compiled['form'] ?? null)
            ? $access->formSchema($compiled['form'])
            : $access->form->toSchema();
    }

    private function findRecord(Resource $resource, string $recordId, bool $includeTrashed): Model
    {
        $query = $resource->query();
        if ($includeTrashed && $resource->softDeletes()) {
            $query->withTrashed();
        }

        $record = $query->where($resource->primaryKey(), $recordId)->first();
        if ($record === null) {
            abort(404);
        }

        return $record;
    }

    private function findSelectField(Form $form, string $fieldName): ?Select
    {
        foreach ($form->flattenFields() as $field) {
            if ($field instanceof Select && $field->getName() === $fieldName) {
                return $field;
            }
        }

        return null;
    }

    /**
     * Hashes passwords, sanitizes rich text, and separates `Select::pivot()` values from model attributes.
     *
     * @param  array<string, mixed>  $validated
     * @return array{0: array<string, mixed>, 1: array<string, array<int, mixed>>}
     */
    private function prepareFormData(Form $form, array $validated, bool $isUpdate): array
    {
        /** @var array<string, Field> $fieldsByName */
        $fieldsByName = [];
        foreach ($form->flattenFields() as $field) {
            $fieldsByName[$field->getName()] = $field;
        }

        $data = [];
        $pivots = [];
        foreach ($validated as $name => $value) {
            $field = $fieldsByName[$name] ?? null;

            if ($field instanceof Select && $field->getPivotRelation() !== null) {
                $pivots[$field->getPivotRelation()] = is_array($value) ? array_values($value) : [];

                continue;
            }

            if ($field !== null && $field->getKind() === 'password') {
                if ($isUpdate && ($value === null || $value === '')) {
                    continue;
                }
                if (is_string($value) && $value !== '') {
                    $data[$name] = Hash::make($value);
                }

                continue;
            }

            if ($field instanceof RichEditor && is_string($value)) {
                $data[$name] = RichEditor::sanitize($value);

                continue;
            }

            $data[$name] = $value;
        }

        return [$data, $pivots];
    }

    /**
     * @param  array<string, array<int, mixed>>  $pivots
     */
    private static function syncPivots(Model $record, array $pivots): void
    {
        foreach ($pivots as $relationName => $ids) {
            if (! method_exists($record, $relationName)) {
                continue;
            }
            $relation = $record->{$relationName}();
            if (! app(TenantContext::class)->ownsAll($relation->getRelated(), $ids)) {
                abort(404);
            }
            $relation->sync($ids);
        }
    }

    /**
     * Verifies that every submitted `FileUpload` path was uploaded in this session or already belongs to `$record`.
     *
     * @param  array<string, mixed>  $validated
     */
    private function verifyUploads(Request $request, Form $form, array $validated, ?Model $record): void
    {
        /** @var Panel $panel */
        $panel = $request->attributes->get('polypanel.panel');
        $resourceSlug = (string) $request->route('resourceSlug');
        $sessionKey = "polypanel.uploads.{$panel->id()}.{$resourceSlug}";
        /** @var array<int, string> $allowedSessionPaths */
        $allowedSessionPaths = $request->hasSession() ? $request->session()->get($sessionKey, []) : [];

        foreach ($form->flattenFields() as $field) {
            if (! $field instanceof FileUpload) {
                continue;
            }
            $name = $field->getName();
            if (! array_key_exists($name, $validated) || $validated[$name] === null || $validated[$name] === '') {
                continue;
            }

            $existingPaths = $this->normalizeFilePaths($record?->getAttribute($name));
            $submittedPaths = $this->normalizeFilePaths($validated[$name]);

            foreach ($submittedPaths as $path) {
                if (! in_array($path, $allowedSessionPaths, true) && ! in_array($path, $existingPaths, true)) {
                    abort(422, "Unverified upload path for [{$name}].");
                }
            }
        }
    }

    /**
     * Deletes previously stored files that were replaced or removed during update.
     *
     * @param  array<string, mixed>  $previousAttributes
     * @param  array<string, mixed>  $nextData
     */
    private function cleanupReplacedFiles(Form $form, array $previousAttributes, array $nextData): void
    {
        foreach ($form->flattenFields() as $field) {
            if (! $field instanceof FileUpload) {
                continue;
            }
            $name = $field->getName();
            if (! array_key_exists($name, $nextData)) {
                continue;
            }

            $oldPaths = $this->normalizeFilePaths($previousAttributes[$name] ?? null);
            $newPaths = $this->normalizeFilePaths($nextData[$name]);
            $removed = array_diff($oldPaths, $newPaths);

            if ($removed !== []) {
                Storage::disk($field->getDisk())->delete(array_values($removed));
            }
        }
    }

    /**
     * @return array<int, string>
     */
    private function normalizeFilePaths(mixed $value): array
    {
        if (is_string($value) && $value !== '') {
            $decoded = json_decode($value, true);
            if (is_array($decoded)) {
                return array_values(array_filter($decoded, static fn (mixed $v): bool => is_string($v) && $v !== ''));
            }

            return [$value];
        }
        if (is_array($value)) {
            return array_values(array_filter($value, static fn (mixed $v): bool => is_string($v) && $v !== ''));
        }

        return [];
    }

    /**
     * Attaches `_files` map of `{ path: { path, name, url } }` for image columns, entries, and file upload fields.
     *
     * @param  array<string, mixed>  $row
     * @param  array<string, string>  $fieldDisks
     */
    private function attachFileUrls(array &$row, array $fieldDisks): void
    {
        if ($fieldDisks === []) {
            return;
        }

        $files = [];
        foreach ($fieldDisks as $fieldName => $disk) {
            $paths = $this->normalizeFilePaths(data_get($row, $fieldName));
            foreach ($paths as $path) {
                $files[$path] = [
                    'path' => $path,
                    'name' => basename($path),
                    'url' => Storage::disk($disk)->url($path),
                ];
            }
        }

        if ($files !== []) {
            $row['_files'] = $files;
        }
    }

    /**
     * @return array<int, array<string, mixed>>
     */
    private function relationManagersProps(Panel $panel, Resource $resource, Model $record, mixed $user): array
    {
        return array_map(
            static fn (RelationManager $manager): array => $manager->toSchema($panel, $resource, $record, $user),
            $resource->resolveRelationManagers()
        );
    }

    /**
     * @param  array<int, string>  $paths
     * @return array<int, string>
     */
    private function relationNamesFromPaths(array $paths): array
    {
        $relations = [];
        foreach ($paths as $path) {
            if (str_contains($path, '.')) {
                $relations[] = explode('.', $path, 2)[0];
            }
        }

        return array_values(array_unique($relations));
    }

    /**
     * @param  array<int, mixed>  $nodes
     * @return array<int, string>
     */
    private function extractEntryNames(array $nodes): array
    {
        $names = [];
        foreach ($nodes as $node) {
            if (! is_array($node)) {
                continue;
            }
            if (isset($node['schema']) && is_array($node['schema'])) {
                $names = array_merge($names, $this->extractEntryNames($node['schema']));
            } elseif (isset($node['name']) && is_string($node['name'])) {
                $names[] = $node['name'];
            }
        }

        return $names;
    }

    /**
     * @return array<int, Field>
     */
    private function flattenInfolistEntries(Infolist $infolist): array
    {
        return $infolist->flattenEntries();
    }

    /**
     * Reads pre-compiled schema from `SchemaEngine` when `Panel::useCompiledSchemas()` is enabled.
     *
     * @return array<string, mixed>|null
     */
    private function compiledSchema(Panel $panel, Resource $resource): ?array
    {
        if (! $panel->usesCompiledSchemas()) {
            return null;
        }

        $record = $this->engine->get("{$panel->id()}.{$resource->slug()}");

        // Schemas compiled from code hold the relationship options of every tenant sharing the database.
        if ($record?->source === 'code' && app(TenantContext::class)->isSingleDatabase()) {
            return null;
        }

        return $record?->schema;
    }

    public function revisions(Request $request, string $resourceSlug, string $recordId): JsonResponse
    {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->revisions($request, $panel, $schema, $recordId);
        }

        abort(404);
    }

    public function restoreRevision(
        Request $request,
        string $resourceSlug,
        string $recordId,
        string $revisionId,
    ): JsonResponse|RedirectResponse {
        if ([$panel, $schema] = $this->resolveDynamic($request, $resourceSlug)) {
            return $this->dynamicController->restoreRevision($request, $panel, $schema, $recordId, $revisionId);
        }

        abort(404);
    }

    private function flash(Request $request, string $type, string $message): void
    {
        if ($request->hasSession()) {
            $request->session()->flash('polypanel', [
                'type' => $type,
                'message' => $message,
            ]);
        }
    }
}
