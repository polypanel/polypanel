<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Drivers;

use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use PolyPanel\Engine\SchemaRecord;
use PolyPanel\Tenancy\TenantContext;

/**
 * Database-backed schema driver storing versioned JSON schemas in `polypanel_schemas`,
 * with per-instance read memoization, Single-Database `tenant_id` isolation, and
 * automatic Multi-Database per-tenant connection awareness.
 *
 * In a Single-Database tenant, schemas compiled from code outside a tenant (`tenant_id` null)
 * are shared: the tenant reads them until it saves its own version of the key.
 */
class DatabaseDriver implements SchemaDriver
{
    /** @var array<string, SchemaRecord> */
    private array $memo = [];

    /** @var array<string, bool> */
    private array $hasTenantColumnCache = [];

    public function __construct(
        private readonly string $table = 'polypanel_schemas',
        private readonly ?string $connection = null,
    ) {}

    public function put(
        string $key,
        array $schema,
        string $source = 'code',
        string $status = 'published',
        bool $force = false,
    ): array {
        $hash = ArrayDriver::hash($schema);
        $latest = $this->get($key);

        if ($latest !== null) {
            if ($source === 'code' && $latest->source !== 'code' && ! $force) {
                return ['status' => 'skipped', 'record' => $latest];
            }

            if ($latest->hash === $hash && $latest->status === $status) {
                return ['status' => 'unchanged', 'record' => $latest];
            }

            $version = $latest->version + 1;
            $outcome = 'updated';
        } else {
            $version = 1;
            $outcome = 'created';
        }

        $now = now();
        $row = [
            'schema_key' => $key,
            'schema_version' => $version,
            'schema_hash' => $hash,
            'source' => $source,
            'status' => $status,
            'schema_json' => json_encode($schema, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES),
            'created_at' => $now,
            'updated_at' => $now,
        ];

        $tenantId = $this->activeTenantId();
        if ($this->hasTenantColumn()) {
            $row['tenant_id'] = $tenantId;
        }

        $this->baseQuery()->insert($row);

        $record = new SchemaRecord($key, $version, $hash, $source, $status, $schema);
        if ($tenantId === null) {
            // Tenants may have memoized the shared version this one replaces.
            $this->memo = [];
        }
        $prefix = $this->memoPrefix();
        $this->memo["{$prefix}{$key}:latest"] = $record;
        $this->memo["{$prefix}{$key}:{$version}"] = $record;

        return ['status' => $outcome, 'record' => $record];
    }

    public function get(string $key, ?int $version = null): ?SchemaRecord
    {
        $prefix = $this->memoPrefix();
        $memoKey = $version !== null ? "{$prefix}{$key}:{$version}" : "{$prefix}{$key}:latest";
        if (isset($this->memo[$memoKey])) {
            return $this->memo[$memoKey];
        }

        $query = $this->scopedQuery()->where('schema_key', $key);
        if ($version !== null) {
            $query->where('schema_version', $version);
        } else {
            $query->orderByDesc('schema_version');
        }

        $row = $query->first() ?? $this->sharedRow($key, $version);
        if ($row === null) {
            return null;
        }

        $record = $this->hydrate($row);
        $this->memo[$memoKey] = $record;

        return $record;
    }

    public function all(?string $source = null): array
    {
        $rows = $this->scopedQuery()
            ->orderBy('schema_key')
            ->orderByDesc('schema_version')
            ->get();

        $shared = $this->sharedQuery()
            ?->whereNotIn('schema_key', $rows->pluck('schema_key')->unique()->values()->all())
            ->orderBy('schema_key')
            ->orderByDesc('schema_version')
            ->get();
        if ($shared !== null) {
            $rows = $rows->concat($shared)->sortBy('schema_key', SORT_STRING)->values();
        }

        $latestByKey = [];
        foreach ($rows as $row) {
            $key = (string) $row->schema_key;
            if (isset($latestByKey[$key])) {
                continue;
            }
            $record = $this->hydrate($row);
            if ($source !== null && $record->source !== $source) {
                continue;
            }
            $latestByKey[$key] = $record;
        }

        return array_values($latestByKey);
    }

    public function versions(string $key): array
    {
        $rows = $this->scopedQuery()
            ->where('schema_key', $key)
            ->orderByDesc('schema_version')
            ->get();

        $shared = $this->sharedQuery()?->where('schema_key', $key)->orderByDesc('schema_version');
        if ($shared !== null) {
            $oldest = $rows->min('schema_version');
            $rows = $rows->concat($shared->when($oldest !== null, static fn ($q) => $q->where('schema_version', '<', $oldest))->get());
        }

        $records = [];
        foreach ($rows as $row) {
            $records[] = $this->hydrate($row);
        }

        return $records;
    }

    public function forget(string $key): void
    {
        $this->scopedQuery()->where('schema_key', $key)->delete();

        if ($this->activeTenantId() === null) {
            // Tenants may have memoized the shared version that is gone now.
            $this->memo = [];
        }
        $prefix = $this->memoPrefix();
        foreach (array_keys($this->memo) as $memoKey) {
            if (str_starts_with($memoKey, "{$prefix}{$key}:")) {
                unset($this->memo[$memoKey]);
            }
        }
    }

    public function clearMemo(): void
    {
        $this->memo = [];
        $this->hasTenantColumnCache = [];
    }

    private function baseQuery(): \Illuminate\Database\Query\Builder
    {
        return DB::connection($this->resolvedConnection())->table($this->table);
    }

    private function scopedQuery(): \Illuminate\Database\Query\Builder
    {
        $query = $this->baseQuery();
        if ($this->hasTenantColumn()) {
            $tenantId = $this->activeTenantId();
            if ($tenantId !== null) {
                $query->where('tenant_id', $tenantId);
            } else {
                $query->whereNull('tenant_id');
            }
        }

        return $query;
    }

    /**
     * Code-compiled schemas shared with the active tenant, or null outside a tenant.
     */
    private function sharedQuery(): ?\Illuminate\Database\Query\Builder
    {
        if ($this->activeTenantId() === null || ! $this->hasTenantColumn()) {
            return null;
        }

        return $this->baseQuery()->whereNull('tenant_id')->where('source', 'code');
    }

    /**
     * The shared version of `$key` a tenant falls back to: the latest one while the tenant has
     * none of its own, or a specific one its own versions were based on.
     */
    private function sharedRow(string $key, ?int $version): ?object
    {
        $query = $this->sharedQuery()?->where('schema_key', $key);
        if ($query === null) {
            return null;
        }
        if ($version === null) {
            return $query->orderByDesc('schema_version')->first();
        }

        $oldest = $this->scopedQuery()->where('schema_key', $key)->min('schema_version');
        if ($oldest !== null && $version >= (int) $oldest) {
            return null;
        }

        return $query->where('schema_version', $version)->first();
    }

    private function resolvedConnection(): ?string
    {
        if ($this->connection !== null) {
            return $this->connection;
        }

        return DB::getDefaultConnection();
    }

    private function activeTenantId(): ?string
    {
        if (! function_exists('app') || ! app()->bound(TenantContext::class)) {
            return null;
        }
        /** @var TenantContext $ctx */
        $ctx = app(TenantContext::class);

        return $ctx->isSingleDatabase() ? $ctx->idAsString() : null;
    }

    private function hasTenantColumn(): bool
    {
        $conn = $this->resolvedConnection() ?? 'default';
        $cacheKey = "{$conn}:{$this->table}";
        if (! array_key_exists($cacheKey, $this->hasTenantColumnCache)) {
            $this->hasTenantColumnCache[$cacheKey] = Schema::connection($this->resolvedConnection())
                ->hasColumn($this->table, 'tenant_id');
        }

        return $this->hasTenantColumnCache[$cacheKey];
    }

    private function memoPrefix(): string
    {
        $conn = $this->resolvedConnection() ?? 'default';
        $tid = $this->activeTenantId() ?? 'global';

        return "{$conn}|{$tid}|";
    }

    private function hydrate(object $row): SchemaRecord
    {
        $decoded = is_string($row->schema_json)
            ? json_decode($row->schema_json, true)
            : $row->schema_json;

        return new SchemaRecord(
            key: (string) $row->schema_key,
            version: (int) $row->schema_version,
            hash: (string) $row->schema_hash,
            source: (string) $row->source,
            status: (string) $row->status,
            schema: is_array($decoded) ? $decoded : [],
        );
    }
}
