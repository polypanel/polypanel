<?php

declare(strict_types=1);

namespace PolyPanel\Console;

use Illuminate\Console\Command;
use PolyPanel\Engine\Dynamic\DynamicRecordStore;

/**
 * Rebuilds `dynamic_record_indexes` from `dynamic_records.payload`.
 */
class ReindexCommand extends Command
{
    protected $signature = 'polypanel:reindex {schema_key? : Optional schema key to reindex}';

    protected $description = 'Rebuild dynamic_record_indexes from dynamic_records payloads';

    public function handle(DynamicRecordStore $store): int
    {
        $schemaKey = $this->argument('schema_key');
        $count = $store->reindex(is_string($schemaKey) && $schemaKey !== '' ? $schemaKey : null);

        $this->info("Reindexed {$count} dynamic record(s).");

        return self::SUCCESS;
    }
}
