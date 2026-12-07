<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Compile;

use Illuminate\Support\Facades\File;
use RuntimeException;

/**
 * Scans a directory of declarative `*.json` schema files (e.g. `schemas/`).
 */
class JsonDirectoryScanner implements SchemaScanner
{
    public function __construct(private readonly string $directory) {}

    public function name(): string
    {
        return "JSON directory ({$this->directory})";
    }

    public function scan(): array
    {
        if (! File::isDirectory($this->directory)) {
            return [];
        }

        $compiled = [];
        foreach (File::glob(rtrim($this->directory, '/').'/*.json') as $file) {
            $decoded = json_decode((string) File::get($file), true);
            if (! is_array($decoded)) {
                throw new RuntimeException("Invalid JSON schema file: {$file}");
            }

            $key = isset($decoded['schema_key']) && is_string($decoded['schema_key'])
                ? $decoded['schema_key']
                : pathinfo($file, PATHINFO_FILENAME);

            $compiled[$key] = $decoded;
        }

        return $compiled;
    }
}
