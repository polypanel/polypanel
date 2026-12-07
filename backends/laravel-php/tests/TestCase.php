<?php

declare(strict_types=1);

namespace PolyPanel\Tests;

use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;
use Illuminate\Support\Facades\View;
use Inertia\ServiceProvider as InertiaServiceProvider;
use Orchestra\Testbench\TestCase as Orchestra;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Panel;
use PolyPanel\PolyPanelServiceProvider;
use PolyPanel\Tests\Fixtures\ProductResource;
use PolyPanel\Widgets\Stat;

abstract class TestCase extends Orchestra
{
    protected function getPackageProviders($app): array
    {
        return [
            InertiaServiceProvider::class,
            PolyPanelServiceProvider::class,
        ];
    }

    protected function defineEnvironment($app): void
    {
        $app['config']->set('database.default', 'testing');
        $app['config']->set('database.connections.testing', [
            'driver' => 'sqlite',
            'database' => ':memory:',
            'prefix' => '',
        ]);

        // Disable Inertia page file existence check during headless PHPUnit tests.
        $app['config']->set('inertia.testing.ensure_pages_exist', false);

        View::addLocation(__DIR__.'/views');

        PolyPanel::register(
            Panel::make('admin')
                ->path('/admin')
                ->brandName('Acme')
                ->primaryColor('amber')
                ->locale('en')
                ->locales(['en', 'ar'])
                ->translations('ar', ['Products' => 'المنتجات'])
                ->resource(ProductResource::class)
                ->widgets([
                    Stat::count('Products', 'products')->icon('shopping-bag'),
                ])
        );
    }

    protected function setUp(): void
    {
        parent::setUp();

        ProductResource::$allowCreate = true;
        ProductResource::$allowDelete = true;

        Schema::create('products', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
            $table->string('sku')->unique();
            $table->text('description')->nullable();
            $table->decimal('price', 10, 2)->default(0);
            $table->string('status')->default('draft');
            $table->boolean('is_featured')->default(false);
            $table->softDeletes();
            $table->timestamps();
        });
    }
}
