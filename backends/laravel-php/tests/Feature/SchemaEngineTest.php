<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Feature;

use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;
use PolyPanel\Engine\Compile\SchemaFilter;
use PolyPanel\Engine\Drivers\CacheDriver;
use PolyPanel\Engine\Drivers\DatabaseDriver;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Tests\TestCase;

class SchemaEngineTest extends TestCase
{
    protected function setUp(): void
    {
        parent::setUp();

        Schema::create('polypanel_schemas', function (Blueprint $table): void {
            $table->id();
            $table->string('schema_key')->index();
            $table->unsignedInteger('schema_version')->default(1);
            $table->string('schema_hash', 64)->index();
            $table->string('source', 32)->default('code')->index();
            $table->string('status', 32)->default('published')->index();
            $table->json('schema_json');
            $table->timestamps();

            $table->unique(['schema_key', 'schema_version']);
        });
    }

    public function test_database_driver_compiles_deduplicates_and_versions_schemas(): void
    {
        /** @var SchemaEngine $engine */
        $engine = $this->app->make(SchemaEngine::class);
        $driver = new DatabaseDriver('polypanel_schemas');
        $engine->useDriver($driver);

        // Null-safe before first compile (never crashes on missing key).
        $this->assertNull($engine->get('admin.products'));

        // First compile creates v1.
        $first = $engine->compile();
        $this->assertCount(1, $first->created);
        $this->assertCount(0, $first->updated);

        $v1 = $engine->get('admin.products');
        $this->assertNotNull($v1);
        $this->assertSame(1, $v1->version);
        $this->assertSame('code', $v1->source);
        $this->assertSame('products', $v1->schema['resource']['slug']);

        // Second compile with identical schema marks as unchanged (no version bump).
        $second = $engine->compile();
        $this->assertCount(0, $second->created);
        $this->assertCount(0, $second->updated);
        $this->assertCount(1, $second->unchanged);
        $this->assertSame(1, $engine->get('admin.products')?->version);

        // Registering a filter that mutates output bumps version to v2 while preserving v1.
        $engine->registerFilter(new class implements SchemaFilter
        {
            public function apply(string $key, array $schema): array
            {
                $schema['meta'] = ['filtered' => true];

                return $schema;
            }
        });

        $third = $engine->compile();
        $this->assertCount(1, $third->updated);

        $v2 = $engine->get('admin.products');
        $this->assertSame(2, $v2?->version);
        $this->assertTrue($v2?->schema['meta']['filtered'] ?? false);

        // Previous version v1 is still retrievable for backward compatibility / rollback.
        $driver->clearMemo();
        $old = $engine->get('admin.products', version: 1);
        $this->assertSame(1, $old?->version);
        $this->assertArrayNotHasKey('meta', $old?->schema ?? []);
    }

    public function test_compile_protects_ai_managed_schemas_unless_forced(): void
    {
        /** @var SchemaEngine $engine */
        $engine = $this->app->make(SchemaEngine::class);
        $engine->useDriver(new DatabaseDriver('polypanel_schemas'));

        // AI registers a custom schema for the same key.
        $engine->registerSchema('admin.products', [
            'panel' => 'admin',
            'custom' => 'ai-generated',
        ], source: 'ai');

        // Normal code compile skips the AI-owned schema.
        $report = $engine->compile(force: false);
        $this->assertCount(1, $report->skipped);
        $this->assertSame('ai', $engine->get('admin.products')?->source);
        $this->assertSame(1, $engine->get('admin.products')?->version);

        // Forced compile overwrites it as v2.
        $forced = $engine->compile(force: true);
        $this->assertCount(1, $forced->updated);
        $this->assertSame('code', $engine->get('admin.products')?->source);
        $this->assertSame(2, $engine->get('admin.products')?->version);
    }

    public function test_cache_driver_and_artisan_commands(): void
    {
        /** @var SchemaEngine $engine */
        $engine = $this->app->make(SchemaEngine::class);
        $engine->useDriver(new CacheDriver('test.schemas.'));

        $this->artisan('polypanel:compile')
            ->expectsOutputToContain('Compiling PolyPanel schemas...')
            ->expectsOutputToContain('PolyPanel schema compilation complete.')
            ->assertExitCode(0);

        $this->assertSame(1, $engine->get('admin.products')?->version);

        $this->artisan('polypanel:schemas')
            ->expectsOutputToContain('admin.products')
            ->assertExitCode(0);
    }

    public function test_schema_linter_rejects_invalid_and_unsafe_schemas(): void
    {
        /** @var SchemaEngine $engine */
        $engine = $this->app->make(SchemaEngine::class);
        $engine->useDriver(new DatabaseDriver('polypanel_schemas'));

        // Valid schema passes.
        $res = $engine->registerSchema('ops.valid', [
            'form' => [
                'columns' => 2,
                'fields' => [
                    ['name' => 'status', 'kind' => 'select'],
                    [
                        'name' => 'reason',
                        'kind' => 'textarea',
                        'visibleWhen' => ['field' => 'status', 'values' => ['rejected'], 'filled' => false, 'negate' => false],
                    ],
                ],
            ],
            'table' => [
                'columns' => [
                    ['name' => 'status', 'format' => ['type' => 'badge', 'colors' => []]],
                ],
            ],
        ], source: 'builder');
        $this->assertSame('created', $res['status']);

        // Unknown field kind + duplicate field + invalid visibleWhen + unsafe script tag are rejected.
        try {
            $engine->registerSchema('ops.invalid', [
                'form' => [
                    'columns' => 1,
                    'fields' => [
                        ['name' => 'title', 'kind' => 'text', 'label' => '<script>alert(1)</script>'],
                        ['name' => 'title', 'kind' => 'text'],
                        ['name' => 'bad', 'kind' => 'executable_widget'],
                        ['name' => 'orphan', 'kind' => 'text', 'visibleWhen' => ['field' => 'nonexistent']],
                    ],
                ],
            ], source: 'ai');
            $this->fail('Expected SchemaLintException to be thrown.');
        } catch (\PolyPanel\Engine\Compile\SchemaLintException $e) {
            $this->assertSame('ops.invalid', $e->schemaKey);
            $this->assertGreaterThanOrEqual(4, count($e->errors));
        }
    }

    public function test_panel_use_compiled_schemas_serves_precompiled_props(): void
    {
        /** @var \PolyPanel\PanelRegistry $registry */
        $registry = $this->app->make(\PolyPanel\PanelRegistry::class);
        $panel = $registry->get('admin');
        $panel->useCompiledSchemas(true);

        /** @var SchemaEngine $engine */
        $engine = $this->app->make(SchemaEngine::class);
        $engine->useDriver(new DatabaseDriver('polypanel_schemas'));

        // Falls back cleanly before compile.
        $this->get('/admin/products/create')
            ->assertOk()
            ->assertInertia(fn (\Inertia\Testing\AssertableInertia $page) => $page
                ->component('PolyPanel/CreateRecord')
                ->where('form.columns', 2)
            );

        // Compile and override form.columns via a filter to prove runtime reads compiled schema.
        $engine->registerFilter(new class implements SchemaFilter
        {
            public function apply(string $key, array $schema): array
            {
                if (isset($schema['form'])) {
                    $schema['form']['columns'] = 3;
                }

                return $schema;
            }
        });
        $engine->compile();

        $this->get('/admin/products/create')
            ->assertOk()
            ->assertInertia(fn (\Inertia\Testing\AssertableInertia $page) => $page
                ->component('PolyPanel/CreateRecord')
                ->where('form.columns', 3)
            );

        $panel->useCompiledSchemas(false);
    }
}
