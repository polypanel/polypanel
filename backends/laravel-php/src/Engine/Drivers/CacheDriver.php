<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Drivers;

use Illuminate\Support\Facades\Cache;
use PolyPanel\Engine\SchemaRecord;

/**
 * Laravel Cache-backed schema driver with version history and safe null handling.
 */
class CacheDriver implements SchemaDriver
{
    public function __construct(private readonly string $prefix = 'polypanel.schemas.') {}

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

            $record = new SchemaRecord($key, $latest->version + 1, $hash, $source, $status, $schema);
            $this->persist($record);

            return ['status' => 'updated', 'record' => $record];
        }

        $record = new SchemaRecord($key, 1, $hash, $source, $status, $schema);
        $this->persist($record);

        return ['status' => 'created', 'record' => $record];
    }

    public function get(string $key, ?int $version = null): ?SchemaRecord
    {
        $versions = Cache::get($this->cacheKey($key), []);
        if (! is_array($versions) || $versions === []) {
            return null;
        }

        $raw = $version !== null
            ? ($versions[$version] ?? null)
            : $versions[max(array_keys($versions))];

        if (! is_array($raw)) {
            return null;
        }

        return new SchemaRecord(
            key: (string) $raw['schema_key'],
            version: (int) $raw['schema_version'],
            hash: (string) $raw['schema_hash'],
            source: (string) $raw['source'],
            status: (string) $raw['status'],
            schema: is_array($raw['schema']) ? $raw['schema'] : [],
        );
    }

    public function all(?string $source = null): array
    {
        $index = Cache::get($this->prefix.'__index', []);
        if (! is_array($index)) {
            return [];
        }

        $records = [];
        foreach ($index as $key) {
            $latest = $this->get((string) $key);
            if ($latest === null) {
                continue;
            }
            if ($source !== null && $latest->source !== $source) {
                continue;
            }
            $records[] = $latest;
        }

        return $records;
    }

    public function versions(string $key): array
    {
        $versions = Cache::get($this->cacheKey($key), []);
        if (! is_array($versions) || $versions === []) {
            return [];
        }
        krsort($versions);
        $records = [];
        foreach ($versions as $raw) {
            if (! is_array($raw)) {
                continue;
            }
            $records[] = new SchemaRecord(
                key: (string) $raw['schema_key'],
                version: (int) $raw['schema_version'],
                hash: (string) $raw['schema_hash'],
                source: (string) $raw['source'],
                status: (string) $raw['status'],
                schema: is_array($raw['schema']) ? $raw['schema'] : [],
            );
        }

        return $records;
    }

    public function forget(string $key): void
    {
        Cache::forget($this->cacheKey($key));

        $index = Cache::get($this->prefix.'__index', []);
        if (is_array($index)) {
            $filtered = array_values(array_filter($index, static fn (mixed $item): bool => $item !== $key));
            Cache::forever($this->prefix.'__index', $filtered);
        }
    }

    private function persist(SchemaRecord $record): void
    {
        $versions = Cache::get($this->cacheKey($record->key), []);
        if (! is_array($versions)) {
            $versions = [];
        }
        $versions[$record->version] = $record->toArray();
        Cache::forever($this->cacheKey($record->key), $versions);

        $index = Cache::get($this->prefix.'__index', []);
        if (! is_array($index)) {
            $index = [];
        }
        if (! in_array($record->key, $index, true)) {
            $index[] = $record->key;
            Cache::forever($this->prefix.'__index', $index);
        }
    }

    private function cacheKey(string $key): string
    {
        return $this->prefix.$key;
    }
}
