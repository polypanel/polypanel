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

    /**
     * @return array<string, array{class-string<SchemaDriver>}>
     */
    public static function drivers(): array
    {
        return [
            'array' => [ArrayDriver::class],
            'cache' => [CacheDriver::class],
            'database' => [DatabaseDriver::class],
        ];
    }

    #[DataProvider('drivers')]
    public function test_a_tenants_schemas_are_invisible_to_other_tenants(string $class): void
    {
        /** @var SchemaDriver $driver */
        $driver = new $class();

        $this->inTenant($this->cairo, fn () => $driver->put('single.payrolls', ['v' => 'cairo'], 'builder'));

        $this->inTenant($this->riyadh, function () use ($driver): void {
            $this->assertNull($driver->get('single.payrolls'));
            $this->assertSame([], $driver->all());
            $this->assertSame([], $driver->versions('single.payrolls'));

            $driver->put('single.payrolls', ['v' => 'riyadh'], 'builder');
            $driver->forget('single.payrolls');
        });

        $this->assertNull($driver->get('single.payrolls'));
        $this->inTenant($this->cairo, function () use ($driver): void {
            $this->assertSame(['v' => 'cairo'], $driver->get('single.payrolls')?->schema);
            $this->assertCount(1, $driver->all());
        });
    }

    #[DataProvider('drivers')]
    public function test_tenants_inherit_code_schemas_until_they_save_their_own(string $class): void
    {
        /** @var SchemaDriver $driver */
        $driver = new $class();
        $driver->put('single.products', ['v' => 1]);
        $driver->put('single.landlord_only', ['v' => 1], 'builder');

        $this->inTenant($this->cairo, function () use ($driver): void {
            $this->assertSame(['v' => 1], $driver->get('single.products')?->schema);
            $this->assertNull($driver->get('single.landlord_only'));
        });

        // A new compile reaches tenants that already read the previous version.
        $driver->put('single.products', ['v' => 2]);

        $this->inTenant($this->cairo, function () use ($driver): void {
            $this->assertSame(2, $driver->get('single.products')?->version);
            $this->assertCount(1, $driver->all());

            // The tenant's own version continues the shared numbering and wins from then on.
            $saved = $driver->put('single.products', ['v' => 'cairo'], 'builder');
            $this->assertSame(3, $saved['record']->version);
            $this->assertSame(['v' => 'cairo'], $driver->get('single.products')?->schema);
            $this->assertSame(['v' => 1], $driver->get('single.products', 1)?->schema);
            $this->assertSame([3, 2, 1], array_map(static fn ($r): int => $r->version, $driver->versions('single.products')));
        });

        $driver->put('single.products', ['v' => 'code v3']);

        $this->inTenant($this->riyadh, fn () => $this->assertSame(['v' => 'code v3'], $driver->get('single.products')?->schema));
        $this->inTenant($this->cairo, function () use ($driver): void {
            $this->assertSame(['v' => 'cairo'], $driver->get('single.products', 3)?->schema);

            // Forgetting only drops the tenant's own versions.
            $driver->forget('single.products');
            $this->assertSame(['v' => 'code v3'], $driver->get('single.products')?->schema);
        });
        $this->assertSame(['v' => 'code v3'], $driver->get('single.products')?->schema);
    }
}
