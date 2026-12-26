<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Dynamic;

use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Engine\SchemaRecord;
use PolyPanel\Tenancy\TenantContext;

/**
 * Unified CRUD and query store for dynamic modules persisted in `dynamic_records`,
 * accelerated by `dynamic_record_indexes` for fast search, filtering, and sorting,
 * with transactional immutable audit logging in `dynamic_record_revisions`.
 */
class DynamicRecordStore
{
    public function __construct(
        private readonly SchemaEngine $engine,
        private readonly SchemaValidatorNormalizer $normalizer,
        private readonly string $recordsTable = 'dynamic_records',
        private readonly string $indexesTable = 'dynamic_record_indexes',
        private readonly string $revisionsTable = 'dynamic_record_revisions',
    ) {}

    private function activeTenantId(?string $explicit = null): ?string
    {
        if ($explicit !== null) {
            return $explicit;
        }

        if (! function_exists('app') || ! app()->bound(TenantContext::class)) {
            return null;
        }

        $ctx = app(TenantContext::class);

        return $ctx->isSingleDatabase() ? $ctx->idAsString() : null;
    }

    private function hasRevisionsTable(): bool
    {
        try {
            return Schema::hasTable($this->revisionsTable);
        } catch (\Throwable) {
            return false;
        }
    }

    /**
     * @param  array<string, mixed>|null  $before
     * @param  array<string, mixed>|null  $after
     * @return array<int, string>
     */
    private function computeChangedFields(?array $before, ?array $after): array
    {
        if ($before === null && $after !== null) {
            $keys = array_keys($after);
            sort($keys);

            return array_values(array_map('strval', $keys));
        }
        if ($before !== null && $after === null) {
            $keys = array_keys($before);
            sort($keys);

            return array_values(array_map('strval', $keys));
        }
        if ($before === null || $after === null) {
            return [];
        }

        $allKeys = array_unique(array_merge(array_keys($before), array_keys($after)));
        sort($allKeys);
        $changed = [];
        foreach ($allKeys as $key) {
            $bExists = array_key_exists($key, $before);
            $aExists = array_key_exists($key, $after);
            if ($bExists !== $aExists || ($before[$key] ?? null) !== ($after[$key] ?? null)) {
                $changed[] = (string) $key;
            }
        }

        return $changed;
    }

    /**
     * @param  array<string, mixed>|null  $before
     * @param  array<string, mixed>|null  $after
     * @param  array{id?: string|null, name?: string|null}|null  $actor
     */
    private function writeRevision(
        int $recordId,
        string $schemaKey,
        int $schemaVersion,
        ?string $tenantId,
        string $action,
        ?array $before,
        ?array $after,
        ?array $actor = null,
    ): void {
        if (! $this->hasRevisionsTable()) {
            return;
        }

        $changed = $this->computeChangedFields($before, $after);
        DB::table($this->revisionsTable)->insert([
            'record_id' => $recordId,
            'schema_key' => $schemaKey,
            'schema_version' => $schemaVersion,
            'tenant_id' => $tenantId,
            'action' => $action,
            'actor_id' => isset($actor['id']) && $actor['id'] !== null ? (string) $actor['id'] : null,
            'actor_name' => isset($actor['name']) && $actor['name'] !== null ? (string) $actor['name'] : null,
            'before_payload' => $before !== null ? json_encode($before, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) : null,
            'after_payload' => $after !== null ? json_encode($after, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) : null,
            'changed_fields' => json_encode($changed, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES),
            'created_at' => now(),
        ]);
    }

    /**
     * @return array<string, mixed>
     */
    private function decodeRowPayload(object $row): array
    {
        $decoded = is_string($row->payload) ? json_decode($row->payload, true) : $row->payload;

        return is_array($decoded) ? $decoded : [];
    }

    /**
     * @param  array<string, mixed>  $payload
     * @param  array<string, mixed>|null  $meta
     * @param  array{id?: string|null, name?: string|null}|null  $actor
     * @return array<string, mixed>
     */
    public function create(
        SchemaRecord $schema,
        array $payload,
        ?string $tenantId = null,
        ?string $context = null,
        ?array $meta = null,
        ?array $actor = null,
    ): array {
        $payload = DeclarativeLogic::applyComputedFields($schema->schema, $payload);
        $now = now();
        $resolvedTenantId = $this->activeTenantId($tenantId);

        $id = DB::transaction(function () use ($schema, $payload, $resolvedTenantId, $context, $meta, $now, $actor): int {
            $id = (int) DB::table($this->recordsTable)->insertGetId([
                'schema_key' => $schema->key,
                'schema_version' => $schema->version,
                'tenant_id' => $resolvedTenantId,
                'context' => $context,
                'payload' => json_encode($payload, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES),
                'meta' => $meta !== null ? json_encode($meta, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES) : null,
                'created_at' => $now,
                'updated_at' => $now,
            ]);

            $this->syncIndexes($id, $schema, $payload);
            $this->writeRevision(
                recordId: $id,
                schemaKey: $schema->key,
                schemaVersion: $schema->version,
                tenantId: $resolvedTenantId,
                action: 'created',
                before: null,
                after: $payload,
                actor: $actor,
            );

            return $id;
        });

        return $this->find($schema->key, $id, false, $schema) ?? ['id' => $id, ...$payload];
    }

    /**
     * @param  array<string, mixed>  $payload
     * @param  array{id?: string|null, name?: string|null}|null  $actor
     * @return array<string, mixed>|null
     */
    public function update(
        SchemaRecord $schema,
        int|string $id,
        array $payload,
        ?array $actor = null,
        string $action = 'updated',
    ): ?array {
        $tenantId = $this->activeTenantId();
        $existingQuery = DB::table($this->recordsTable)
            ->where('schema_key', $schema->key)
            ->where('id', $id)
            ->whereNull('deleted_at');

        if ($tenantId !== null) {
            $existingQuery->where('tenant_id', $tenantId);
        }

        $existing = $existingQuery->first();

        if ($existing === null) {
            return null;
        }

        $beforePayload = $this->decodeRowPayload($existing);
        $payload = DeclarativeLogic::applyComputedFields($schema->schema, $payload);
        $rowTenantId = $existing->tenant_id !== null ? (string) $existing->tenant_id : $tenantId;

        DB::transaction(function () use ($schema, $id, $payload, $tenantId, $rowTenantId, $beforePayload, $actor, $action): void {
            $updateQuery = DB::table($this->recordsTable)->where('id', $id);
            if ($tenantId !== null) {
                $updateQuery->where('tenant_id', $tenantId);
            }
            $updateQuery->update([
                'schema_version' => $schema->version,
                'payload' => json_encode($payload, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES),
                'updated_at' => now(),
            ]);

            $this->syncIndexes((int) $id, $schema, $payload);
            $this->writeRevision(
                recordId: (int) $id,
                schemaKey: $schema->key,
                schemaVersion: $schema->version,
                tenantId: $rowTenantId,
                action: $action,
                before: $beforePayload,
                after: $payload,
                actor: $actor,
            );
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

        if (($tenantId = $this->activeTenantId()) !== null) {
            $query->where('tenant_id', $tenantId);
        }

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

    /**
     * @param  array{id?: string|null, name?: string|null}|null  $actor
     */
    public function delete(string $schemaKey, int|string $id, bool $softDeletes = true, ?array $actor = null): bool
    {
        $tenantId = $this->activeTenantId();
        $baseQuery = DB::table($this->recordsTable)
            ->where('schema_key', $schemaKey)
            ->where('id', $id);

        if ($tenantId !== null) {
            $baseQuery->where('tenant_id', $tenantId);
        }

        if ($softDeletes) {
            return DB::transaction(function () use ($baseQuery, $schemaKey, $id, $tenantId, $actor): bool {
                $existing = (clone $baseQuery)->whereNull('deleted_at')->first();
                if ($existing === null) {
                    return false;
                }
                $updated = (clone $baseQuery)->whereNull('deleted_at')->update(['deleted_at' => now()]);
                if ($updated > 0) {
                    $before = $this->decodeRowPayload($existing);
                    $this->writeRevision(
                        recordId: (int) $id,
                        schemaKey: $schemaKey,
                        schemaVersion: (int) $existing->schema_version,
                        tenantId: $existing->tenant_id !== null ? (string) $existing->tenant_id : $tenantId,
                        action: 'deleted',
                        before: $before,
                        after: $before,
                        actor: $actor,
                    );
                }

                return $updated > 0;
            });
        }

        return $this->forceDelete($schemaKey, $id, $actor);
    }

    /**
     * @param  array<int, int|string>  $ids
     * @param  array{id?: string|null, name?: string|null}|null  $actor
     */
    public function bulkDelete(string $schemaKey, array $ids, bool $softDeletes = true, ?array $actor = null): int
    {
        if ($ids === []) {
            return 0;
        }

        $count = 0;
        foreach ($ids as $id) {
            if ($this->delete($schemaKey, $id, $softDeletes, $actor)) {
                $count++;
            }
        }

        return $count;
    }

    /**
     * @param  array{id?: string|null, name?: string|null}|null  $actor
     */
    public function restore(string $schemaKey, int|string $id, ?array $actor = null): bool
    {
        $tenantId = $this->activeTenantId();

        return DB::transaction(function () use ($schemaKey, $id, $tenantId, $actor): bool {
            $query = DB::table($this->recordsTable)
                ->where('schema_key', $schemaKey)
                ->where('id', $id)
                ->whereNotNull('deleted_at');

            if ($tenantId !== null) {
                $query->where('tenant_id', $tenantId);
            }

            $existing = (clone $query)->first();
            if ($existing === null) {
                return false;
            }

            $updated = $query->update(['deleted_at' => null, 'updated_at' => now()]);
            if ($updated > 0) {
                $payload = $this->decodeRowPayload($existing);
                $this->writeRevision(
                    recordId: (int) $id,
                    schemaKey: $schemaKey,
                    schemaVersion: (int) $existing->schema_version,
                    tenantId: $existing->tenant_id !== null ? (string) $existing->tenant_id : $tenantId,
                    action: 'restored',
                    before: $payload,
                    after: $payload,
                    actor: $actor,
                );
            }

            return $updated > 0;
        });
    }

    /**
     * @param  array{id?: string|null, name?: string|null}|null  $actor
     */
    public function forceDelete(string $schemaKey, int|string $id, ?array $actor = null): bool
    {
        $tenantId = $this->activeTenantId();

        return DB::transaction(function () use ($schemaKey, $id, $tenantId, $actor): bool {
            $query = DB::table($this->recordsTable)
                ->where('schema_key', $schemaKey)
                ->where('id', $id);

            if ($tenantId !== null) {
                $query->where('tenant_id', $tenantId);
            }

            $existing = (clone $query)->first();
            if ($existing === null) {
                return false;
            }

            $deleted = $query->delete();
            if ($deleted > 0) {
                DB::table($this->indexesTable)->where('record_id', $id)->delete();
                $this->writeRevision(
                    recordId: (int) $id,
                    schemaKey: $schemaKey,
                    schemaVersion: (int) $existing->schema_version,
                    tenantId: $existing->tenant_id !== null ? (string) $existing->tenant_id : $tenantId,
                    action: 'force_deleted',
                    before: $this->decodeRowPayload($existing),
                    after: null,
                    actor: $actor,
                );
            }

            return $deleted > 0;
        });
    }

    /**
     * Return immutable revision history for a dynamic record, newest first.
     *
     * @return array<int, array<string, mixed>>
     */
    public function revisions(string $schemaKey, int|string $recordId): array
    {
        if (! $this->hasRevisionsTable()) {
            return [];
        }

        $query = DB::table($this->revisionsTable)
            ->where('schema_key', $schemaKey)
            ->where('record_id', (int) $recordId);

        if (($tenantId = $this->activeTenantId()) !== null) {
            $query->where('tenant_id', $tenantId);
        }

        $rows = $query->orderByDesc('id')->get();
        $out = [];
        foreach ($rows as $row) {
            $before = is_string($row->before_payload) ? json_decode($row->before_payload, true) : $row->before_payload;
            $after = is_string($row->after_payload) ? json_decode($row->after_payload, true) : $row->after_payload;
            $changed = is_string($row->changed_fields) ? json_decode($row->changed_fields, true) : $row->changed_fields;

            $out[] = [
                'id' => (int) $row->id,
                'record_id' => (int) $row->record_id,
                'schema_key' => (string) $row->schema_key,
                'schema_version' => (int) $row->schema_version,
                'tenant_id' => $row->tenant_id !== null ? (string) $row->tenant_id : null,
                'action' => (string) $row->action,
                'actor_id' => $row->actor_id !== null ? (string) $row->actor_id : null,
                'actor_name' => $row->actor_name !== null ? (string) $row->actor_name : null,
                'before_payload' => is_array($before) ? $before : null,
                'after_payload' => is_array($after) ? $after : null,
                'changed_fields' => is_array($changed) ? array_values($changed) : [],
                'created_at' => (string) $row->created_at,
            ];
        }

        return $out;
    }

    /**
     * Revert a dynamic record to a historical revision snapshot inside a transaction,
     * preserving fields that `$roles` are not permitted to edit and appending a `reverted` revision.
     *
     * @param  array<int, string>  $roles
     * @param  array{id?: string|null, name?: string|null}|null  $actor
     * @return array<string, mixed>|null
     */
    public function restoreRevision(
        SchemaRecord $schema,
        int|string $recordId,
        int|string $revisionId,
        array $roles = [],
        ?array $actor = null,
    ): ?array {
        if (! $this->hasRevisionsTable()) {
            return null;
        }

        $tenantId = $this->activeTenantId();
        $revQuery = DB::table($this->revisionsTable)
            ->where('schema_key', $schema->key)
            ->where('record_id', (int) $recordId)
            ->where('id', (int) $revisionId);

        if ($tenantId !== null) {
            $revQuery->where('tenant_id', $tenantId);
        }

        $revRow = $revQuery->first();
        if ($revRow === null) {
            return null;
        }

        $snapshot = is_string($revRow->after_payload) ? json_decode($revRow->after_payload, true) : $revRow->after_payload;
        if (! is_array($snapshot)) {
            $snapshot = is_string($revRow->before_payload) ? json_decode($revRow->before_payload, true) : $revRow->before_payload;
        }
        if (! is_array($snapshot)) {
            return null;
        }

        $recQuery = DB::table($this->recordsTable)
            ->where('schema_key', $schema->key)
            ->where('id', (int) $recordId);

        if ($tenantId !== null) {
            $recQuery->where('tenant_id', $tenantId);
        }

        $existing = $recQuery->first();
        if ($existing === null) {
            return null;
        }

        // Both payloads may predate field renames and defaults of later schema versions.
        $snapshot = DeclarativeLogic::upcastPayload($schema->schema, $snapshot, (int) $revRow->schema_version);
        $currentPayload = DeclarativeLogic::upcastPayload(
            $schema->schema,
            $this->decodeRowPayload($existing),
            (int) $existing->schema_version,
        );
        $restoredPayload = FieldRbac::mergeProtectedValues($schema->schema, $snapshot, $currentPayload, $roles);
        $restoredPayload = DeclarativeLogic::applyComputedFields($schema->schema, $restoredPayload);
        $rowTenantId = $existing->tenant_id !== null ? (string) $existing->tenant_id : $tenantId;

        DB::transaction(function () use ($schema, $recordId, $tenantId, $rowTenantId, $currentPayload, $restoredPayload, $actor): void {
            $upd = DB::table($this->recordsTable)->where('id', (int) $recordId);
            if ($tenantId !== null) {
                $upd->where('tenant_id', $tenantId);
            }
            $upd->update([
                'schema_version' => $schema->version,
                'payload' => json_encode($restoredPayload, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES),
                'deleted_at' => null,
                'updated_at' => now(),
            ]);

            $this->syncIndexes((int) $recordId, $schema, $restoredPayload);
            $this->writeRevision(
                recordId: (int) $recordId,
                schemaKey: $schema->key,
                schemaVersion: $schema->version,
                tenantId: $rowTenantId,
                action: 'reverted',
                before: $currentPayload,
                after: $restoredPayload,
                actor: $actor,
            );
        });

        return $this->find($schema->key, $recordId, false, $schema);
    }

    /**
     * The column `paginate()` sorts by when asked for `$sort`: `id` unless it is sortable.
     */
    public function resolveSort(SchemaRecord $schema, string $sort): string
    {
        $sortable = ['id', 'created_at', 'updated_at', ...$this->sortableColumns($schema->schema)];

        return in_array($sort, $sortable, true) ? $sort : 'id';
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

        if (($tenantId = $this->activeTenantId()) !== null) {
            $query->where('dr.tenant_id', $tenantId);
        }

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

            $query = DB::table($this->recordsTable)
                ->where('schema_key', $targetKey)
                ->whereNull('deleted_at');

            if (($tenantId = $this->activeTenantId()) !== null) {
                $query->where('tenant_id', $tenantId);
            }

            $rows = $query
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

            $rows = app(TenantContext::class)->scope(DB::table($table), $table)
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
