<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Drivers;

use PolyPanel\Engine\SchemaRecord;

/**
 * Storage contract for compiled PolyPanel schemas (DB, Cache, or in-memory).
 */
interface SchemaDriver
{
    /**
     * Stores a compiled schema. Implementations must:
     * - Skip creating a new version when the payload hash matches the latest version.
     * - Preserve non-'code' schemas (e.g. 'ai', 'builder') when $source === 'code' unless $force is true.
     *
     * @param  array<string, mixed>  $schema
     * @return array{status: 'created'|'updated'|'unchanged'|'skipped', record: SchemaRecord}
     */
    public function put(
        string $key,
        array $schema,
        string $source = 'code',
        string $status = 'published',
        bool $force = false,
    ): array;

    /**
     * Fetches the latest (or a specific) version of a schema, or null if not found.
     */
    public function get(string $key, ?int $version = null): ?SchemaRecord;

    /**
     * Lists the latest version of every stored schema, optionally filtered by source.
     *
     * @return array<int, SchemaRecord>
     */
    public function all(?string $source = null): array;

    /**
     * Lists all stored versions of a single schema key ordered newest-first.
     *
     * @return array<int, SchemaRecord>
     */
    public function versions(string $key): array;

    /**
     * Removes all versions of a schema.
     */
    public function forget(string $key): void;
}
