<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Feature;

use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use PHPUnit\Framework\Attributes\DataProvider;
use PolyPanel\Engine\Drivers\ArrayDriver;
use PolyPanel\Engine\Drivers\CacheDriver;
use PolyPanel\Engine\Drivers\DatabaseDriver;
use PolyPanel\Engine\Drivers\SchemaDriver;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Panel;
use PolyPanel\Tenancy\Tenancy;
use PolyPanel\Tenancy\TenantContext;
use PolyPanel\Tenancy\TenantDatabaseManager;
use PolyPanel\Tests\TestCase;

/**
 * Regression tests: nothing of one tenant is readable or writable from another.
 */
class TenantIsolationTest extends TestCase
{
    private object $cairo;

    private object $riyadh;

    protected function defineEnvironment($app): void
    {
        parent::defineEnvironment($app);

        PolyPanel::register(
            Panel::make('single')
                ->path('/single')
                ->tenant(Tenancy::make('teams')->singleDatabase())
                ->dynamicModules(true)
                ->builder(true)
        );
    }

    protected function setUp(): void
    {
        parent::setUp();

        Schema::create('teams', function (Blueprint $table): void {
            $table->id();
            $table->string('slug')->unique();
            $table->string('name');
        });
        Schema::create('polypanel_schemas', function (Blueprint $table): void {
            $table->id();
            $table->string('schema_key')->index();
            $table->unsignedInteger('schema_version')->default(1);
            $table->string('tenant_id')->nullable()->index();
            $table->string('schema_hash')->index();
            $table->string('source')->default('code');
            $table->string('status')->default('published');
            $table->json('schema_json');
            $table->timestamps();
        });

        DB::table('teams')->insert([
            ['id' => 1, 'slug' => 'cairo', 'name' => 'Cairo'],
            ['id' => 2, 'slug' => 'riyadh', 'name' => 'Riyadh'],
        ]);
        $this->cairo = DB::table('teams')->find(1);
        $this->riyadh = DB::table('teams')->find(2);
    }

    /**
     * @template T
     *
     * @param  \Closure(): T  $callback
     * @return T
     */
    private function inTenant(object $tenant, \Closure $callback): mixed
    {
        return $this->app->make(TenantDatabaseManager::class)
            ->runForTenant(PolyPanel::get('single')->getTenancy(), $tenant, $callback);
    }

    public function test_nested_run_for_tenant_restores_the_outer_tenant(): void
    {
        $context = $this->app->make(TenantContext::class);

        $this->inTenant($this->cairo, function () use ($context): void {
            $this->inTenant($this->riyadh, fn () => $this->assertSame('riyadh', $context->slug()));
            $this->assertSame('cairo', $context->slug());

            try {
                $this->inTenant($this->riyadh, fn () => throw new \RuntimeException('job failed'));
            } catch (\RuntimeException) {
            }
            $this->assertSame('cairo', $context->slug());
        });

        $this->assertFalse($context->active());
    }
}
