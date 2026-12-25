<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Drivers;

use Illuminate\Support\Facades\Cache;
use PolyPanel\Engine\Drivers\Concerns\ScopesSchemasToTenant;
use PolyPanel\Engine\SchemaRecord;

/**
 * Laravel Cache-backed schema driver with version history, per-tenant isolation, and safe
 * null handling.
 */
class CacheDriver implements SchemaDriver
{
    use ScopesSchemasToTenant;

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

    private function versionsIn(string $scope, string $key): array
    {
        $versions = Cache::get($this->cacheKey($scope, $key), []);
        if (! is_array($versions)) {
            return [];
        }

        $records = [];
        foreach ($versions as $version => $raw) {
            if (! is_array($raw)) {
                continue;
            }
            $records[(int) $version] = new SchemaRecord(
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

    private function keysIn(string $scope): array
    {
        $index = Cache::get($this->cacheKey($scope, '__index'), []);

        return is_array($index) ? array_map('strval', array_values($index)) : [];
    }

    public function forget(string $key): void
    {
        $scope = $this->tenantScope();
        Cache::forget($this->cacheKey($scope, $key));

        $remaining = array_values(array_filter($this->keysIn($scope), static fn (string $item): bool => $item !== $key));
        Cache::forever($this->cacheKey($scope, '__index'), $remaining);
    }

    private function persist(SchemaRecord $record): void
    {
        $scope = $this->tenantScope();
        $versions = Cache::get($this->cacheKey($scope, $record->key), []);
        if (! is_array($versions)) {
            $versions = [];
        }
        $versions[$record->version] = $record->toArray();
        Cache::forever($this->cacheKey($scope, $record->key), $versions);

        $index = $this->keysIn($scope);
        if (! in_array($record->key, $index, true)) {
            $index[] = $record->key;
            Cache::forever($this->cacheKey($scope, '__index'), $index);
        }
    }

    private function cacheKey(string $scope, string $key): string
    {
        return $this->prefix.($scope !== '' ? "@{$scope}." : '').$key;
    }
}
