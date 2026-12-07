<?php

declare(strict_types=1);

namespace PolyPanel\Engine;

/**
 * Immutable representation of a compiled schema stored in a SchemaDriver.
 */
final readonly class SchemaRecord
{
    /**
     * @param  array<string, mixed>  $schema
     */
    public function __construct(
        public string $key,
        public int $version,
        public string $hash,
        public string $source,
        public string $status,
        public array $schema,
    ) {}

    /**
     * @return array<string, mixed>
     */
    public function toArray(): array
    {
        return [
            'schema_key' => $this->key,
            'schema_version' => $this->version,
            'schema_hash' => $this->hash,
            'source' => $this->source,
            'status' => $this->status,
            'schema' => $this->schema,
        ];
    }
}
