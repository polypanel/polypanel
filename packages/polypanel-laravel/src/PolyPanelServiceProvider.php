<?php

declare(strict_types=1);

namespace PolyPanel;

use Illuminate\Support\Facades\Route;
use Illuminate\Support\ServiceProvider;
use PolyPanel\Console\InstallCommand;
use PolyPanel\Console\MakeResourceCommand;
use PolyPanel\Http\Controllers\DashboardController;
use PolyPanel\Http\Controllers\LocaleController;
use PolyPanel\Http\Controllers\ResourceController;
use PolyPanel\Http\Middleware\EnsurePanelAccess;

class PolyPanelServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->app->singleton(PanelRegistry::class, static fn (): PanelRegistry => new PanelRegistry());
    }

    public function boot(): void
    {
        if ($this->app->runningInConsole()) {
            $this->commands([
                InstallCommand::class,
                MakeResourceCommand::class,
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
