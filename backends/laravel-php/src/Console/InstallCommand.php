<?php

declare(strict_types=1);

namespace PolyPanel\Console;

use Illuminate\Console\Command;
use Illuminate\Support\Facades\File;

/**
 * Publishes `@polypanel/react` Inertia page stubs into `resources/js/pages/PolyPanel/`.
 */
class InstallCommand extends Command
{
    protected $signature = 'polypanel:install {--force : Overwrite existing files}';

    protected $description = 'Install PolyPanel Inertia page stubs for @polypanel/react';

    private const PAGES = [
        'Dashboard',
        'ListRecords',
        'CreateRecord',
        'EditRecord',
        'ViewRecord',
        'ModuleBuilder',
    ];

    public function handle(): int
    {
        $force = (bool) $this->option('force');
        $pagesDir = resource_path('js/pages/PolyPanel');
        File::ensureDirectoryExists($pagesDir);

        foreach (self::PAGES as $page) {
            $target = "{$pagesDir}/{$page}.tsx";
            if (File::exists($target) && ! $force) {
                $this->line("Skipped existing {$target}");

                continue;
            }

            File::put($target, "export { default } from '@polypanel/react/pages/{$page}';\n");
            $this->info("Created {$target}");
        }

        $this->newLine();
        $this->info('PolyPanel installed. Next steps:');
        $this->line("  1. Install `@polypanel/react` and import `@polypanel/react/theme.css` in your CSS.");
        $this->line("  2. Register a Panel in your AppServiceProvider using `PolyPanel::register(Panel::make()...)`.");
        $this->line("  3. Create a resource with `php artisan make:polypanel-resource Product`.");

        return self::SUCCESS;
    }
}
