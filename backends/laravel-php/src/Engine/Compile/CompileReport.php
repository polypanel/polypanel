<?php

declare(strict_types=1);

namespace PolyPanel\Engine\Compile;

use PolyPanel\Engine\SchemaRecord;

/**
 * Summary of a `SchemaEngine::compile()` run.
 */
final class CompileReport
{
    /** @var array<int, SchemaRecord> */
    public array $created = [];

    /** @var array<int, SchemaRecord> */
    public array $updated = [];

    /** @var array<int, SchemaRecord> */
    public array $unchanged = [];

    /** @var array<int, SchemaRecord> */
    public array $skipped = [];

    public function record(string $status, SchemaRecord $record): void
    {
        match ($status) {
            'created' => $this->created[] = $record,
            'updated' => $this->updated[] = $record,
            'unchanged' => $this->unchanged[] = $record,
            'skipped' => $this->skipped[] = $record,
            default => null,
        };
    }

    public function total(): int
    {
        return count($this->created) + count($this->updated) + count($this->unchanged) + count($this->skipped);
    }
}
