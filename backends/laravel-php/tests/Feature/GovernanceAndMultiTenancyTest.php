<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Feature;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\SoftDeletes;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Foundation\Auth\User as Authenticatable;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\File;
use Illuminate\Support\Facades\Schema;
use Inertia\Testing\AssertableInertia as Assert;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Forms\Form;
use PolyPanel\Forms\TextInput;
use PolyPanel\Panel;
use PolyPanel\Resource;
use PolyPanel\Tables\Table;
use PolyPanel\Tables\TextColumn;
use PolyPanel\Tenancy\Tenancy;
use PolyPanel\Tenancy\TenantContext;
use PolyPanel\Tenancy\TenantDatabaseManager;
use PolyPanel\Tests\TestCase;

class GovernanceUser extends Authenticatable
{
    protected $table = 'users';

    protected $guarded = [];

    /** @var array<int, string> */
    public array $assignedRoles = [];
}

class BranchProject extends Model
{
    use SoftDeletes;

    protected $table = 'branch_projects';

    protected $guarded = [];
}

class BranchProjectResource extends Resource
{
    public function model(): string
    {
        return BranchProject::class;
    }

    public function slug(): string
    {
        return 'projects';
    }

    public function form(Form $form): Form
    {
        return $form->schema([
            TextInput::make('title')->required(),
        ]);
    }

    public function table(Table $table): Table
    {
        return $table->columns([
            TextColumn::make('title')->searchable()->sortable(),
        ]);
    }
}

class GovernanceAndMultiTenancyTest extends TestCase
{
    private string $tempDir;

    protected function defineEnvironment($app): void
    {
        parent::defineEnvironment($app);

        $app['config']->set('polypanel.engine.driver', 'database');

        // 1. Admin panel with dynamic modules & role resolution for RBAC + Revisions tests.
        PolyPanel::get('admin')
            ?->dynamicModules(true)
            ->builder(true)
            ->resolveRolesUsing(static fn (mixed $user): array => $user instanceof GovernanceUser ? $user->assignedRoles : []);

        // 2. Single-Database Multi-Tenancy panel (`/single/{tenant}`).
        PolyPanel::register(
            Panel::make('single')
                ->path('/single')
                ->brandName('Single-DB Workspace')
                ->tenant(Tenancy::make('teams')->singleDatabase())
                ->dynamicModules(true)
                ->builder(true)
                ->resource(BranchProjectResource::class)
                ->resolveRolesUsing(static fn (mixed $user): array => $user instanceof GovernanceUser ? $user->assignedRoles : [])
        );

        // 3. Multi-Database Multi-Tenancy panel (`/multi/{tenant}`).
        PolyPanel::register(
            Panel::make('multi')
                ->path('/multi')
                ->brandName('Multi-DB Workspace')
                ->tenant(Tenancy::make('tenant_dbs')->multiDatabase(databaseColumn: 'database'))
                ->dynamicModules(true)
                ->builder(true)
                ->resource(BranchProjectResource::class)
                ->resolveRolesUsing(static fn (mixed $user): array => $user instanceof GovernanceUser ? $user->assignedRoles : [])
        );
    }

    protected function setUp(): void
    {
        parent::setUp();

        $this->tempDir = sys_get_temp_dir().'/polypanel_multidb_'.uniqid('', true);
        File::ensureDirectoryExists($this->tempDir);

        $this->createDynamicAndSchemaTables('testing');

        Schema::create('users', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
            $table->string('email')->unique();
            $table->timestamps();
        });

        // Single-DB tenancy tables (`teams`, `team_user`, and `branch_projects` with `team_id`).
        Schema::create('teams', function (Blueprint $table): void {
            $table->id();
            $table->string('slug')->unique();
            $table->string('name');
        });

        Schema::create('team_user', function (Blueprint $table): void {
            $table->unsignedBigInteger('team_id');
            $table->unsignedBigInteger('user_id');
        });

        Schema::create('branch_projects', function (Blueprint $table): void {
            $table->id();
            $table->unsignedBigInteger('team_id')->nullable()->index();
            $table->string('title');
            $table->softDeletes();
            $table->timestamps();
        });

        // Multi-DB landlord tables (`tenant_dbs`, `tenant_db_user`).
        Schema::create('tenant_dbs', function (Blueprint $table): void {
            $table->id();
            $table->string('slug')->unique();
            $table->string('name');
            $table->string('database');
        });

        Schema::create('tenant_db_user', function (Blueprint $table): void {
            $table->unsignedBigInteger('tenant_db_id');
            $table->unsignedBigInteger('user_id');
        });
    }

    protected function tearDown(): void
    {
        if (isset($this->tempDir) && File::isDirectory($this->tempDir)) {
            File::deleteDirectory($this->tempDir);
        }

        parent::tearDown();
    }

    private function createDynamicAndSchemaTables(string $connection): void
    {
        Schema::connection($connection)->create('polypanel_schemas', function (Blueprint $table): void {
            $table->id();
            $table->string('schema_key')->index();
            $table->unsignedInteger('schema_version')->default(1);
            $table->string('tenant_id')->nullable()->index();
            $table->string('schema_hash')->index();
            $table->string('source')->default('code')->index();
            $table->string('status')->default('published')->index();
            $table->json('schema_json');
            $table->timestamps();
            $table->index(['schema_key', 'tenant_id', 'schema_version']);
        });

        Schema::connection($connection)->create('dynamic_records', function (Blueprint $table): void {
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

        Schema::connection($connection)->create('dynamic_record_indexes', function (Blueprint $table): void {
            $table->id();
            $table->unsignedBigInteger('record_id')->index();
            $table->string('schema_key')->index();
            $table->string('field_path')->index();
            $table->string('val_string')->nullable()->index();
            $table->double('val_number')->nullable()->index();
            $table->string('val_date', 64)->nullable()->index();
        });

        Schema::connection($connection)->create('dynamic_record_revisions', function (Blueprint $table): void {
            $table->id();
            $table->unsignedBigInteger('record_id')->index();
            $table->string('schema_key')->index();
            $table->unsignedInteger('schema_version')->default(1);
            $table->string('tenant_id')->nullable()->index();
            $table->string('action', 64)->index();
            $table->string('actor_id')->nullable()->index();
            $table->string('actor_name')->nullable();
            $table->json('before_payload')->nullable();
            $table->json('after_payload')->nullable();
            $table->json('changed_fields');
            $table->timestamp('created_at')->nullable();
        });
    }

    /**
     * @return array<string, mixed>
     */
    private function payrollSchema(string $panelId = 'admin'): array
    {
        return [
            'panel' => $panelId,
            'resource' => [
                'slug' => 'payrolls',
                'label' => 'Payroll',
                'pluralLabel' => 'Payrolls',
                'recordTitleAttribute' => 'employee_name',
                'softDeletes' => true,
            ],
            'form' => [
                'columns' => 2,
                'fields' => [
                    ['name' => 'employee_name', 'kind' => 'text', 'label' => 'Employee', 'required' => true, 'indexed' => true],
                    ['name' => 'department', 'kind' => 'text', 'label' => 'Department', 'required' => true, 'indexed' => true],
                    [
                        'name' => 'salary',
                        'kind' => 'number',
                        'label' => 'Salary',
                        'required' => true,
                        'default' => 5000,
                        'permissions' => [
                            'view' => ['admin', 'hr'],
                            'edit' => ['admin'],
                        ],
                    ],
                    [
                        'name' => 'secret_note',
                        'kind' => 'textarea',
                        'label' => 'Secret Note',
                        'permissions' => [
                            'view' => ['admin'],
                            'edit' => ['admin'],
                        ],
                    ],
                ],
            ],
            'table' => [
                'searchable' => true,
                'columns' => [
                    ['name' => 'employee_name', 'label' => 'Employee', 'searchable' => true, 'sortable' => true, 'format' => ['type' => 'text']],
                    ['name' => 'department', 'label' => 'Department', 'searchable' => true, 'sortable' => true, 'format' => ['type' => 'text']],
                    ['name' => 'salary', 'label' => 'Salary', 'searchable' => false, 'sortable' => true, 'format' => ['type' => 'number', 'decimals' => 0]],
                ],
            ],
        ];
    }

    public function test_single_database_multi_tenancy_isolates_eloquent_schemas_and_dynamic_records(): void
    {
        $karim = GovernanceUser::create(['name' => 'Karim', 'email' => 'karim@example.com']);
        $karim->assignedRoles = ['admin'];
        $omar = GovernanceUser::create(['name' => 'Omar', 'email' => 'omar@example.com']);
        $omar->assignedRoles = ['admin'];

        $cairoId = DB::table('teams')->insertGetId(['slug' => 'cairo', 'name' => 'Cairo Branch']);
        $riyadhId = DB::table('teams')->insertGetId(['slug' => 'riyadh', 'name' => 'Riyadh Branch']);

        DB::table('team_user')->insert([
            ['team_id' => $cairoId, 'user_id' => $karim->id],
            ['team_id' => $riyadhId, 'user_id' => $karim->id],
            ['team_id' => $riyadhId, 'user_id' => $omar->id],
        ]);

        // Root `/single` redirects user to their first tenant; non-member gets 404 on `/single/cairo`.
        $this->actingAs($karim)->get('/single')->assertRedirect('/single/cairo');
        $this->actingAs($omar)->get('/single/cairo/projects')->assertNotFound();

        // Create Eloquent records under Cairo and Riyadh in the SAME database.
        $this->actingAs($karim)
            ->post('/single/cairo/projects', ['title' => 'Cairo Metro Rollout'])
            ->assertRedirect('/single/cairo/projects');

        $this->actingAs($karim)
            ->post('/single/riyadh/projects', ['title' => 'Riyadh Logistics Hub'])
            ->assertRedirect('/single/riyadh/projects');

        // Verify row-level `team_id` isolation on Eloquent resource + tenant switcher menu props.
        $this->actingAs($karim)
            ->get('/single/cairo/projects')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/ListRecords')
                ->where('panel.tenant.mode', 'single_database')
                ->where('panel.tenant.name', 'Cairo Branch')
                ->has('panel.tenant.tenants', 2)
                ->has('records.data', 1)
                ->where('records.data.0.title', 'Cairo Metro Rollout')
            );

        $this->actingAs($omar)
            ->get('/single/riyadh/projects')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->has('records.data', 1)
                ->where('records.data.0.title', 'Riyadh Logistics Hub')
            );

        // Publish a dynamic module inside Cairo ONLY via Visual Builder API — Riyadh should NOT see it!
        $this->actingAs($karim)
            ->postJson('/single/cairo/builder/modules', [
                'schema_key' => 'single.payrolls',
                'status' => 'published',
                'schema' => $this->payrollSchema('single'),
            ])
            ->assertCreated();

        $this->actingAs($karim)
            ->post('/single/cairo/payrolls', [
                'employee_name' => 'Salma Cairo',
                'department' => 'Finance',
                'salary' => 9000,
            ])
            ->assertRedirect('/single/cairo/payrolls');

        // Riyadh has not published `single.payrolls`, so `/single/riyadh/payrolls` is 404.
        $this->actingAs($karim)->get('/single/riyadh/payrolls')->assertNotFound();

        // Publish `single.payrolls` in Riyadh too and verify dynamic_records stay strictly isolated!
        $this->actingAs($karim)
            ->postJson('/single/riyadh/builder/modules', [
                'schema_key' => 'single.payrolls',
                'status' => 'published',
                'schema' => $this->payrollSchema('single'),
            ])
            ->assertCreated();

        $this->actingAs($karim)
            ->get('/single/riyadh/payrolls')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page->has('records.data', 0));

        $this->actingAs($karim)
            ->get('/single/cairo/payrolls')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->has('records.data', 1)
                ->where('records.data.0.employee_name', 'Salma Cairo')
            );

        // Context is cleanly reset after each request.
        $this->assertFalse($this->app->make(TenantContext::class)->active());
    }

    public function test_multi_database_multi_tenancy_switches_to_dedicated_sqlite_per_tenant_and_restores_landlord(): void
    {
        $karim = GovernanceUser::create(['name' => 'Karim', 'email' => 'karim-multi@example.com']);
        $karim->assignedRoles = ['admin'];

        $alphaDbPath = $this->tempDir.'/alpha.sqlite';
        $betaDbPath = $this->tempDir.'/beta.sqlite';

        $alphaId = DB::table('tenant_dbs')->insertGetId([
            'slug' => 'alpha',
            'name' => 'Alpha Corp',
            'database' => $alphaDbPath,
        ]);
        $betaId = DB::table('tenant_dbs')->insertGetId([
            'slug' => 'beta',
            'name' => 'Beta Holdings',
            'database' => $betaDbPath,
        ]);

        DB::table('tenant_db_user')->insert([
            ['tenant_db_id' => $alphaId, 'user_id' => $karim->id],
            ['tenant_db_id' => $betaId, 'user_id' => $karim->id],
        ]);

        $panel = PolyPanel::get('multi');
        $this->assertNotNull($panel);
        $tenancy = $panel->getTenancy();
        $this->assertNotNull($tenancy);

        $dbManager = $this->app->make(TenantDatabaseManager::class);
        $alphaTenant = DB::table('tenant_dbs')->where('id', $alphaId)->first();
        $betaTenant = DB::table('tenant_dbs')->where('id', $betaId)->first();

        // Provision 2 completely separate physical SQLite files — notice `branch_projects` has NO `team_id` / `tenant_db_id` column!
        foreach ([$alphaTenant, $betaTenant] as $tenantObj) {
            $dbManager->provisionDatabase($tenancy, $tenantObj, function (string $conn): void {
                $this->createDynamicAndSchemaTables($conn);
                Schema::connection($conn)->create('branch_projects', function (Blueprint $table): void {
                    $table->id();
                    $table->string('title');
                    $table->softDeletes();
                    $table->timestamps();
                });
            });
        }

        // Landlord connection was automatically restored after provisioning.
        $this->assertSame('testing', DB::getDefaultConnection());
        $this->assertFileExists($alphaDbPath);
        $this->assertFileExists($betaDbPath);

        // Create Eloquent records in Alpha DB and Beta DB via HTTP routes.
        $this->actingAs($karim)
            ->post('/multi/alpha/projects', ['title' => 'Alpha Dedicated DB Project'])
            ->assertRedirect('/multi/alpha/projects');

        $this->actingAs($karim)
            ->post('/multi/beta/projects', ['title' => 'Beta Dedicated DB Project'])
            ->assertRedirect('/multi/beta/projects');

        // Landlord `branch_projects` table remains completely untouched (0 rows)!
        $this->assertSame('testing', DB::getDefaultConnection());
        $this->assertSame(0, DB::connection('testing')->table('branch_projects')->count());

        // Alpha DB has ONLY Alpha's row (with id=1), Beta DB has ONLY Beta's row (also with id=1 in its own DB!).
        $this->actingAs($karim)
            ->get('/multi/alpha/projects')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('panel.tenant.mode', 'multi_database')
                ->where('panel.tenant.name', 'Alpha Corp')
                ->has('records.data', 1)
                ->where('records.data.0.id', 1)
                ->where('records.data.0.title', 'Alpha Dedicated DB Project')
            );

        $this->actingAs($karim)
            ->get('/multi/beta/projects')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('panel.tenant.mode', 'multi_database')
                ->where('panel.tenant.name', 'Beta Holdings')
                ->has('records.data', 1)
                ->where('records.data.0.id', 1)
                ->where('records.data.0.title', 'Beta Dedicated DB Project')
            );

        // Dynamic modules & records in Multi-DB mode also live inside each tenant's dedicated SQLite file!
        $this->actingAs($karim)
            ->postJson('/multi/alpha/builder/modules', [
                'schema_key' => 'multi.payrolls',
                'status' => 'published',
                'schema' => $this->payrollSchema('multi'),
            ])
            ->assertCreated();

        $this->actingAs($karim)
            ->post('/multi/alpha/payrolls', [
                'employee_name' => 'Alpha Engineer',
                'department' => 'R&D',
                'salary' => 14000,
            ])
            ->assertRedirect('/multi/alpha/payrolls');

        // Beta DB does NOT have `multi.payrolls` schema or records; Landlord DB has 0 dynamic records.
        $this->actingAs($karim)->get('/multi/beta/payrolls')->assertNotFound();
        $this->assertSame(0, DB::connection('testing')->table('dynamic_records')->count());
        $this->assertSame(1, DB::connection('polypanel_tenant_alpha')->table('dynamic_records')->count());
        $this->assertSame('testing', DB::getDefaultConnection());
    }

    public function test_field_level_rbac_and_immutable_revisions_with_rbac_safe_restore(): void
    {
        $admin = GovernanceUser::create(['name' => 'Admin Sara', 'email' => 'sara@example.com']);
        $admin->assignedRoles = ['admin'];

        $hr = GovernanceUser::create(['name' => 'HR Mona', 'email' => 'mona@example.com']);
        $hr->assignedRoles = ['hr'];

        $staff = GovernanceUser::create(['name' => 'Staff Ali', 'email' => 'ali@example.com']);
        $staff->assignedRoles = ['staff'];

        $this->actingAs($admin)
            ->postJson('/admin/builder/modules', [
                'schema_key' => 'admin.payrolls',
                'status' => 'published',
                'schema' => $this->payrollSchema('admin'),
            ])
            ->assertCreated();

        // 1. Admin creates a payroll record -> Revision #1 (`created`).
        $this->actingAs($admin)
            ->post('/admin/payrolls', [
                'employee_name' => 'Hossam',
                'department' => 'Engineering',
                'salary' => 10000,
                'secret_note' => 'Top performer',
            ])
            ->assertRedirect('/admin/payrolls');

        // 2. Staff user cannot see `salary` or `secret_note` in table columns, record data, view infolist, or edit form!
        $this->actingAs($staff)
            ->get('/admin/payrolls')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->has('table.columns', 2)
                ->has('records.data', 1)
                ->where('records.data.0.employee_name', 'Hossam')
                ->missing('records.data.0.salary')
                ->missing('records.data.0.secret_note')
            );

        // 3. HR user CAN view `salary` (marked `readOnly` in edit form), CANNOT view `secret_note`,
        //    and a crafted PUT trying to tamper `salary` to 999999 is silently blocked on the server!
        $this->actingAs($hr)
            ->get('/admin/payrolls/1/edit')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->has('form.fields', 3)
                ->where('form.fields.2.name', 'salary')
                ->where('form.fields.2.readOnly', true)
                ->where('record.salary', 10000)
                ->missing('record.secret_note')
            );

        $this->actingAs($hr)
            ->put('/admin/payrolls/1', [
                'employee_name' => 'Hossam',
                'department' => 'Platform Engineering',
                'salary' => 999999,
                'secret_note' => 'Hacked note',
            ])
            ->assertRedirect('/admin/payrolls');

        // Admin verifies `department` updated to 'Platform Engineering' while `salary` stayed 10000 and `secret_note` stayed 'Top performer'!
        $this->actingAs($admin)
            ->get('/admin/payrolls/1')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('record.department', 'Platform Engineering')
                ->where('record.salary', 10000)
                ->where('record.secret_note', 'Top performer')
            );

        // 4. Admin updates salary to 12500 -> Revision #3 (`updated`).
        $this->actingAs($admin)
            ->put('/admin/payrolls/1', [
                'employee_name' => 'Hossam',
                'department' => 'Platform Engineering',
                'salary' => 12500,
                'secret_note' => 'Promoted to Staff Engineer',
            ])
            ->assertRedirect('/admin/payrolls');

        // 5. Inspect revisions endpoint: Admin sees full payload; Staff sees redacted revisions (no `salary` or `secret_note`).
        $adminRevResp = $this->actingAs($admin)
            ->getJson('/admin/payrolls/1/revisions')
            ->assertOk()
            ->json();

        $this->assertCount(3, $adminRevResp['revisions']);
        $this->assertSame('updated', $adminRevResp['revisions'][0]['action']);
        $this->assertSame((string) $admin->id, $adminRevResp['revisions'][0]['actor_id']);
        $this->assertSame(12500, $adminRevResp['revisions'][0]['after_payload']['salary']);
        $firstRevisionId = $adminRevResp['revisions'][2]['id'];
        $this->assertSame('created', $adminRevResp['revisions'][2]['action']);

        $staffRevResp = $this->actingAs($staff)
            ->getJson('/admin/payrolls/1/revisions')
            ->assertOk()
            ->json();
        $this->assertArrayNotHasKey('salary', $staffRevResp['revisions'][0]['after_payload']);
        $this->assertArrayNotHasKey('secret_note', $staffRevResp['revisions'][0]['after_payload']);
        $this->assertNotContains('salary', $staffRevResp['revisions'][0]['changed_fields']);

        // 6. HR restores Revision #1 (`created`, where department='Engineering' AND salary=10000):
        //    Because HR can edit `department` but CANNOT edit `salary` or `secret_note`,
        //    `department` reverts to 'Engineering' while `salary` stays 12500!
        $this->actingAs($hr)
            ->postJson("/admin/payrolls/1/revisions/{$firstRevisionId}/restore")
            ->assertOk()
            ->assertJsonPath('ok', true)
            ->assertJsonPath('record.department', 'Engineering')
            ->assertJsonPath('record.salary', 12500);

        // 7. Admin restores Revision #1 -> `salary` ALSO reverts to 10000 and appends a `reverted` revision!
        $this->actingAs($admin)
            ->postJson("/admin/payrolls/1/revisions/{$firstRevisionId}/restore")
            ->assertOk()
            ->assertJsonPath('record.salary', 10000)
            ->assertJsonPath('record.secret_note', 'Top performer');

        $finalRevs = $this->actingAs($admin)->getJson('/admin/payrolls/1/revisions')->json('revisions');
        $this->assertCount(5, $finalRevs);
        $this->assertSame('reverted', $finalRevs[0]['action']);
    }

    public function test_restoring_an_old_revision_upcasts_it_to_the_current_schema(): void
    {
        $admin = GovernanceUser::create(['name' => 'Admin Sara', 'email' => 'sara@example.com']);
        $admin->assignedRoles = ['admin'];
        $hr = GovernanceUser::create(['name' => 'HR Mona', 'email' => 'mona@example.com']);
        $hr->assignedRoles = ['hr'];

        $engine = $this->app->make(SchemaEngine::class);
        $schema = $this->payrollSchema();
        $engine->registerSchema('admin.payrolls', $schema, 'builder');
        $this->actingAs($admin)->post('/admin/payrolls', [
            'employee_name' => 'Hossam', 'department' => 'Engineering', 'salary' => 10000, 'secret_note' => 'Top performer',
        ]);

        // Version 2 renames `department` to `team` and `salary` to `base_pay`.
        $schema['form']['fields'][1]['name'] = 'team';
        $schema['form']['fields'][2]['name'] = 'base_pay';
        $schema['table']['columns'][1]['name'] = 'team';
        $schema['table']['columns'][2]['name'] = 'base_pay';
        $schema['upcast'] = [['from_version' => 1, 'rename' => ['department' => 'team', 'salary' => 'base_pay']]];
        $engine->registerSchema('admin.payrolls', $schema, 'builder');

        // `base_pay` is protected from HR, and the stored record is still in the version 1 shape.
        $revision = DB::table('dynamic_record_revisions')->value('id');
        $this->actingAs($hr)
            ->postJson("/admin/payrolls/1/revisions/{$revision}/restore")
            ->assertOk()
            ->assertJsonPath('record.team', 'Engineering')
            ->assertJsonPath('record.base_pay', 10000);

        // Staff can't read the salary of old revisions under its former name either.
        $staff = GovernanceUser::create(['name' => 'Staff Ali', 'email' => 'ali@example.com']);
        $created = $this->actingAs($staff)->getJson('/admin/payrolls/1/revisions')->assertOk()->json('revisions.1');
        $this->assertSame('created', $created['action']);
        $this->assertArrayNotHasKey('salary', $created['after_payload']);
        $this->assertNotContains('salary', $created['changed_fields']);

        $stored = json_decode((string) DB::table('dynamic_records')->value('payload'), true);
        $this->assertSame('Engineering', $stored['team']);
        $this->assertSame(10000, $stored['base_pay']);
        $this->assertSame('Top performer', $stored['secret_note']);
        $this->assertArrayNotHasKey('department', $stored);
    }

    public function test_hidden_fields_cannot_be_inferred_by_sorting_filtering_or_searching(): void
    {
        $admin = GovernanceUser::create(['name' => 'Admin Sara', 'email' => 'sara@example.com']);
        $admin->assignedRoles = ['admin'];
        $staff = GovernanceUser::create(['name' => 'Staff Ali', 'email' => 'ali@example.com']);
        $staff->assignedRoles = ['staff'];

        $schema = $this->payrollSchema();
        $schema['table']['columns'][2]['searchable'] = true;
        $schema['table']['filters'] = [
            ['name' => 'pay', 'column' => 'salary', 'label' => 'Salary', 'type' => 'select', 'options' => []],
            ['name' => 'department', 'label' => 'Department', 'type' => 'select', 'options' => []],
        ];
        $this->app->make(SchemaEngine::class)->registerSchema('admin.payrolls', $schema, 'builder');
        foreach (['Mid' => 5000, 'High' => 9000, 'Low' => 1000] as $name => $salary) {
            $this->actingAs($admin)->post('/admin/payrolls', ['employee_name' => $name, 'department' => 'Ops', 'salary' => $salary]);
        }

        $names = function (GovernanceUser $user, string $query): array {
            $page = $this->actingAs($user)->get("/admin/payrolls?{$query}")->assertOk()->viewData('page');

            return array_column($page['props']['records']['data'], 'employee_name');
        };

        $newestFirst = ['Low', 'High', 'Mid'];
        $this->assertSame(['Low', 'Mid', 'High'], $names($admin, 'sort=salary&direction=asc'));
        $this->assertSame($newestFirst, $names($staff, 'sort=salary&direction=desc'));
        $this->assertSame(['High'], $names($admin, 'filters[pay]=9000'));
        $this->assertSame($newestFirst, $names($staff, 'filters[pay]=9000'));
        $this->assertSame(['High'], $names($admin, 'search=9000'));
        $this->assertSame([], $names($staff, 'search=9000'));
        $this->assertSame($newestFirst, $names($staff, 'filters[department]=Ops'));

        $this->actingAs($staff)
            ->get('/admin/payrolls?sort=salary&filters[pay]=9000')
            ->assertInertia(fn (Assert $page) => $page->where('query.sort', 'id')->missing('query.filters.pay'));
    }
}
