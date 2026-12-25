<?php

declare(strict_types=1);

namespace PolyPanel;

use Illuminate\Support\Facades\Route;
use Illuminate\Support\ServiceProvider;
use PolyPanel\Console\CompileCommand;
use PolyPanel\Console\DynamicTablesCommand;
use PolyPanel\Console\EjectCommand;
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
        $this->app->singleton(\PolyPanel\Tenancy\TenantContext::class, static fn (): \PolyPanel\Tenancy\TenantContext => new \PolyPanel\Tenancy\TenantContext());
        $this->app->singleton(\PolyPanel\Tenancy\TenantDatabaseManager::class, static fn ($app): \PolyPanel\Tenancy\TenantDatabaseManager => new \PolyPanel\Tenancy\TenantDatabaseManager(
            $app->make(\PolyPanel\Tenancy\TenantContext::class),
        ));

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
                EjectCommand::class,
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
            ->group(static function () use ($panel, $panelId): void {
                Route::post('/locale', [LocaleController::class, 'update'])
                    ->defaults('panelId', $panelId)
                    ->name("polypanel.{$panelId}.locale");

                if ($panel->hasLogin()) {
                    Route::get('/login', [\PolyPanel\Http\Controllers\AuthController::class, 'showLogin'])
                        ->defaults('panelId', $panelId)
                        ->name("polypanel.{$panelId}.login");
                    Route::post('/login', [\PolyPanel\Http\Controllers\AuthController::class, 'login'])
                        ->defaults('panelId', $panelId)
                        ->name("polypanel.{$panelId}.login.store");

                    if ($panel->hasRegistration()) {
                        Route::get('/register', [\PolyPanel\Http\Controllers\AuthController::class, 'showRegister'])
                            ->defaults('panelId', $panelId)
                            ->name("polypanel.{$panelId}.register");
                        Route::post('/register', [\PolyPanel\Http\Controllers\AuthController::class, 'register'])
                            ->defaults('panelId', $panelId)
                            ->name("polypanel.{$panelId}.register.store");
                    }
                }
            });

        $middleware = $panel->getMiddleware();
        if ($panel->requiresAuthentication() && ! $panel->hasLogin()) {
            $middleware = array_merge($middleware, $panel->getAuthMiddleware());
        }
        $middleware[] = EnsurePanelAccess::class.':'.$panelId;

        $defineAppRoutes = static function () use ($panel): void {
            Route::get('/', [DashboardController::class, 'index'])->name('dashboard');
            Route::get('/search', [\PolyPanel\Http\Controllers\GlobalSearchController::class, 'index'])->name('search');
            Route::get('/widgets/{widget}', [DashboardController::class, 'widget'])
                ->whereNumber('widget')
                ->name('widget');

            if ($panel->hasBuilder()) {
                Route::get('/builder', [\PolyPanel\Http\Controllers\BuilderController::class, 'index'])->name('builder.index');
                Route::post('/builder/modules', [\PolyPanel\Http\Controllers\BuilderController::class, 'store'])->name('builder.store');
                Route::get('/builder/modules/{schemaKey}', [\PolyPanel\Http\Controllers\BuilderController::class, 'show'])->name('builder.show');
                Route::post('/builder/modules/{schemaKey}/publish', [\PolyPanel\Http\Controllers\BuilderController::class, 'publish'])->name('builder.publish');
                Route::post('/builder/modules/{schemaKey}/rollback', [\PolyPanel\Http\Controllers\BuilderController::class, 'rollback'])->name('builder.rollback');
                Route::post('/builder/modules/{schemaKey}/preview', [\PolyPanel\Http\Controllers\BuilderController::class, 'preview'])->name('builder.preview');
                Route::delete('/builder/modules/{schemaKey}', [\PolyPanel\Http\Controllers\BuilderController::class, 'destroy'])->name('builder.destroy');
            }

            Route::get('/{resourceSlug}', [ResourceController::class, 'index'])->name('resources.index');
            Route::post('/{resourceSlug}', [ResourceController::class, 'store'])->name('resources.store');
            Route::get('/{resourceSlug}/create', [ResourceController::class, 'create'])->name('resources.create');
            Route::get('/{resourceSlug}/export', [ResourceController::class, 'export'])->name('resources.export');
            Route::post('/{resourceSlug}/upload', [ResourceController::class, 'upload'])->name('resources.upload');
            Route::get('/{resourceSlug}/options/{fieldName}', [ResourceController::class, 'options'])->name('resources.options');
            Route::post('/{resourceSlug}/options/{fieldName}', [ResourceController::class, 'createOption'])->name('resources.create-option');
            Route::post('/{resourceSlug}/actions/{scope}/{actionName}', [ResourceController::class, 'runAction'])->name('resources.action');
            Route::post('/{resourceSlug}/bulk-delete', [ResourceController::class, 'bulkDestroy'])->name('resources.bulk-delete');
            Route::post('/{resourceSlug}/{recordId}/restore', [ResourceController::class, 'restore'])->name('resources.restore');
            Route::delete('/{resourceSlug}/{recordId}/force', [ResourceController::class, 'forceDestroy'])->name('resources.force-delete');
            Route::patch('/{resourceSlug}/{recordId}/columns/{columnName}', [ResourceController::class, 'updateColumn'])->name('resources.update-column');
            Route::get('/{resourceSlug}/{recordId}/revisions', [ResourceController::class, 'revisions'])->name('resources.revisions');
            Route::post('/{resourceSlug}/{recordId}/revisions/{revisionId}/restore', [ResourceController::class, 'restoreRevision'])->name('resources.revisions.restore');

            Route::get('/{resourceSlug}/{recordId}/relations/{relationName}', [\PolyPanel\Http\Controllers\RelationManagerController::class, 'index'])->name('relations.index');
            Route::post('/{resourceSlug}/{recordId}/relations/{relationName}', [\PolyPanel\Http\Controllers\RelationManagerController::class, 'store'])->name('relations.store');
            Route::get('/{resourceSlug}/{recordId}/relations/{relationName}/attachable', [\PolyPanel\Http\Controllers\RelationManagerController::class, 'attachable'])->name('relations.attachable');
            Route::post('/{resourceSlug}/{recordId}/relations/{relationName}/attach', [\PolyPanel\Http\Controllers\RelationManagerController::class, 'attach'])->name('relations.attach');
            Route::post('/{resourceSlug}/{recordId}/relations/{relationName}/detach', [\PolyPanel\Http\Controllers\RelationManagerController::class, 'detach'])->name('relations.detach');
            Route::get('/{resourceSlug}/{recordId}/relations/{relationName}/{relatedId}', [\PolyPanel\Http\Controllers\RelationManagerController::class, 'show'])->name('relations.show');
            Route::put('/{resourceSlug}/{recordId}/relations/{relationName}/{relatedId}', [\PolyPanel\Http\Controllers\RelationManagerController::class, 'update'])->name('relations.update');
            Route::delete('/{resourceSlug}/{recordId}/relations/{relationName}/{relatedId}', [\PolyPanel\Http\Controllers\RelationManagerController::class, 'destroy'])->name('relations.destroy');

            Route::get('/{resourceSlug}/{recordId}/edit', [ResourceController::class, 'edit'])->name('resources.edit');
            Route::get('/{resourceSlug}/{recordId}', [ResourceController::class, 'show'])->name('resources.show');
            Route::put('/{resourceSlug}/{recordId}', [ResourceController::class, 'update'])->name('resources.update');
            Route::delete('/{resourceSlug}/{recordId}', [ResourceController::class, 'destroy'])->name('resources.destroy');
        };

        Route::middleware($middleware)
            ->prefix($prefix)
            ->name("polypanel.{$panelId}.")
            ->group(static function () use ($panel, $panelId, $defineAppRoutes): void {
                if ($panel->hasLogin()) {
                    Route::post('/logout', [\PolyPanel\Http\Controllers\AuthController::class, 'logout'])->name('logout');
                    Route::get('/profile', [\PolyPanel\Http\Controllers\AuthController::class, 'showProfile'])->name('profile');
                    Route::put('/profile', [\PolyPanel\Http\Controllers\AuthController::class, 'updateProfile'])->name('profile.update');
                }

                if ($panel->getTenancy() !== null) {
                    Route::get('/', [\PolyPanel\Http\Controllers\TenantController::class, 'choose'])->name('tenant.choose');
                    Route::prefix('{tenant}')
                        ->middleware([\PolyPanel\Http\Middleware\ResolveTenant::class.':'.$panelId])
                        ->group($defineAppRoutes);
                } else {
                    $defineAppRoutes();
                }
            });
    }
}
