<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Drivers;

use Illuminate\Support\Facades\DB;
use PolyPanel\Engine\SchemaRecord;

/**
 * Database-backed schema driver storing versioned JSON schemas in `polypanel_schemas`,
 * with per-instance read memoization and safe null handling.
 */
class DatabaseDriver implements SchemaDriver
{
    /** @var array<string, SchemaRecord> */
    private array $memo = [];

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
        $this->query()->insert([
            'schema_key' => $key,
            'schema_version' => $version,
            'schema_hash' => $hash,
            'source' => $source,
            'status' => $status,
            'schema_json' => json_encode($schema, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES),
            'created_at' => $now,
            'updated_at' => $now,
        ]);

        $record = new SchemaRecord($key, $version, $hash, $source, $status, $schema);
        $this->memo["{$key}:latest"] = $record;
        $this->memo["{$key}:{$version}"] = $record;

        return ['status' => $outcome, 'record' => $record];
    }

    public function get(string $key, ?int $version = null): ?SchemaRecord
    {
        $memoKey = $version !== null ? "{$key}:{$version}" : "{$key}:latest";
        if (isset($this->memo[$memoKey])) {
            return $this->memo[$memoKey];
        }

        $query = $this->query()->where('schema_key', $key);
        if ($version !== null) {
            $query->where('schema_version', $version);
        } else {
            $query->orderByDesc('schema_version');
        }

        $row = $query->first();
        if ($row === null) {
            return null;
        }

        $record = $this->hydrate($row);
        $this->memo[$memoKey] = $record;

        return $record;
    }

    public function all(?string $source = null): array
    {
        $rows = $this->query()
            ->orderBy('schema_key')
            ->orderByDesc('schema_version')
            ->get();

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
        $rows = $this->query()
            ->where('schema_key', $key)
            ->orderByDesc('schema_version')
            ->get();

        $records = [];
        foreach ($rows as $row) {
            $records[] = $this->hydrate($row);
        }

        return $records;
    }

    public function forget(string $key): void
    {
        $this->query()->where('schema_key', $key)->delete();

        foreach (array_keys($this->memo) as $memoKey) {
            if (str_starts_with($memoKey, "{$key}:")) {
                unset($this->memo[$memoKey]);
            }
        }
    }

    public function clearMemo(): void
    {
        $this->memo = [];
    }

    private function query(): \Illuminate\Database\Query\Builder
    {
        return DB::connection($this->connection)->table($this->table);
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
