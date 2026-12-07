<?php

declare(strict_types=1);

namespace PolyPanel\Console;

use Illuminate\Console\Command;
use PolyPanel\Engine\SchemaEngine;

/**
 * Compiles all registered panels, resources, and declarative JSON schemas into the configured driver.
 */
class CompileCommand extends Command
{
    protected $signature = 'polypanel:compile {--force : Overwrite AI or builder-managed schemas}';

    protected $description = 'Compile PolyPanel resources and JSON schemas into the schema store';

    public function handle(SchemaEngine $engine): int
    {
        $force = (bool) $this->option('force');

        $this->info('Compiling PolyPanel schemas...');

        $report = $engine->compile(
            force: $force,
            onScanner: function (string $name, int $current, int $total): void {
                $this->line("  [{$current}/{$total}] Scanning: {$name}");
            }
        );

        $this->newLine();
        $this->table(
            ['Created', 'Updated', 'Unchanged', 'Skipped', 'Total'],
            [[
                count($report->created),
                count($report->updated),
                count($report->unchanged),
                count($report->skipped),
                $report->total(),
            ]]
        );

        $this->info('PolyPanel schema compilation complete.');

        return self::SUCCESS;
    }
}
