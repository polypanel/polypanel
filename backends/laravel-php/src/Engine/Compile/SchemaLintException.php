<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Compile;

use RuntimeException;

/**
 * Thrown when a compiled or runtime-registered schema fails `SchemaLinter` safety checks.
 */
class SchemaLintException extends RuntimeException
{
    /**
     * @param  array<int, string>  $errors
     */
    public function __construct(
        public readonly string $schemaKey,
        public readonly array $errors,
    ) {
        parent::__construct(
            "Schema [{$schemaKey}] failed lint checks:\n- ".implode("\n- ", $errors)
        );
    }
}
