<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Drivers;

use PolyPanel\Engine\SchemaRecord;

/**
 * In-memory schema driver for tests and lightweight runtimes.
 */
class ArrayDriver implements SchemaDriver
{
    /** @var array<string, array<int, SchemaRecord>> */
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
            $this->store[$key][$record->version] = $record;

            return ['status' => 'updated', 'record' => $record];
        }

        $record = new SchemaRecord($key, 1, $hash, $source, $status, $schema);
        $this->store[$key][1] = $record;

        return ['status' => 'created', 'record' => $record];
    }

    public function get(string $key, ?int $version = null): ?SchemaRecord
    {
        if (! isset($this->store[$key]) || $this->store[$key] === []) {
            return null;
        }

        if ($version !== null) {
            return $this->store[$key][$version] ?? null;
        }

        $max = max(array_keys($this->store[$key]));

        return $this->store[$key][$max];
    }

    public function all(?string $source = null): array
    {
        $records = [];
        foreach (array_keys($this->store) as $key) {
            $latest = $this->get($key);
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
        if (! isset($this->store[$key]) || $this->store[$key] === []) {
            return [];
        }
        $list = $this->store[$key];
        krsort($list);

        return array_values($list);
    }

    public function forget(string $key): void
    {
        unset($this->store[$key]);
    }

    /**
     * @param  array<string, mixed>  $schema
     */
    public static function hash(array $schema): string
    {
        return hash('sha256', (string) json_encode($schema, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES));
    }
}
