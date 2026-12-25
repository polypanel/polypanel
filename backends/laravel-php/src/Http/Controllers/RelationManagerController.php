<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsToMany;
use Illuminate\Database\Eloquent\Relations\Relation;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Pagination\LengthAwarePaginator;
use Illuminate\Support\Facades\DB;
use PolyPanel\Forms\Form;
use PolyPanel\Panel;
use PolyPanel\RelationManagers\RelationManager;
use PolyPanel\Resource;
use PolyPanel\Tables\Table;
use PolyPanel\Tenancy\TenantContext;

/**
 * Handles JSON listing, CRUD, attach, and detach requests for `RelationManager`s.
 */
class RelationManagerController
{
    public function index(Request $request, string $resourceSlug, string $recordId, string $relationName): JsonResponse
    {
        [$panel, $resource, $owner, $manager] = $this->resolve($request, $resourceSlug, $recordId, $relationName);
        $user = $request->user();

        if (! $resource->canView($user, $owner)) {
            abort(403);
        }

        $relation = $manager->resolveRelation($owner);
        $isPivot = $relation instanceof BelongsToMany;
        $relatedModel = $relation->getRelated();
        $relatedTable = $relatedModel->getTable();
        $table = $manager->table(Table::make());

        $query = $this->relatedQuery($relation);

        $search = trim((string) $request->input('search', ''));
        $searchableColumns = $table->searchableColumns();
        if ($search !== '' && $searchableColumns !== []) {
            $query->where(function (Builder $builder) use ($searchableColumns, $search, $relatedTable): void {
                foreach ($searchableColumns as $index => $column) {
                    $method = $index === 0 ? 'where' : 'orWhere';
                    $col = str_contains($column, '.') ? $column : "{$relatedTable}.{$column}";
                    $builder->{$method}($col, 'like', "%{$search}%");
                }
            });
        }

        $filtersInput = $request->input('filters', []);
        if (! is_array($filtersInput)) {
            $filtersInput = [];
        }
        $activeFilters = [];
        foreach ($table->getFilters() as $filter) {
            $value = $filtersInput[$filter->getName()] ?? null;
            if (! is_string($value) || $value === '') {
                continue;
            }
            $filter->apply($query, $value);
            $activeFilters[$filter->getName()] = $value;
        }

        $sortable = $table->sortableColumns();
        $defaultSort = $table->getDefaultSortColumn() ?? $relatedModel->getKeyName();
        $requestedSort = (string) $request->input('sort', $defaultSort);
        $sort = in_array($requestedSort, $sortable, true) || $requestedSort === $defaultSort ? $requestedSort : $defaultSort;
        $direction = strtolower((string) $request->input('direction', $table->getDefaultSortDirection())) === 'desc' ? 'desc' : 'asc';
        $orderCol = str_contains($sort, '.') ? $sort : "{$relatedTable}.{$sort}";
        $query->orderBy($orderCol, $direction);

        $perPageOptions = $table->getPerPageOptions();
        $requestedPerPage = (int) $request->input('per_page', $perPageOptions[0] ?? 10);
        $perPage = in_array($requestedPerPage, $perPageOptions, true) ? $requestedPerPage : ($perPageOptions[0] ?? 10);

        /** @var LengthAwarePaginator<int, Model> $paginator */
        $paginator = $query->paginate($perPage);

        $rows = [];
        foreach ($paginator->items() as $related) {
            $row = $related->toArray();
            $row['_can'] = [
                'edit' => $manager->allowsEdit($user, $owner, $related),
                'delete' => ! $isPivot && $manager->allowsDelete($user, $owner, $related),
                'detach' => $isPivot && $manager->allowsDetach($user, $owner, $related),
            ];
            $rows[] = $row;
        }

        return response()->json([
            'records' => [
                'data' => $rows,
                'current_page' => $paginator->currentPage(),
                'last_page' => $paginator->lastPage(),
                'per_page' => $paginator->perPage(),
                'from' => $paginator->firstItem(),
                'to' => $paginator->lastItem(),
                'total' => $paginator->total(),
                'links' => [],
            ],
            'query' => [
                'search' => $search,
                'sort' => $sort,
                'direction' => $direction,
                'perPage' => $perPage,
                'filters' => (object) $activeFilters,
            ],
            'indicators' => [],
        ]);
    }

    public function store(Request $request, string $resourceSlug, string $recordId, string $relationName): RedirectResponse
    {
        [$panel, $resource, $owner, $manager] = $this->resolve($request, $resourceSlug, $recordId, $relationName);
        $user = $request->user();

        if (! $resource->canEdit($user, $owner) || ! $manager->allowsCreate($user, $owner)) {
            abort(403);
        }

        $relation = $manager->resolveRelation($owner);
        $relatedModel = $relation->getRelated();
        $form = $manager->form(Form::make());
        $rules = $form->validationRules($request->all(), $relatedModel->getTable(), $relatedModel->getKeyName(), null, false);
        $validated = $request->validate($rules);

        DB::transaction(static function () use ($relation, $relatedModel, $validated): void {
            $class = $relatedModel::class;
            /** @var Model $created */
            $created = new $class();
            $created->forceFill(app(TenantContext::class)->own($validated, $relatedModel->getTable()));
            if ($relation instanceof BelongsToMany) {
                $created->save();
                $relation->attach($created->getKey());
            } else {
                $relation->save($created);
            }
        });

        return redirect()->back();
    }

    public function show(Request $request, string $resourceSlug, string $recordId, string $relationName, string $relatedId): JsonResponse
    {
        [$panel, $resource, $owner, $manager] = $this->resolve($request, $resourceSlug, $recordId, $relationName);
        $user = $request->user();

        if (! $resource->canView($user, $owner)) {
            abort(403);
        }

        $relation = $manager->resolveRelation($owner);
        $relatedKey = $relation->getRelated()->getQualifiedKeyName();
        $related = $this->relatedQuery($relation)->where($relatedKey, $relatedId)->first();
        if ($related === null) {
            abort(404);
        }

        return response()->json(['record' => $related->toArray()]);
    }

    public function update(Request $request, string $resourceSlug, string $recordId, string $relationName, string $relatedId): RedirectResponse
    {
        [$panel, $resource, $owner, $manager] = $this->resolve($request, $resourceSlug, $recordId, $relationName);
        $user = $request->user();

        $relation = $manager->resolveRelation($owner);
        $relatedModel = $relation->getRelated();
        $related = $this->relatedQuery($relation)->where($relatedModel->getQualifiedKeyName(), $relatedId)->first();
        if ($related === null) {
            abort(404);
        }

        if (! $resource->canEdit($user, $owner) || ! $manager->allowsEdit($user, $owner, $related)) {
            abort(403);
        }

        $form = $manager->form(Form::make());
        $rules = $form->validationRules($request->all(), $relatedModel->getTable(), $relatedModel->getKeyName(), $related->getKey(), true);
        $validated = $request->validate($rules);

        $related->forceFill($validated);
        $related->save();

        return redirect()->back();
    }

    public function destroy(Request $request, string $resourceSlug, string $recordId, string $relationName, string $relatedId): RedirectResponse
    {
        [$panel, $resource, $owner, $manager] = $this->resolve($request, $resourceSlug, $recordId, $relationName);
        $user = $request->user();

        $relation = $manager->resolveRelation($owner);
        $relatedModel = $relation->getRelated();
        $related = $this->relatedQuery($relation)->where($relatedModel->getQualifiedKeyName(), $relatedId)->first();
        if ($related === null) {
            abort(404);
        }

        if (! $resource->canEdit($user, $owner) || ! $manager->allowsDelete($user, $owner, $related)) {
            abort(403);
        }

        $related->delete();

        return redirect()->back();
    }

    public function attachable(Request $request, string $resourceSlug, string $recordId, string $relationName): JsonResponse
    {
        [$panel, $resource, $owner, $manager] = $this->resolve($request, $resourceSlug, $recordId, $relationName);
        $user = $request->user();

        if (! $resource->canEdit($user, $owner)) {
            abort(403);
        }

        $relation = $manager->resolveRelation($owner);
        if (! $relation instanceof BelongsToMany) {
            abort(404);
        }

        $relatedModel = $relation->getRelated();
        $keyName = $relatedModel->getKeyName();
        $titleAttr = $manager->getRecordTitleAttribute();
        $attachedIds = $relation->pluck($relatedModel->getQualifiedKeyName())->all();

        $query = app(TenantContext::class)->scope($relatedModel->newQuery(), $relatedModel->getTable());
        if ($attachedIds !== []) {
            $query->whereNotIn($keyName, $attachedIds);
        }
        $q = trim((string) $request->input('q', ''));
        if ($q !== '') {
            $query->where($titleAttr, 'like', "%{$q}%");
        }

        $options = [];
        foreach ($query->orderBy($titleAttr)->limit(50)->get() as $item) {
            $options[] = [
                'value' => (string) $item->getKey(),
                'label' => (string) $item->getAttribute($titleAttr),
            ];
        }

        return response()->json(['options' => $options]);
    }

    public function attach(Request $request, string $resourceSlug, string $recordId, string $relationName): RedirectResponse
    {
        [$panel, $resource, $owner, $manager] = $this->resolve($request, $resourceSlug, $recordId, $relationName);
        $user = $request->user();

        if (! $resource->canEdit($user, $owner) || ! $manager->allowsAttach($user, $owner)) {
            abort(403);
        }

        $relation = $manager->resolveRelation($owner);
        if (! $relation instanceof BelongsToMany) {
            abort(404);
        }

        $ids = $request->input('records', []);
        if (is_array($ids) && $ids !== []) {
            if (! app(TenantContext::class)->ownsAll($relation->getRelated(), $ids)) {
                abort(404);
            }
            $relation->syncWithoutDetaching($ids);
        }

        return redirect()->back();
    }

    public function detach(Request $request, string $resourceSlug, string $recordId, string $relationName): RedirectResponse
    {
        [$panel, $resource, $owner, $manager] = $this->resolve($request, $resourceSlug, $recordId, $relationName);
        $user = $request->user();

        if (! $resource->canEdit($user, $owner)) {
            abort(403);
        }

        $relation = $manager->resolveRelation($owner);
        if (! $relation instanceof BelongsToMany) {
            abort(404);
        }

        $ids = $request->input('records', []);
        if (is_array($ids) && $ids !== []) {
            $relation->detach($ids);
        }

        return redirect()->back();
    }

    /**
     * The owner's related rows, without rows of other tenants a shared pivot table may link to.
     *
     * @param  Relation<Model, Model, mixed>  $relation
     * @return Builder<Model>
     */
    private function relatedQuery(Relation $relation): Builder
    {
        return app(TenantContext::class)->scope($relation->getQuery(), $relation->getRelated()->getTable());
    }

    /**
     * @return array{0: Panel, 1: Resource, 2: Model, 3: RelationManager}
     */
    private function resolve(Request $request, string $resourceSlug, string $recordId, string $relationName): array
    {
        /** @var Panel $panel */
        $panel = $request->attributes->get('polypanel.panel');
        $resource = $panel->findResource($resourceSlug);
        if ($resource === null) {
            abort(404);
        }

        $query = $resource->query();
        if ($resource->softDeletes()) {
            $query->withTrashed();
        }
        $owner = $query->where($resource->primaryKey(), $recordId)->first();
        if ($owner === null) {
            abort(404);
        }

        $manager = $resource->findRelationManager($relationName);
        if ($manager === null) {
            abort(404);
        }

        return [$panel, $resource, $owner, $manager];
    }
}
