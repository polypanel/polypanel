<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Pagination\LengthAwarePaginator;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Hash;
use Inertia\Inertia;
use Inertia\Response;
use PolyPanel\Engine\Dynamic\DynamicModuleResolver;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Engine\SchemaRecord;
use PolyPanel\Forms\Field;
use PolyPanel\Forms\Form;
use PolyPanel\Infolists\Infolist;
use PolyPanel\Panel;
use PolyPanel\Resource;
use PolyPanel\Tables\Table;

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

        $table = $resource->table(Table::make());
        $query = $resource->query();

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

        // Apply allowlisted search across searchable columns.
        $search = trim((string) $request->input('search', ''));
        $searchableColumns = $table->searchableColumns();
        if ($search !== '' && $searchableColumns !== []) {
            $query->where(function (Builder $builder) use ($searchableColumns, $search): void {
                foreach ($searchableColumns as $index => $column) {
                    $method = $index === 0 ? 'where' : 'orWhere';
                    $builder->{$method}($column, 'like', "%{$search}%");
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

        $query->orderBy($sort, $direction);

        // Pagination with allowlisted per-page options.
        $perPageOptions = $table->getPerPageOptions();
        $requestedPerPage = (int) $request->input('per_page', $perPageOptions[0] ?? 10);
        $perPage = in_array($requestedPerPage, $perPageOptions, true)
            ? $requestedPerPage
            : ($perPageOptions[0] ?? 10);

        /** @var LengthAwarePaginator<int, Model> $paginator */
        $paginator = $query->paginate($perPage)->withQueryString();

        $rows = [];
        foreach ($paginator->items() as $record) {
            $row = $record->toArray();
            $isTrashed = $resource->softDeletes() && method_exists($record, 'trashed') && $record->trashed();
            $row['_can'] = [
                'trashed' => $isTrashed,
                'view' => $resource->canView($user, $record),
                'edit' => ! $isTrashed && $resource->canEdit($user, $record),
                'delete' => ! $isTrashed && $resource->canDelete($user, $record),
                'restore' => $isTrashed && $resource->canRestore($user, $record),
                'forceDelete' => $isTrashed && $resource->canForceDelete($user, $record),
            ];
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
            'table' => $tableSchema,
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
            $form = $resource->form(Form::make());
            $props['createForm'] = [
                'form' => is_array($compiled['form'] ?? null) ? $compiled['form'] : $form->toSchema(),
                'record' => $form->defaults(),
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

        $form = $resource->form(Form::make());
        $compiled = $this->compiledSchema($panel, $resource);

        return Inertia::render('PolyPanel/CreateRecord', [
            'panel' => $panel->toProps($request, $resource->slug()),
            'resource' => $resource->toProps($panel, $user),
            'form' => is_array($compiled['form'] ?? null) ? $compiled['form'] : $form->toSchema(),
            'record' => $form->defaults(),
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

        $form = $resource->form(Form::make());
        $input = $request->all();
        $rules = $form->validationRules($input, $resource->tableName(), $resource->primaryKey(), null, false);
        $validated = $request->validate($rules);

        $data = $this->prepareFormData($form, $validated, false);
        $data = $resource->mutateFormDataBeforeCreate($data);

        $modelClass = $resource->model();

        DB::transaction(static function () use ($modelClass, $data, $resource): void {
            /** @var Model $record */
            $record = new $modelClass();
            $record->forceFill($data);
            $record->save();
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

        $compiled = $this->compiledSchema($panel, $resource);
        $infolistSchema = is_array($compiled['infolist'] ?? null)
            ? $compiled['infolist']
            : (($infolist = $resource->infolist(Infolist::make())) !== null
                ? $infolist->toSchema()
                : $resource->form(Form::make())->toMirroredInfolistSchema());

        return Inertia::render('PolyPanel/ViewRecord', [
            'panel' => $panel->toProps($request, $resource->slug()),
            'resource' => $resource->toProps($panel, $user, $record),
            'infolist' => $infolistSchema,
            'record' => $record->toArray(),
            'recordTitle' => $resource->recordTitle($record),
            'recordUrl' => $panel->url($resource->slug(), (string) $record->getKey()),
            'actions' => [],
            'hiddenActions' => [],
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

        $form = $resource->form(Form::make());
        $compiled = $this->compiledSchema($panel, $resource);
        $recordData = $record->toArray();

        // Never send stored password hashes back to the edit form.
        foreach ($form->flattenFields() as $field) {
            if ($field->getKind() === 'password') {
                $recordData[$field->getName()] = '';
            }
        }

        return Inertia::render('PolyPanel/EditRecord', [
            'panel' => $panel->toProps($request, $resource->slug()),
            'resource' => $resource->toProps($panel, $user, $record),
            'form' => is_array($compiled['form'] ?? null) ? $compiled['form'] : $form->toSchema(),
            'record' => $recordData,
            'recordTitle' => $resource->recordTitle($record),
            'recordUrl' => $panel->url($resource->slug(), (string) $record->getKey()),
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

        $form = $resource->form(Form::make());
        $input = $request->all();
        $rules = $form->validationRules(
            $input,
            $resource->tableName(),
            $resource->primaryKey(),
            $record->getKey(),
            true
        );
        $validated = $request->validate($rules);

        $data = $this->prepareFormData($form, $validated, true);
        $data = $resource->mutateFormDataBeforeSave($data, $record);

        DB::transaction(static function () use ($record, $data, $resource): void {
            $record->forceFill($data);
            $record->save();
            $resource->afterSave($record);
        });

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

        $table = $resource->table(Table::make());
        $column = $table->findColumn($columnName);
        if ($column === null || ! $column->isEditable()) {
            abort(404);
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

    /**
     * Hashes passwords and omits blank passwords on edit.
     *
     * @param  array<string, mixed>  $validated
     * @return array<string, mixed>
     */
    private function prepareFormData(Form $form, array $validated, bool $isUpdate): array
    {
        /** @var array<string, Field> $fieldsByName */
        $fieldsByName = [];
        foreach ($form->flattenFields() as $field) {
            $fieldsByName[$field->getName()] = $field;
        }

        $data = [];
        foreach ($validated as $name => $value) {
            $field = $fieldsByName[$name] ?? null;
            if ($field !== null && $field->getKind() === 'password') {
                if ($isUpdate && ($value === null || $value === '')) {
                    continue;
                }
                if (is_string($value) && $value !== '') {
                    $data[$name] = Hash::make($value);
                }

                continue;
            }

            $data[$name] = $value;
        }

        return $data;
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

        return $record?->schema;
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
