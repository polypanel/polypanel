<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Feature;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsToMany;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Foundation\Auth\User;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use PHPUnit\Framework\Attributes\DataProvider;
use PolyPanel\Engine\Drivers\ArrayDriver;
use PolyPanel\Engine\Drivers\CacheDriver;
use PolyPanel\Engine\Drivers\DatabaseDriver;
use PolyPanel\Engine\Drivers\SchemaDriver;
use PolyPanel\Engine\Dynamic\DynamicRecordStore;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Forms\Form;
use PolyPanel\Forms\Select;
use PolyPanel\Forms\TextInput;
use PolyPanel\Panel;
use PolyPanel\RelationManagers\RelationManager;
use PolyPanel\Resource;
use PolyPanel\Tables\SelectFilter;
use PolyPanel\Tables\Table;
use PolyPanel\Tables\TextColumn;
use PolyPanel\Tenancy\Tenancy;
use PolyPanel\Tenancy\TenantContext;
use PolyPanel\Tenancy\TenantDatabaseManager;
use PolyPanel\Tests\TestCase;
use PolyPanel\Widgets\Chart;
use PolyPanel\Widgets\Stat;
use PolyPanel\Widgets\TableWidget;

class IsolatedMember extends User
{
    protected $table = 'users';

    protected $guarded = [];
}

class IsolatedTag extends Model
{
    protected $table = 'isolated_tags';

    protected $guarded = [];

    public $timestamps = false;
}

class IsolatedTask extends Model
{
    protected $table = 'isolated_tasks';

    protected $guarded = [];

    public $timestamps = false;

    public function tags(): BelongsToMany
    {
        return $this->belongsToMany(IsolatedTag::class, 'isolated_tag_task', 'task_id', 'tag_id');
    }
}

class IsolatedTaskResource extends Resource
{
    public function model(): string
    {
        return IsolatedTask::class;
    }

    public function slug(): string
    {
        return 'tasks';
    }

    public function form(Form $form): Form
    {
        return $form->schema([
            TextInput::make('title')->required(),
            Select::make('category_id')->relationship('isolated_categories')->createOptionForm([
                TextInput::make('name')->required(),
            ]),
            Select::make('country_id')->relationship('isolated_countries'),
            Select::make('tag_ids')->relationship('isolated_tags')->pivot('tags'),
        ]);
    }

    public function table(Table $table): Table
    {
        return $table->columns([TextColumn::make('title')])->filters([
            SelectFilter::make('category_id')->relationship('isolated_categories'),
            SelectFilter::make('country_id')->relationship('isolated_countries'),
        ]);
    }

    public function relations(): array
    {
        return [
            RelationManager::make('tags')->attachable()->formUsing(
                static fn (Form $form): Form => $form->schema([TextInput::make('name')->required()]),
            ),
        ];
    }
}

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
                ->resource(IsolatedTaskResource::class)
                ->widgets([
                    Stat::count('Tags', 'isolated_tags'),
                    Stat::sum('Tag ids', 'isolated_tags', 'id'),
                    Stat::avg('Tag id', 'isolated_tags', 'id'),
                    Chart::bar('Tags by name', 'isolated_tags')->groupBy('name'),
                    Chart::bar('Tag ids by name', 'isolated_tags')->groupBy('name')->sum('id'),
                    TableWidget::make('Latest tags', IsolatedTag::class)->columns([TextColumn::make('name')]),
                    Stat::count('Countries', 'isolated_countries'),
                ])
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

    private function createTaskTables(): IsolatedMember
    {
        Schema::create('users', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
            $table->timestamps();
        });
        Schema::create('team_user', function (Blueprint $table): void {
            $table->unsignedBigInteger('team_id');
            $table->unsignedBigInteger('user_id');
        });
        foreach (['isolated_categories', 'isolated_tags'] as $name) {
            Schema::create($name, function (Blueprint $table): void {
                $table->id();
                $table->unsignedBigInteger('team_id')->nullable();
                $table->string('name');
            });
            DB::table($name)->insert([
                ['id' => 1, 'team_id' => 1, 'name' => 'Cairo row'],
                ['id' => 2, 'team_id' => 2, 'name' => 'Riyadh secret'],
            ]);
        }
        // A lookup table without an ownership column is shared by every tenant.
        Schema::create('isolated_countries', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
        });
        DB::table('isolated_countries')->insert(['id' => 1, 'name' => 'Egypt']);
        Schema::create('isolated_tasks', function (Blueprint $table): void {
            $table->id();
            $table->unsignedBigInteger('team_id')->nullable();
            $table->string('title');
            $table->unsignedBigInteger('category_id')->nullable();
            $table->unsignedBigInteger('country_id')->nullable();
        });
        Schema::create('isolated_tag_task', function (Blueprint $table): void {
            $table->unsignedBigInteger('task_id');
            $table->unsignedBigInteger('tag_id');
        });
        DB::table('isolated_tasks')->insert(['id' => 1, 'team_id' => 1, 'title' => 'Ship']);

        $user = IsolatedMember::create(['name' => 'Karim']);
        DB::table('team_user')->insert(['team_id' => 1, 'user_id' => $user->getKey()]);

        return $user;
    }

    public function test_relation_selects_only_offer_and_accept_the_tenants_rows(): void
    {
        $this->actingAs($this->createTaskTables());

        $this->getJson('/single/cairo/tasks/options/category_id')
            ->assertOk()
            ->assertExactJson(['options' => [['value' => '1', 'label' => 'Cairo row']]]);
        $this->getJson('/single/cairo/tasks/options/country_id')
            ->assertOk()
            ->assertExactJson(['options' => [['value' => '1', 'label' => 'Egypt']]]);

        $this->postJson('/single/cairo/tasks', ['title' => 'A', 'category_id' => 2])->assertJsonValidationErrors('category_id');
        $this->postJson('/single/cairo/tasks', ['title' => 'A', 'tag_ids' => [1, 2]])->assertJsonValidationErrors('tag_ids');
        $this->assertSame(1, DB::table('isolated_tasks')->count());

        $this->post('/single/cairo/tasks', ['title' => 'A', 'category_id' => 1, 'country_id' => 1, 'tag_ids' => [1]])
            ->assertSessionHasNoErrors()
            ->assertRedirect('/single/cairo/tasks');
        $this->assertSame([1], DB::table('isolated_tag_task')->pluck('tag_id')->all());
    }

    public function test_relation_filters_only_offer_and_name_the_tenants_rows(): void
    {
        $this->actingAs($this->createTaskTables());

        $response = $this->get('/single/cairo/tasks?filters[category_id]=2')->assertOk();

        $this->assertStringNotContainsString('Riyadh secret', $response->getContent());
        $filters = collect($response->viewData('page')['props']['table']['filters'])->keyBy('name');
        $this->assertSame([['value' => '1', 'label' => 'Cairo row']], $filters['category_id']['options']);
        $this->assertSame([['value' => '1', 'label' => 'Egypt']], $filters['country_id']['options']);
    }

    public function test_compiled_schemas_dont_carry_other_tenants_options(): void
    {
        $this->actingAs($this->createTaskTables());
        PolyPanel::get('single')->useCompiledSchemas();
        $this->artisan('polypanel:compile')->assertSuccessful();
        $compiled = $this->app->make(SchemaEngine::class)->get('single.tasks');
        $this->assertStringContainsString('Riyadh secret', (string) json_encode($compiled?->schema));

        foreach (['tasks', 'tasks/create', 'tasks/1/edit'] as $page) {
            $content = $this->get("/single/cairo/{$page}")->assertOk()->getContent();
            $this->assertStringContainsString('Cairo row', $content);
            $this->assertStringNotContainsString('Riyadh secret', $content);
        }
    }

    public function test_dashboard_widgets_only_read_the_tenants_rows(): void
    {
        $this->actingAs($this->createTaskTables());

        $response = $this->get('/single/cairo')->assertOk();
        $widgets = $response->viewData('page')['props']['widgets'];

        $this->assertStringNotContainsString('Riyadh secret', $response->getContent());
        $this->assertEquals([1, 1, 1], array_column(array_slice($widgets, 0, 3), 'value'));
        foreach ([3, 4] as $chart) {
            $this->assertSame(['Cairo row'], $widgets[$chart]['labels']);
            $this->assertEquals([1], $widgets[$chart]['data']);
        }
        $this->assertSame(['Cairo row'], array_column($widgets[5]['records'], 'name'));
        // A table without an ownership column is shared, so its rows still count.
        $this->assertSame(1, $widgets[6]['value']);

        // Polling reloads one widget through its own route.
        $this->getJson('/single/cairo/widgets/0')->assertOk()->assertJsonPath('value', 1);
    }

    public function test_options_created_from_a_select_belong_to_the_tenant(): void
    {
        $this->actingAs($this->createTaskTables());

        $id = $this->postJson('/single/cairo/tasks/options/category_id', ['name' => 'New'])->assertCreated()->json('value');

        $this->assertEquals(1, DB::table('isolated_categories')->where('id', $id)->value('team_id'));
    }

    public function test_relation_managers_only_list_attach_and_create_the_tenants_rows(): void
    {
        $this->actingAs($this->createTaskTables());
        $url = '/single/cairo/tasks/1/relations/tags';

        $this->getJson("{$url}/attachable")
            ->assertOk()
            ->assertExactJson(['options' => [['value' => '1', 'label' => 'Cairo row']]]);

        $this->postJson("{$url}/attach", ['records' => [2]])->assertNotFound();
        $this->assertSame(0, DB::table('isolated_tag_task')->count());

        $this->post("{$url}/attach", ['records' => [1]])->assertRedirect();
        $this->post($url, ['name' => 'Urgent'])->assertRedirect();
        $this->assertEquals(1, DB::table('isolated_tags')->where('name', 'Urgent')->value('team_id'));

        // A link made before this fix, or outside the panel, still doesn't show the other tenant's row.
        DB::table('isolated_tag_task')->insert(['task_id' => 1, 'tag_id' => 2]);
        $this->assertSame(
            ['Cairo row', 'Urgent'],
            array_column($this->getJson($url)->assertOk()->json('records.data'), 'name'),
        );
        $this->getJson("{$url}/2")->assertNotFound();
    }

    public function test_dynamic_table_relations_only_offer_the_tenants_rows(): void
    {
        $this->createTaskTables();
        $store = $this->app->make(DynamicRecordStore::class);
        $relation = ['target' => 'table', 'table' => 'isolated_categories', 'title_column' => 'name'];

        $this->inTenant($this->cairo, fn () => $this->assertSame(
            [['value' => '1', 'label' => 'Cairo row']],
            $store->resolveRelationOptions($relation),
        ));
        $this->assertCount(2, $store->resolveRelationOptions($relation));
    }
}
