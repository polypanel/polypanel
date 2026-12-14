<?php

declare(strict_types=1);

namespace PolyPanel;

use Illuminate\Support\Facades\Route;
use Illuminate\Support\ServiceProvider;
use PolyPanel\Console\CompileCommand;
use PolyPanel\Console\DynamicTablesCommand;
use PolyPanel\Console\InstallCommand;
use PolyPanel\Console\MakeResourceCommand;
use PolyPanel\Console\ReindexCommand;
use PolyPanel\Console\SchemasCommand;
use PolyPanel\Console\SchemasTableCommand;
use PolyPanel\Engine\Compile\JsonDirectoryScanner;
use PolyPanel\Engine\Compile\PanelResourceScanner;
use PolyPanel\Engine\Compile\SchemaLinter;
use PolyPanel\Engine\Drivers\ArrayDriver;
use PolyPanel\Engine\Drivers\CacheDriver;
use PolyPanel\Engine\Drivers\DatabaseDriver;
use PolyPanel\Engine\Drivers\SchemaDriver;
use PolyPanel\Engine\Dynamic\DynamicModuleResolver;
use PolyPanel\Engine\Dynamic\DynamicRecordStore;
use PolyPanel\Engine\Dynamic\SchemaValidatorNormalizer;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Http\Controllers\DashboardController;
use PolyPanel\Http\Controllers\LocaleController;
use PolyPanel\Http\Controllers\ResourceController;
use PolyPanel\Http\Middleware\EnsurePanelAccess;

class PolyPanelServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->mergeConfigFrom(__DIR__.'/../config/polypanel.php', 'polypanel');

        $this->app->singleton(PanelRegistry::class, static fn (): PanelRegistry => new PanelRegistry());

        $this->app->singleton(SchemaDriver::class, static function (): SchemaDriver {
            $driver = (string) config('polypanel.engine.driver', 'cache');

            return match ($driver) {
                'database' => new DatabaseDriver(
                    table: (string) config('polypanel.engine.table', 'polypanel_schemas'),
                    connection: config('polypanel.engine.connection'),
                ),
                'array' => new ArrayDriver(),
                default => new CacheDriver((string) config('polypanel.engine.cache_prefix', 'polypanel.schemas.')),
            };
        });

        $this->app->singleton(SchemaEngine::class, static function ($app): SchemaEngine {
            $engine = new SchemaEngine($app->make(SchemaDriver::class));
            $engine->registerScanner(new PanelResourceScanner($app->make(PanelRegistry::class)), priority: 10);

            $jsonPath = config('polypanel.engine.json_path');
            if (is_string($jsonPath) && $jsonPath !== '') {
                $engine->registerScanner(new JsonDirectoryScanner($jsonPath), priority: 20);
            }

            $engine->registerFilter(new SchemaLinter(), priority: 10);

            return $engine;
        });

        $this->app->singleton(SchemaValidatorNormalizer::class, static fn (): SchemaValidatorNormalizer => new SchemaValidatorNormalizer());
        $this->app->singleton(DynamicModuleResolver::class, static fn ($app): DynamicModuleResolver => new DynamicModuleResolver($app->make(SchemaEngine::class)));
        $this->app->singleton(DynamicRecordStore::class, static fn ($app): DynamicRecordStore => new DynamicRecordStore(
            $app->make(SchemaEngine::class),
            $app->make(SchemaValidatorNormalizer::class),
        ));
    }

    public function boot(): void
    {
        if ($this->app->runningInConsole()) {
            $this->publishes([
                __DIR__.'/../config/polypanel.php' => config_path('polypanel.php'),
            ], 'polypanel-config');

            $this->commands([
                InstallCommand::class,
                MakeResourceCommand::class,
                SchemasTableCommand::class,
                DynamicTablesCommand::class,
                ReindexCommand::class,
                CompileCommand::class,
                SchemasCommand::class,
            ]);
        }

        $this->app->booted(function (): void {
            $registry = $this->app->make(PanelRegistry::class);

            foreach ($registry->all() as $panel) {
                $this->registerPanelRoutes($panel);
            }
        });
    }

    private function registerPanelRoutes(Panel $panel): void
    {
        $prefix = trim($panel->getPath(), '/');
        $panelId = $panel->id();

        Route::middleware($panel->getMiddleware())
            ->prefix($prefix)
            ->group(static function () use ($panelId): void {
                Route::post('/locale', [LocaleController::class, 'update'])
                    ->defaults('panelId', $panelId)
                    ->name("polypanel.{$panelId}.locale");
            });

        $middleware = $panel->getMiddleware();
        if ($panel->requiresAuthentication()) {
            $middleware = array_merge($middleware, $panel->getAuthMiddleware());
        }
        $middleware[] = EnsurePanelAccess::class.':'.$panelId;

        Route::middleware($middleware)
            ->prefix($prefix)
            ->name("polypanel.{$panelId}.")
            ->group(static function (): void {
                Route::get('/', [DashboardController::class, 'index'])->name('dashboard');
                Route::get('/widgets/{widget}', [DashboardController::class, 'widget'])
                    ->whereNumber('widget')
                    ->name('widget');

                Route::get('/{resourceSlug}', [ResourceController::class, 'index'])->name('resources.index');
                Route::post('/{resourceSlug}', [ResourceController::class, 'store'])->name('resources.store');
                Route::get('/{resourceSlug}/create', [ResourceController::class, 'create'])->name('resources.create');
                Route::post('/{resourceSlug}/bulk-delete', [ResourceController::class, 'bulkDestroy'])->name('resources.bulk-delete');
                Route::post('/{resourceSlug}/{recordId}/restore', [ResourceController::class, 'restore'])->name('resources.restore');
                Route::delete('/{resourceSlug}/{recordId}/force', [ResourceController::class, 'forceDestroy'])->name('resources.force-delete');
                Route::patch('/{resourceSlug}/{recordId}/columns/{columnName}', [ResourceController::class, 'updateColumn'])->name('resources.update-column');
                Route::get('/{resourceSlug}/{recordId}/edit', [ResourceController::class, 'edit'])->name('resources.edit');
                Route::get('/{resourceSlug}/{recordId}', [ResourceController::class, 'show'])->name('resources.show');
                Route::put('/{resourceSlug}/{recordId}', [ResourceController::class, 'update'])->name('resources.update');
                Route::delete('/{resourceSlug}/{recordId}', [ResourceController::class, 'destroy'])->name('resources.destroy');
            });
    }
}
