<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Compile;

/**
 * Discovers and produces canonical JSON schemas during `polypanel:compile`.
 */
interface SchemaScanner
{
    public function name(): string;

    /**
     * Returns a map of `schema_key => canonical_schema_array`.
     *
     * @return array<string, array<string, mixed>>
     */
    public function scan(): array;
}
