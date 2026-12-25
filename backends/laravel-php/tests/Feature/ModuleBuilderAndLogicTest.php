<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Feature;

use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use Inertia\Testing\AssertableInertia as Assert;
use PolyPanel\Console\EjectCommand;
use PolyPanel\Engine\Dynamic\DynamicRecordStore;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\PanelRegistry;
use PolyPanel\Tests\TestCase;

class ModuleBuilderAndLogicTest extends TestCase
{
    protected function defineEnvironment($app): void
    {
        parent::defineEnvironment($app);
        $app['config']->set('polypanel.engine.driver', 'database');

        $app->make(PanelRegistry::class)->get('admin')?->builder(true);
    }

    protected function setUp(): void
    {
        parent::setUp();

        Schema::create('polypanel_schemas', function (Blueprint $table): void {
            $table->id();
            $table->string('schema_key')->index();
            $table->unsignedInteger('schema_version')->default(1);
            $table->string('schema_hash')->index();
            $table->string('source')->default('code')->index();
            $table->string('status')->default('published')->index();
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
            $table->timestamp('val_date')->nullable()->index();
        });

        Schema::create('customers_sql', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
        });
        DB::table('customers_sql')->insert(['id' => 7, 'name' => 'Acme Corp']);
    }

    /**
     * @return array<string, mixed>
     */
    private function invoiceSchema(string $label = 'Smart Invoice'): array
    {
        return [
            'resource' => [
                'slug' => 'smart-invoices',
                'label' => $label,
                'pluralLabel' => 'Smart Invoices',
                'softDeletes' => true,
            ],
            'form' => [
                'columns' => 2,
                'fields' => [
                    ['name' => 'invoice_no', 'kind' => 'text', 'label' => 'Invoice #', 'required' => true, 'indexed' => true],
                    [
                        'name' => 'supplier_id',
                        'kind' => 'select',
                        'label' => 'Supplier',
                        'required' => false,
                        'relation' => ['target' => 'dynamic', 'schema_key' => 'suppliers', 'title_field' => 'name'],
                    ],
                    [
                        'name' => 'customer_id',
                        'kind' => 'select',
                        'label' => 'Customer',
                        'required' => false,
                        'relation' => ['target' => 'table', 'table' => 'customers_sql', 'value_column' => 'id', 'title_column' => 'name'],
                    ],
                    ['name' => 'quantity', 'kind' => 'number', 'label' => 'Qty', 'required' => true, 'min' => 1],
                    ['name' => 'unit_price', 'kind' => 'number', 'label' => 'Unit Price', 'required' => true, 'min' => 0],
                    [
                        'name' => 'total_amount',
                        'kind' => 'number',
                        'label' => 'Total',
                        'required' => false,
                        'readOnly' => true,
                        'indexed' => true,
                        'computed' => [
                            'op' => 'round',
                            'precision' => 2,
                            'args' => [[
                                'op' => 'mul',
                                'args' => [
                                    ['op' => 'field', 'name' => 'quantity'],
                                    ['op' => 'field', 'name' => 'unit_price'],
                                ],
                            ]],
                        ],
                    ],
                    [
                        'name' => 'status',
                        'kind' => 'select',
                        'label' => 'Status',
                        'required' => true,
                        'indexed' => true,
                        'default' => 'draft',
                        'options' => [
                            ['value' => 'draft', 'label' => 'Draft'],
                            ['value' => 'approved', 'label' => 'Approved'],
                        ],
                    ],
                ],
            ],
            'table' => [
                'searchable' => true,
                'columns' => [
                    ['name' => 'invoice_no', 'label' => 'Invoice #', 'sortable' => true, 'searchable' => true, 'format' => ['type' => 'text']],
                    ['name' => 'total_amount', 'label' => 'Total', 'sortable' => true, 'searchable' => false, 'format' => ['type' => 'money', 'currency' => 'USD']],
                    ['name' => 'status', 'label' => 'Status', 'sortable' => true, 'searchable' => false, 'format' => ['type' => 'badge', 'colors' => []]],
                ],
                'filters' => [],
            ],
            'workflows' => [
                'field' => 'status',
                'initial' => 'draft',
                'transitions' => [
                    ['name' => 'approve', 'label' => 'Approve Invoice', 'from' => ['draft'], 'to' => 'approved', 'color' => 'success'],
                ],
            ],
            'upcast' => [
                ['from_version' => 1, 'rename' => ['amount' => 'unit_price'], 'defaults' => ['quantity' => 1, 'status' => 'draft']],
            ],
        ];
    }

    public function test_builder_api_lifecycle_lint_preview_publish_and_rollback(): void
    {
        // 1. Render Studio page.
        $this->get('/admin/builder')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/ModuleBuilder')
                ->where('builderUrl', '/admin/builder')
            );

        // 2. Reject unsafe schema via SchemaLinter (422).
        $this->postJson('/admin/builder/modules', [
            'schema_key' => 'evil_mod',
            'status' => 'draft',
            'schema' => [
                'form' => ['columns' => 1, 'fields' => [['name' => 'x', 'kind' => 'text', 'label' => '<script>alert(1)</script>']]],
            ],
        ])->assertStatus(422);

        // 3. Save v1 draft.
        $this->postJson('/admin/builder/modules', [
            'schema_key' => 'smart_invoices',
            'status' => 'draft',
            'schema' => $this->invoiceSchema('Draft Invoice'),
        ])->assertCreated()
            ->assertJsonPath('module.version', 1)
            ->assertJsonPath('module.status', 'draft');

        // 4. Live Sandbox Preview evaluates computed Expression AST without persisting.
        $this->postJson('/admin/builder/modules/smart_invoices/preview', [
            'payload' => [
                'invoice_no' => 'INV-001',
                'quantity' => 3,
                'unit_price' => 12.5,
                'status' => 'draft',
            ],
        ])->assertOk()
            ->assertJsonPath('valid', true)
            ->assertJsonPath('computed.total_amount', 37.5);
        $this->assertSame(0, DB::table('dynamic_records')->count());

        // 5. Publish v1 -> creates v2 published, then save v3, then rollback to v1 -> v4.
        $this->postJson('/admin/builder/modules/smart_invoices/publish')
            ->assertOk()
            ->assertJsonPath('module.version', 2)
            ->assertJsonPath('module.status', 'published');

        $this->postJson('/admin/builder/modules', [
            'schema_key' => 'smart_invoices',
            'status' => 'published',
            'schema' => $this->invoiceSchema('Updated Invoice'),
        ])->assertOk()
            ->assertJsonPath('module.version', 3);

        $this->postJson('/admin/builder/modules/smart_invoices/rollback', ['version' => 1])
            ->assertOk()
            ->assertJsonPath('module.version', 4)
            ->assertJsonPath('schema.resource.label', 'Draft Invoice');

        $this->getJson('/admin/builder/modules/smart_invoices')
            ->assertOk()
            ->assertJsonCount(4, 'versions');
    }

    public function test_computed_fields_workflows_upcast_hybrid_relations_and_eject(): void
    {
        /** @var SchemaEngine $engine */
        $engine = $this->app->make(SchemaEngine::class);
        /** @var DynamicRecordStore $store */
        $store = $this->app->make(DynamicRecordStore::class);

        // Seed a dynamic `suppliers` module + record for dynamic <-> dynamic Hybrid Relation.
        $suppliers = $engine->registerSchema('suppliers', [
            'resource' => ['slug' => 'suppliers', 'label' => 'Supplier', 'pluralLabel' => 'Suppliers'],
            'form' => ['columns' => 1, 'fields' => [['name' => 'name', 'kind' => 'text', 'label' => 'Name', 'required' => true]]],
            'table' => ['columns' => [['name' => 'name', 'label' => 'Name', 'format' => ['type' => 'text']]]],
        ], source: 'builder', status: 'published')['record'];
        $supplierRow = $store->create($suppliers, ['name' => 'Nile Logistics']);

        // Publish smart_invoices v1 then v2 so upcast runs on v1 records.
        $engine->registerSchema('smart_invoices', $this->invoiceSchema('v1'), source: 'builder', status: 'published');
        $v2 = $engine->registerSchema('smart_invoices', $this->invoiceSchema('v2'), source: 'builder', status: 'published')['record'];

        // Hybrid Relations hydrated on Create page (both dynamic suppliers and SQL customers_sql).
        $this->get('/admin/smart-invoices/create')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/CreateRecord')
                ->where('form.fields.1.options.0.label', 'Nile Logistics')
                ->where('form.fields.2.options.0.label', 'Acme Corp')
            );

        // Create invoice via HTTP: computed `total_amount` = 4 * 25.25 = 101.
        $this->post('/admin/smart-invoices', [
            'invoice_no' => 'INV-100',
            'supplier_id' => (string) $supplierRow['id'],
            'customer_id' => '7',
            'quantity' => 4,
            'unit_price' => 25.25,
            'status' => 'draft',
        ])->assertRedirect('/admin/smart-invoices');

        $recordId = (int) DB::table('dynamic_records')->where('schema_key', 'smart_invoices')->value('id');
        $loaded = $store->find('smart_invoices', $recordId);
        $this->assertNotNull($loaded);
        $this->assertEquals(101.0, $loaded['total_amount']);
        $this->assertSame([], $loaded['_hiddenActions']);

        // Workflow transition: approve succeeds, repeating it returns 422.
        $this->post('/admin/smart-invoices/actions/record/workflow:approve', ['_record' => $recordId])
            ->assertRedirect('/admin/smart-invoices');

        $afterApprove = $store->find('smart_invoices', $recordId);
        $this->assertSame('approved', $afterApprove['status']);
        $this->assertSame(['workflow:approve'], $afterApprove['_hiddenActions']);

        $this->post('/admin/smart-invoices/actions/record/workflow:approve', ['_record' => $recordId])
            ->assertStatus(422);

        // Upcast: insert a legacy v1 record with `amount: 50` and no `quantity`; reading under v2 upcasts & computes!
        $legacyId = DB::table('dynamic_records')->insertGetId([
            'schema_key' => 'smart_invoices',
            'schema_version' => 1,
            'payload' => json_encode(['invoice_no' => 'INV-LEGACY', 'amount' => 50]),
            'created_at' => now(),
            'updated_at' => now(),
        ]);
        $upcasted = $store->find('smart_invoices', $legacyId);
        $this->assertEquals(50, $upcasted['unit_price']);
        $this->assertEquals(1, $upcasted['quantity']);
        $this->assertEquals(50.0, $upcasted['total_amount']);
        $this->assertSame('draft', $upcasted['status']);

        // Eject to native Laravel code + migrate data into target SQL table.
        $artifacts = EjectCommand::generateArtifacts($v2);
        $this->assertSame('SmartInvoice', $artifacts['model']);
        $this->assertSame('smart_invoices', $artifacts['table']);
        $this->assertStringContainsString("Schema::create('smart_invoices'", $artifacts['migration']);
        $this->assertStringContainsString('class SmartInvoice extends Model', $artifacts['modelCode']);
        $this->assertStringContainsString('class SmartInvoiceResource extends Resource', $artifacts['resourceCode']);

        Schema::create('smart_invoices', function (Blueprint $table): void {
            $table->id();
            $table->string('invoice_no');
            $table->string('supplier_id')->nullable();
            $table->string('customer_id')->nullable();
            $table->double('quantity')->nullable();
            $table->double('unit_price')->nullable();
            $table->double('total_amount')->nullable();
            $table->string('status')->nullable();
            $table->softDeletes();
            $table->timestamps();
        });

        $migrated = EjectCommand::migrateDynamicData($v2, 'smart_invoices');
        $this->assertSame(2, $migrated);
        $this->assertSame(2, DB::table('smart_invoices')->count());
        $this->assertEquals(50.0, (float) DB::table('smart_invoices')->where('invoice_no', 'INV-LEGACY')->value('total_amount'));
    }
}
