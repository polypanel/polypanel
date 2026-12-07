<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Feature;

use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use Inertia\Testing\AssertableInertia as Assert;
use PolyPanel\Engine\Drivers\DatabaseDriver;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\PanelRegistry;
use PolyPanel\Tests\TestCase;

class DynamicEngineTest extends TestCase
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

        Schema::create('dynamic_records', function (Blueprint $table): void {
            $table->id();
            $table->string('schema_key')->index();
            $table->unsignedInteger('schema_version')->default(1);
            $table->string('tenant_id')->nullable()->index();
            $table->string('context')->nullable()->index();
            $table->json('payload');
            $table->json('meta')->nullable();
            $table->softDeletes();
            $table->timestamps();
        });

        Schema::create('dynamic_record_indexes', function (Blueprint $table): void {
            $table->id();
            $table->unsignedBigInteger('record_id')->index();
            $table->string('schema_key')->index();
            $table->string('field_path')->index();
            $table->string('val_string')->nullable()->index();
            $table->double('val_number')->nullable()->index();
            $table->string('val_date', 64)->nullable()->index();
        });
    }

    private function registerSupplierSchema(SchemaEngine $engine): void
    {
        $engine->registerSchema('admin.supplier-evaluations', [
            'panel' => 'admin',
            'resource' => [
                'slug' => 'supplier-evaluations',
                'label' => 'Supplier Evaluation',
                'pluralLabel' => 'Supplier Evaluations',
                'navigationIcon' => 'clipboard-document-check',
                'navigationGroup' => 'Operations',
                'recordTitleAttribute' => 'supplier_name',
                'softDeletes' => true,
            ],
            'form' => [
                'columns' => 2,
                'fields' => [
                    ['name' => 'supplier_name', 'kind' => 'text', 'label' => 'Supplier Name', 'required' => true, 'indexed' => true],
                    ['name' => 'quality_score', 'kind' => 'number', 'label' => 'Quality Score', 'required' => true, 'min' => 0, 'max' => 100],
                    [
                        'name' => 'status',
                        'kind' => 'select',
                        'label' => 'Status',
                        'required' => true,
                        'default' => 'pending',
                        'options' => [
                            ['value' => 'pending', 'label' => 'Pending'],
                            ['value' => 'approved', 'label' => 'Approved'],
                            ['value' => 'rejected', 'label' => 'Rejected'],
                        ],
                    ],
                    [
                        'name' => 'rejection_reason',
                        'kind' => 'textarea',
                        'label' => 'Rejection Reason',
                        'required' => true,
                        'visibleWhen' => ['field' => 'status', 'values' => ['rejected'], 'filled' => false, 'negate' => false],
                    ],
                ],
            ],
            'table' => [
                'columns' => [
                    ['name' => 'supplier_name', 'label' => 'Supplier Name', 'searchable' => true, 'sortable' => true, 'format' => ['type' => 'text']],
                    ['name' => 'quality_score', 'label' => 'Quality Score', 'searchable' => false, 'sortable' => true, 'format' => ['type' => 'number', 'decimals' => 0]],
                    ['name' => 'status', 'label' => 'Status', 'searchable' => false, 'sortable' => true, 'format' => ['type' => 'badge', 'colors' => []]],
                ],
                'filters' => [
                    ['name' => 'status', 'column' => 'status', 'label' => 'Status', 'type' => 'select', 'options' => []],
                ],
                'searchable' => true,
            ],
        ], source: 'builder', status: 'published');
    }

    public function test_hybrid_panel_serves_dynamic_module_crud_search_filter_sort_and_soft_deletes(): void
    {
        /** @var PanelRegistry $registry */
        $registry = $this->app->make(PanelRegistry::class);
        $panel = $registry->get('admin');
        $panel->dynamicModules(true);

        /** @var SchemaEngine $engine */
        $engine = $this->app->make(SchemaEngine::class);
        $engine->useDriver(new DatabaseDriver('polypanel_schemas'));
        $this->registerSupplierSchema($engine);

        // Sidebar shows both traditional Products and dynamic Supplier Evaluations.
        $this->get('/admin')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->has('panel.navigation', 2)
                ->where('panel.navigation.0.label', 'Products')
                ->where('panel.navigation.1.label', 'Supplier Evaluations')
                ->where('panel.navigation.1.url', '/admin/supplier-evaluations')
            );

        // Create page renders with defaults from schema.
        $this->get('/admin/supplier-evaluations/create')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/CreateRecord')
                ->where('resource.slug', 'supplier-evaluations')
                ->where('record.status', 'pending')
            );

        // Validation enforces schema rules (score > 100 and required rejection_reason when status=rejected).
        $this->post('/admin/supplier-evaluations', [
            'supplier_name' => 'Bad Corp',
            'quality_score' => 150,
            'status' => 'rejected',
        ])->assertSessionHasErrors(['quality_score', 'rejection_reason']);

        // Store strips unknown fields, skips hidden rejection_reason when status=approved, and normalizes number.
        $this->post('/admin/supplier-evaluations', [
            'supplier_name' => 'Acme Roasters',
            'quality_score' => '95',
            'status' => 'approved',
            'injected_hack' => 'should_be_stripped',
        ])->assertRedirect('/admin/supplier-evaluations');

        $this->post('/admin/supplier-evaluations', [
            'supplier_name' => 'Delta Farms',
            'quality_score' => '70',
            'status' => 'pending',
        ])->assertRedirect('/admin/supplier-evaluations');

        $stored = DB::table('dynamic_records')->where('schema_key', 'admin.supplier-evaluations')->first();
        $this->assertNotNull($stored);
        $decoded = json_decode((string) $stored->payload, true);
        $this->assertSame('Acme Roasters', $decoded['supplier_name']);
        $this->assertSame(95, $decoded['quality_score']);
        $this->assertArrayNotHasKey('injected_hack', $decoded);

        // Search, filter, and sort via dynamic_record_indexes.
        $this->get('/admin/supplier-evaluations?search=Acme&filters[status]=approved')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/ListRecords')
                ->where('records.total', 1)
                ->where('records.data.0.supplier_name', 'Acme Roasters')
            );

        $this->get('/admin/supplier-evaluations?sort=quality_score&direction=asc')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('records.total', 2)
                ->where('records.data.0.supplier_name', 'Delta Farms')
                ->where('records.data.1.supplier_name', 'Acme Roasters')
            );

        // View & Edit & Update.
        $id = $stored->id;
        $this->get("/admin/supplier-evaluations/{$id}")
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/ViewRecord')
                ->where('recordTitle', 'Acme Roasters')
            );

        $this->put("/admin/supplier-evaluations/{$id}", [
            'supplier_name' => 'Acme Roasters Updated',
            'quality_score' => 98,
            'status' => 'approved',
        ])->assertRedirect('/admin/supplier-evaluations');

        // Soft delete, trashed filter, restore, and force delete.
        $this->delete("/admin/supplier-evaluations/{$id}")->assertRedirect('/admin/supplier-evaluations');

        $this->get('/admin/supplier-evaluations?filters[trashed]=only')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('records.total', 1)
                ->where('records.data.0.id', $id)
            );

        $this->post("/admin/supplier-evaluations/{$id}/restore")->assertRedirect('/admin/supplier-evaluations');

        // Reindex command rebuilds dynamic_record_indexes cleanly.
        DB::table('dynamic_record_indexes')->delete();
        $this->assertSame(0, DB::table('dynamic_record_indexes')->count());

        $this->artisan('polypanel:reindex', ['schema_key' => 'admin.supplier-evaluations'])
            ->expectsOutputToContain('Reindexed 2 dynamic record(s).')
            ->assertExitCode(0);

        $this->assertGreaterThan(0, DB::table('dynamic_record_indexes')->count());

        // Force delete removes record and its index rows.
        $this->delete("/admin/supplier-evaluations/{$id}/force")->assertRedirect('/admin/supplier-evaluations');
        $this->assertDatabaseMissing('dynamic_records', ['id' => $id]);

        $panel->dynamicModules(false);
    }
}
