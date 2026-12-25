<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Dynamic;

use Illuminate\Support\Facades\DB;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Engine\SchemaRecord;

/**
 * Unified CRUD and query store for dynamic modules persisted in `dynamic_records`,
 * accelerated by `dynamic_record_indexes` for fast search, filtering, and sorting.
 */
class DynamicRecordStore
{
    public function __construct(
        private readonly SchemaEngine $engine,
        private readonly SchemaValidatorNormalizer $normalizer,
        private readonly string $recordsTable = 'dynamic_records',
        private readonly string $indexesTable = 'dynamic_record_indexes',
    ) {}

    /**
     * @param  array<string, mixed>  $payload
     * @param  array<string, mixed>|null  $meta
     * @return array<string, mixed>
     */
    public function create(
        SchemaRecord $schema,
        array $payload,
        ?string $tenantId = null,
        ?string $context = null,
        ?array $meta = null,
    ): array {
        $payload = DeclarativeLogic::applyComputedFields($schema->schema, $payload);
        $now = now();

        $id = DB::transaction(function () use ($schema, $payload, $tenantId, $context, $meta, $now): int {
            $id = (int) DB::table($this->recordsTable)->insertGetId([
                'schema_key' => $schema->key,
                'schema_version' => $schema->version,
                'tenant_id' => $tenantId,
                'context' => $context,
                'payload' => json_encode($payload, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES),
                'meta' => $meta !== null ? json_encode($meta, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) : null,
                'created_at' => $now,
                'updated_at' => $now,
            ]);

            $this->syncIndexes($id, $schema, $payload);

            return $id;
        });

        return $this->find($schema->key, $id, false, $schema) ?? ['id' => $id, ...$payload];
    }

    /**
     * @param  array<string, mixed>  $payload
     * @return array<string, mixed>|null
     */
    public function update(SchemaRecord $schema, int|string $id, array $payload): ?array
    {
        $existing = DB::table($this->recordsTable)
            ->where('schema_key', $schema->key)
            ->where('id', $id)
            ->whereNull('deleted_at')
            ->first();

        if ($existing === null) {
            return null;
        }

        $payload = DeclarativeLogic::applyComputedFields($schema->schema, $payload);

        DB::transaction(function () use ($schema, $id, $payload): void {
            DB::table($this->recordsTable)
                ->where('id', $id)
                ->update([
                    'schema_version' => $schema->version,
                    'payload' => json_encode($payload, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES),
                    'updated_at' => now(),
                ]);

            $this->syncIndexes((int) $id, $schema, $payload);
        });

        return $this->find($schema->key, $id, false, $schema);
    }

    /**
     * @return array<string, mixed>|null
     */
    public function find(string $schemaKey, int|string $id, bool $withTrashed = false, ?SchemaRecord $schema = null): ?array
    {
        $query = DB::table($this->recordsTable)
            ->where('schema_key', $schemaKey)
            ->where('id', $id);

        if (! $withTrashed) {
            $query->whereNull('deleted_at');
        }

        $row = $query->first();
        if ($row === null) {
            return null;
        }

        $resolvedSchema = $schema ?? $this->engine->get($schemaKey);
        $softDeletes = $resolvedSchema !== null
            ? (bool) ($resolvedSchema->schema['resource']['softDeletes'] ?? true)
            : true;

        return $this->hydrateRow($row, $softDeletes, $resolvedSchema);
    }

    public function delete(string $schemaKey, int|string $id, bool $softDeletes = true): bool
    {
        $query = DB::table($this->recordsTable)
            ->where('schema_key', $schemaKey)
            ->where('id', $id);

        if ($softDeletes) {
            return $query->whereNull('deleted_at')->update(['deleted_at' => now()]) > 0;
        }

        return DB::transaction(function () use ($query, $id): bool {
            DB::table($this->indexesTable)->where('record_id', $id)->delete();

            return $query->delete() > 0;
        });
    }

    /**
     * @param  array<int, int|string>  $ids
     */
    public function bulkDelete(string $schemaKey, array $ids, bool $softDeletes = true): int
    {
        if ($ids === []) {
            return 0;
        }

        $query = DB::table($this->recordsTable)
            ->where('schema_key', $schemaKey)
            ->whereIn('id', $ids);

        if ($softDeletes) {
            return $query->whereNull('deleted_at')->update(['deleted_at' => now()]);
        }

        return DB::transaction(function () use ($query, $ids): int {
            DB::table($this->indexesTable)->whereIn('record_id', $ids)->delete();

            return $query->delete();
        });
    }

    public function restore(string $schemaKey, int|string $id): bool
    {
        return DB::table($this->recordsTable)
            ->where('schema_key', $schemaKey)
            ->where('id', $id)
            ->whereNotNull('deleted_at')
            ->update(['deleted_at' => null, 'updated_at' => now()]) > 0;
    }

    public function forceDelete(string $schemaKey, int|string $id): bool
    {
        return DB::transaction(function () use ($schemaKey, $id): bool {
            DB::table($this->indexesTable)->where('record_id', $id)->delete();

            return DB::table($this->recordsTable)
                ->where('schema_key', $schemaKey)
                ->where('id', $id)
                ->delete() > 0;
        });
    }

    /**
     * Paginates dynamic records with index-backed search, filtering, and sorting.
     *
     * @param  array{search?: string, sort?: string, direction?: string, per_page?: int, page?: int, filters?: array<string, string>, base_url?: string}  $params
     * @return array<string, mixed>
     */
    public function paginate(SchemaRecord $schema, array $params): array
    {
        $softDeletes = (bool) ($schema->schema['resource']['softDeletes'] ?? true);
        $filtersInput = $params['filters'] ?? [];
        $search = trim((string) ($params['search'] ?? ''));

        $query = DB::table($this->recordsTable.' as dr')
            ->select('dr.*')
            ->where('dr.schema_key', $schema->key);

        if ($softDeletes) {
            $trashed = $filtersInput['trashed'] ?? '';
            if ($trashed === 'only') {
                $query->whereNotNull('dr.deleted_at');
            } elseif ($trashed !== 'with') {
                $query->whereNull('dr.deleted_at');
            }
        }

        // Search across searchable columns using dynamic_record_indexes.
        $searchableColumns = $this->searchableColumns($schema->schema);
        if ($search !== '' && $searchableColumns !== []) {
            $query->whereExists(function ($sub) use ($schema, $searchableColumns, $search): void {
                $sub->select(DB::raw(1))
                    ->from($this->indexesTable.' as idx')
                    ->whereColumn('idx.record_id', 'dr.id')
                    ->where('idx.schema_key', $schema->key)
                    ->whereIn('idx.field_path', $searchableColumns)
                    ->where('idx.val_string', 'like', "%{$search}%");
            });
        }

        // Apply defined filters via dynamic_record_indexes.
        $tableFilters = is_array($schema->schema['table']['filters'] ?? null) ? $schema->schema['table']['filters'] : [];
        foreach ($tableFilters as $filter) {
            if (! is_array($filter)) {
                continue;
            }
            $name = (string) ($filter['name'] ?? '');
            $column = (string) ($filter['column'] ?? $name);
            $type = (string) ($filter['type'] ?? 'select');
            $value = $filtersInput[$name] ?? null;
            if (! is_string($value) || $value === '' || $name === 'trashed') {
                continue;
            }

            $query->whereExists(function ($sub) use ($schema, $column, $type, $value): void {
                $sub->select(DB::raw(1))
                    ->from($this->indexesTable.' as fidx')
                    ->whereColumn('fidx.record_id', 'dr.id')
                    ->where('fidx.schema_key', $schema->key)
                    ->where('fidx.field_path', $column);

                if ($type === 'ternary') {
                    $boolStr = ($value === 'true' || $value === '1') ? '1' : '0';
                    $sub->where('fidx.val_string', $boolStr);
                } else {
                    $sub->where('fidx.val_string', $value);
                }
            });
        }

        // Sorting: id / created_at directly, or via left join on dynamic_record_indexes.
        $sort = (string) ($params['sort'] ?? 'id');
        $direction = strtolower((string) ($params['direction'] ?? 'desc')) === 'asc' ? 'asc' : 'desc';
        $sortableColumns = $this->sortableColumns($schema->schema);

        if ($sort === 'id' || $sort === 'created_at' || $sort === 'updated_at') {
            $query->orderBy("dr.{$sort}", $direction);
        } elseif (in_array($sort, $sortableColumns, true)) {
            $query->leftJoin($this->indexesTable.' as sidx', function ($join) use ($schema, $sort): void {
                $join->on('sidx.record_id', '=', 'dr.id')
                    ->where('sidx.schema_key', '=', $schema->key)
                    ->where('sidx.field_path', '=', $sort);
            });
            $query->orderByRaw("COALESCE(sidx.val_number, 0) {$direction}, sidx.val_string {$direction}");
        } else {
            $query->orderBy('dr.id', 'desc');
        }

        $perPage = max(1, (int) ($params['per_page'] ?? 10));
        $page = max(1, (int) ($params['page'] ?? 1));
        $total = (clone $query)->count('dr.id');
        $lastPage = max(1, (int) ceil($total / $perPage));
        $page = min($page, $lastPage);

        $rows = $query
            ->forPage($page, $perPage)
            ->get()
            ->map(fn (object $row): array => $this->hydrateRow($row, $softDeletes, $schema))
            ->all();

        $from = $total > 0 ? (($page - 1) * $perPage) + 1 : null;
        $to = $total > 0 ? min($total, $page * $perPage) : null;

        return [
            'data' => $rows,
            'current_page' => $page,
            'last_page' => $lastPage,
            'per_page' => $perPage,
            'from' => $from,
            'to' => $to,
            'total' => $total,
            'links' => [],
        ];
    }

    /**
     * Rebuilds `dynamic_record_indexes` for one or all schemas.
     */
    public function reindex(?string $schemaKey = null): int
    {
        $query = DB::table($this->recordsTable);
        if ($schemaKey !== null) {
            $query->where('schema_key', $schemaKey);
        }

        $count = 0;
        foreach ($query->get() as $row) {
            $key = (string) $row->schema_key;
            $schema = $this->engine->get($key, (int) $row->schema_version) ?? $this->engine->get($key);
            if ($schema === null) {
                continue;
            }
            $payload = is_string($row->payload) ? json_decode($row->payload, true) : $row->payload;
            $this->syncIndexes((int) $row->id, $schema, is_array($payload) ? $payload : []);
            $count++;
        }

        return $count;
    }

    /**
     * @param  array<string, mixed>  $payload
     */
    private function syncIndexes(int $recordId, SchemaRecord $schema, array $payload): void
    {
        DB::table($this->indexesTable)->where('record_id', $recordId)->delete();

        $indexedPaths = $this->indexedFields($schema->schema);
        $rows = [];

        foreach ($indexedPaths as $path => $kind) {
            if (! array_key_exists($path, $payload)) {
                continue;
            }
            $val = $payload[$path];
            if ($val === null || is_array($val)) {
                continue;
            }

            $valString = is_bool($val) ? ($val ? '1' : '0') : (string) $val;
            $valNumber = is_numeric($val) && ! is_bool($val) ? (float) $val : null;
            $valDate = ($kind === 'date' || $kind === 'date_time') ? (string) $val : null;

            $rows[] = [
                'record_id' => $recordId,
                'schema_key' => $schema->key,
                'field_path' => $path,
                'val_string' => $valString,
                'val_number' => $valNumber,
                'val_date' => $valDate,
            ];
        }

        if ($rows !== []) {
            DB::table($this->indexesTable)->insert($rows);
        }
    }

    /**
     * Collects fields that should be indexed (explicit `indexed: true`, searchable/sortable columns,
     * and filter columns).
     *
     * @param  array<string, mixed>  $schema
     * @return array<string, string>
     */
    private function indexedFields(array $schema): array
    {
        $fieldsByName = [];
        foreach ($this->normalizer->flattenFormFields($schema) as $field) {
            $name = (string) ($field['name'] ?? '');
            if ($name !== '') {
                $fieldsByName[$name] = (string) ($field['kind'] ?? 'text');
            }
        }

        $indexed = [];
        foreach ($this->normalizer->flattenFormFields($schema) as $field) {
            $name = (string) ($field['name'] ?? '');
            if ($name !== '' && (($field['indexed'] ?? false) === true)) {
                $indexed[$name] = (string) ($field['kind'] ?? 'text');
            }
        }

        foreach (($schema['table']['columns'] ?? []) as $col) {
            if (! is_array($col)) {
                continue;
            }
            $name = (string) ($col['name'] ?? '');
            if ($name !== '' && (($col['searchable'] ?? false) || ($col['sortable'] ?? false))) {
                $indexed[$name] = $fieldsByName[$name] ?? 'text';
            }
        }

        foreach (($schema['table']['filters'] ?? []) as $filter) {
            if (! is_array($filter)) {
                continue;
            }
            $col = (string) ($filter['column'] ?? $filter['name'] ?? '');
            if ($col !== '' && $col !== 'deleted_at') {
                $indexed[$col] = $fieldsByName[$col] ?? 'text';
            }
        }

        return $indexed;
    }

    /**
     * @param  array<string, mixed>  $schema
     * @return array<int, string>
     */
    private function searchableColumns(array $schema): array
    {
        $cols = [];
        foreach (($schema['table']['columns'] ?? []) as $col) {
            if (is_array($col) && ($col['searchable'] ?? false) === true && isset($col['name'])) {
                $cols[] = (string) $col['name'];
            }
        }

        return $cols;
    }

    /**
     * @param  array<string, mixed>  $schema
     * @return array<int, string>
     */
    private function sortableColumns(array $schema): array
    {
        $cols = [];
        foreach (($schema['table']['columns'] ?? []) as $col) {
            if (is_array($col) && ($col['sortable'] ?? false) === true && isset($col['name'])) {
                $cols[] = (string) $col['name'];
            }
        }

        return $cols;
    }

    /**
     * Resolves select options for a Hybrid Relation (`dynamic ↔ dynamic` or `dynamic ↔ SQL table`).
     *
     * @param  array<string, mixed>  $relation
     * @return array<int, array{value: string, label: string}>
     */
    public function resolveRelationOptions(array $relation, int $limit = 200): array
    {
        $target = (string) ($relation['target'] ?? '');

        if ($target === 'dynamic') {
            $targetKey = trim((string) ($relation['schema_key'] ?? ''));
            $titleField = trim((string) ($relation['title_field'] ?? ''));
            if ($targetKey === '' || $titleField === '') {
                return [];
            }

            $rows = DB::table($this->recordsTable)
                ->where('schema_key', $targetKey)
                ->whereNull('deleted_at')
                ->orderByDesc('id')
                ->limit($limit)
                ->get();

            $options = [];
            foreach ($rows as $row) {
                $payload = is_string($row->payload) ? json_decode($row->payload, true) : $row->payload;
                $label = is_array($payload) && isset($payload[$titleField]) && $payload[$titleField] !== ''
                    ? (string) $payload[$titleField]
                    : "#{$row->id}";
                $options[] = [
                    'value' => (string) $row->id,
                    'label' => $label,
                ];
            }

            return $options;
        }

        if ($target === 'table') {
            $table = (string) ($relation['table'] ?? '');
            $titleCol = (string) ($relation['title_column'] ?? '');
            $valueCol = (string) ($relation['value_column'] ?? 'id');
            $ident = '/^[a-zA-Z_][a-zA-Z0-9_]*$/';
            if (preg_match($ident, $table) !== 1 || preg_match($ident, $titleCol) !== 1 || preg_match($ident, $valueCol) !== 1) {
                return [];
            }

            $rows = DB::table($table)
                ->select([$valueCol, $titleCol])
                ->limit($limit)
                ->get();

            $options = [];
            foreach ($rows as $row) {
                $val = $row->{$valueCol} ?? null;
                if ($val === null) {
                    continue;
                }
                $options[] = [
                    'value' => (string) $val,
                    'label' => (string) ($row->{$titleCol} ?? "#{$val}"),
                ];
            }

            return $options;
        }

        return [];
    }

    /**
     * @return array<string, mixed>
     */
    private function hydrateRow(object $row, bool $softDeletes = true, ?SchemaRecord $schema = null): array
    {
        $payload = is_string($row->payload) ? json_decode($row->payload, true) : $row->payload;
        $data = is_array($payload) ? $payload : [];
        $storedVersion = (int) $row->schema_version;

        if ($schema !== null) {
            if ($storedVersion < $schema->version) {
                $data = DeclarativeLogic::upcastPayload($schema->schema, $data, $storedVersion);
            }
            $data = DeclarativeLogic::applyComputedFields($schema->schema, $data);
        }

        $isTrashed = $softDeletes && $row->deleted_at !== null;
        $hiddenActions = $schema !== null
            ? DeclarativeLogic::hiddenWorkflowActions($schema->schema, $data)
            : [];

        return array_merge($data, [
            'id' => (int) $row->id,
            '_schema_version' => $storedVersion,
            'created_at' => $row->created_at,
            'updated_at' => $row->updated_at,
            'deleted_at' => $row->deleted_at,
            '_hiddenActions' => $hiddenActions,
            '_can' => [
                'trashed' => $isTrashed,
                'view' => true,
                'edit' => ! $isTrashed,
                'delete' => ! $isTrashed,
                'restore' => $isTrashed && $softDeletes,
                'forceDelete' => $isTrashed && $softDeletes,
            ],
        ]);
    }
}
