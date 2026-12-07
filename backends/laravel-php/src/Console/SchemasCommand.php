<?php

declare(strict_types=1);

namespace PolyPanel\Console;

use Illuminate\Console\Command;
use PolyPanel\Engine\SchemaEngine;

/**
 * Lists all compiled schemas currently stored in the active SchemaDriver.
 */
class SchemasCommand extends Command
{
    protected $signature = 'polypanel:schemas {--source= : Filter by source (code, ai, builder)}';

    protected $description = 'List all compiled PolyPanel schemas and their versions';

    public function handle(SchemaEngine $engine): int
    {
        $source = $this->option('source');
        $records = $engine->all(is_string($source) && $source !== '' ? $source : null);

        if ($records === []) {
            $this->warn('No compiled schemas found. Run `php artisan polypanel:compile` first.');

            return self::SUCCESS;
        }

        $rows = [];
        foreach ($records as $record) {
            $rows[] = [
                $record->key,
                'v'.$record->version,
                $record->source,
                $record->status,
                substr($record->hash, 0, 12),
            ];
        }

        $this->table(['Key', 'Version', 'Source', 'Status', 'Hash'], $rows);

        return self::SUCCESS;
    }
}
