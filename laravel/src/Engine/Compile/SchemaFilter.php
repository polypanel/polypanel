<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Compile;

/**
 * Transforms or enriches a compiled schema before it is stored in the SchemaDriver.
 */
interface SchemaFilter
{
    /**
     * @param  array<string, mixed>  $schema
     * @return array<string, mixed>
     */
    public function apply(string $key, array $schema): array;
}
