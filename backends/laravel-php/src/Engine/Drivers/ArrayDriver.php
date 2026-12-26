<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Drivers;

use PolyPanel\Engine\Drivers\Concerns\ScopesSchemasToTenant;
use PolyPanel\Engine\SchemaRecord;

/**
 * In-memory schema driver for tests and lightweight runtimes.
 */
class ArrayDriver implements SchemaDriver
{
    use ScopesSchemasToTenant;

    /** @var array<string, array<string, array<int, SchemaRecord>>> Versions by tenant scope and key. */
    private array $store = [];

    public function put(
        string $key,
        array $schema,
        string $source = 'code',
        string $status = 'published',
        bool $force = false,
    ): array {
        $hash = self::hash($schema);
        $latest = $this->get($key);

        if ($latest !== null) {
            if ($source === 'code' && $latest->source !== 'code' && ! $force) {
                return ['status' => 'skipped', 'record' => $latest];
            }

            if ($latest->hash === $hash && $latest->status === $status) {
                return ['status' => 'unchanged', 'record' => $latest];
            }

            $record = new SchemaRecord($key, $latest->version + 1, $hash, $source, $status, $schema);
            $this->store[$this->tenantScope()][$key][$record->version] = $record;

            return ['status' => 'updated', 'record' => $record];
        }

        $record = new SchemaRecord($key, 1, $hash, $source, $status, $schema);
        $this->store[$this->tenantScope()][$key][1] = $record;

        return ['status' => 'created', 'record' => $record];
    }

    private function versionsIn(string $scope, string $key): array
    {
        return $this->store[$scope][$key] ?? [];
    }

    private function keysIn(string $scope): array
    {
        return array_map('strval', array_keys($this->store[$scope] ?? []));
    }

    public function forget(string $key): void
    {
        unset($this->store[$this->tenantScope()][$key]);
    }

    /**
     * @param  array<string, mixed>  $schema
     */
    public static function hash(array $schema): string
    {
        return hash('sha256', (string) json_encode($schema, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES));
    }
}
