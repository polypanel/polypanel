<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Feature;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Foundation\Auth\User;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use PHPUnit\Framework\Attributes\TestWith;
use PolyPanel\Actions\Action;
use PolyPanel\Engine\SchemaEngine;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Forms\Form;
use PolyPanel\Forms\Section;
use PolyPanel\Forms\Select;
use PolyPanel\Forms\TextInput;
use PolyPanel\Infolists\Infolist;
use PolyPanel\Infolists\TextEntry;
use PolyPanel\RelationManagers\RelationManager;
use PolyPanel\Resource;
use PolyPanel\Tables\SelectColumn;
use PolyPanel\Tables\SelectFilter;
use PolyPanel\Tables\Table;
use PolyPanel\Tables\TextColumn;
use PolyPanel\Tests\TestCase;

class PermissionUser extends User
{
    protected $table = 'users';

    protected $guarded = [];

    public string $assignedRole = 'staff';
}

class Employee extends Model
{
    protected $guarded = [];

    public $timestamps = false;

    public function bonuses(): HasMany
    {
        return $this->hasMany(Bonus::class);
    }
}

class Bonus extends Model
{
    protected $table = 'bonuses';

    protected $guarded = [];

    public $timestamps = false;
}

class EmployeeResource extends Resource
{
    public function model(): string
    {
        return Employee::class;
    }

    public function recordTitleAttribute(): ?string
    {
        return 'salary';
    }

    public function form(Form $form): Form
    {
        return $form->schema([
            TextInput::make('name')->required(),
            TextInput::make('salary')->numeric()->required()->default('5000')->permissions(view: ['admin', 'hr'], edit: ['admin']),
            Section::make('Private')->canViewRoles(['admin'])->schema([
                TextInput::make('notes'),
            ]),
            Select::make('grade_id')->relationship('grades')->createOptionForm([TextInput::make('name')->required()])
                ->permissions(view: ['admin', 'hr'], edit: ['admin']),
        ]);
    }

    public function table(Table $table): Table
    {
        return $table
            ->columns([
                TextColumn::make('name')->searchable()->sortable(),
                SelectColumn::make('salary')->options(['1' => '1', '9000' => '9000'])->searchable()->sortable(),
                TextColumn::make('notes'),
            ])
            ->filters([SelectFilter::make('pay')->column('salary')->options(['9000' => 'High'])])
            ->actions([Action::replicate()])
            ->defaultSort('salary')
            ->exportable();
    }

    public function relations(): array
    {
        return [
            RelationManager::make('bonuses')
                ->formUsing(static fn (Form $form): Form => $form->schema([
                    TextInput::make('name')->required(),
                    TextInput::make('amount')->default('100')->canViewRoles(['admin']),
                ]))
                ->tableUsing(static fn (Table $table): Table => $table->columns([
                    TextColumn::make('name'),
                    TextColumn::make('amount')->sortable(),
                ])),
        ];
    }
}

class EmployeeCardResource extends EmployeeResource
{
    public function slug(): string
    {
        return 'cards';
    }

    public function infolist(Infolist $infolist): ?Infolist
    {
        return $infolist->schema([
            TextEntry::make('name')->canViewRoles(['admin']),
            TextEntry::make('salary'),
            TextEntry::make('id'),
        ]);
    }
}

/**
 * `Field::permissions()` in resources defined in code.
 */
class FieldPermissionsTest extends TestCase
{
    protected function defineEnvironment($app): void
    {
        parent::defineEnvironment($app);

        PolyPanel::get('admin')
            ->resource(EmployeeResource::class)
            ->resource(EmployeeCardResource::class)
            ->resolveRolesUsing(static fn (mixed $user): array => $user instanceof PermissionUser ? [$user->assignedRole] : []);
    }

    protected function setUp(): void
    {
        parent::setUp();

        Schema::create('users', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
            $table->timestamps();
        });
        Schema::create('grades', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
        });
        Schema::create('employees', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
            $table->integer('salary')->nullable();
            $table->string('notes')->nullable();
            $table->unsignedBigInteger('grade_id')->nullable();
        });
        Schema::create('bonuses', function (Blueprint $table): void {
            $table->id();
            $table->unsignedBigInteger('employee_id');
            $table->string('name');
            $table->integer('amount')->nullable();
        });
        DB::table('employees')->insert([
            ['id' => 1, 'name' => 'Mid', 'salary' => 5000, 'notes' => 'private-note'],
            ['id' => 2, 'name' => 'High', 'salary' => 9000, 'notes' => null],
            ['id' => 3, 'name' => 'Low', 'salary' => 1000, 'notes' => null],
        ]);
        DB::table('bonuses')->insert(['id' => 1, 'employee_id' => 1, 'name' => 'Eid', 'amount' => 777]);
    }

    private function as(string $role): static
    {
        $user = PermissionUser::firstOrCreate(['name' => $role]);
        $user->assignedRole = $role;

        return $this->actingAs($user);
    }

    /**
     * @return array<string, mixed>
     */
    private function props(string $role, string $url): array
    {
        return $this->as($role)->get($url)->assertOk()->viewData('page')['props'];
    }

    #[TestWith([false])]
    #[TestWith([true])]
    public function test_pages_leave_out_fields_the_viewer_cannot_see(bool $compiled): void
    {
        if ($compiled) {
            PolyPanel::get('admin')->useCompiledSchemas();
            $this->app->make(SchemaEngine::class)->compile();
        }

        $list = $this->props('staff', '/admin/employees');
        $this->assertSame(['name'], array_column($list['table']['columns'], 'name'));
        $this->assertSame([], $list['table']['filters']);
        foreach (['', '/create', '/1', '/1/edit'] as $path) {
            $props = json_encode($this->props('staff', "/admin/employees{$path}"));
            foreach (['salary', 'notes', 'private-note', 'grade_id', '9000'] as $secret) {
                $this->assertStringNotContainsString($secret, $props, "[{$path}] shows {$secret}");
            }
        }

        $edit = $this->props('hr', '/admin/employees/1/edit');
        $this->assertSame(['name', 'salary', 'grade_id'], array_column($edit['form']['fields'], 'name'));
        $this->assertTrue($edit['form']['fields'][1]['readOnly']);
        $this->assertSame(5000, $edit['record']['salary']);
        $this->assertArrayNotHasKey('notes', $edit['record']);

        $edit = $this->props('admin', '/admin/employees/1/edit');
        $this->assertCount(4, $edit['form']['fields']);
        $this->assertArrayNotHasKey('readOnly', $edit['form']['fields'][1]);
        $this->assertSame('private-note', $edit['record']['notes']);
        $this->assertSame('5000', $edit['recordTitle']);
    }

    public function test_infolist_entries_follow_their_own_and_the_forms_permissions(): void
    {
        $props = $this->props('staff', '/admin/cards/1');
        $this->assertSame(['id'], array_column($props['infolist']['fields'], 'name'));
        $this->assertSame(['id' => 1], $props['record']);

        $props = $this->props('hr', '/admin/cards/1');
        $this->assertSame(['salary', 'id'], array_column($props['infolist']['fields'], 'name'));
        $this->assertArrayNotHasKey('name', $props['record']);
    }

    public function test_writes_ignore_fields_the_viewer_cannot_edit(): void
    {
        $tampered = ['name' => 'Renamed', 'salary' => 1, 'notes' => 'tampered', 'grade_id' => 1];
        DB::table('grades')->insert(['name' => 'A']);

        foreach (['staff', 'hr'] as $role) {
            $this->as($role)->put('/admin/employees/1', $tampered)->assertSessionHasNoErrors();
            $row = (array) DB::table('employees')->find(1);
            $this->assertSame(['Renamed', 5000, 'private-note', null], [$row['name'], $row['salary'], $row['notes'], $row['grade_id']]);
        }

        // Fields the viewer can't fill in get their default on create.
        $this->as('staff')->post('/admin/employees', $tampered)->assertSessionHasNoErrors();
        $row = (array) DB::table('employees')->find(4);
        $this->assertSame([5000, null, null], [$row['salary'], $row['notes'], $row['grade_id']]);

        $this->as('admin')->put('/admin/employees/1', $tampered)->assertSessionHasNoErrors();
        $this->assertSame(1, DB::table('employees')->where('id', 1)->value('salary'));
    }

    public function test_inline_edits_and_options_check_permissions(): void
    {
        $this->as('staff')->patchJson('/admin/employees/1/columns/salary', ['value' => '1'])->assertNotFound();
        $this->as('hr')->patchJson('/admin/employees/1/columns/salary', ['value' => '1'])->assertForbidden();
        $this->assertSame(5000, DB::table('employees')->where('id', 1)->value('salary'));
        $this->as('admin')->patchJson('/admin/employees/1/columns/salary', ['value' => '1'])->assertOk();

        $options = '/admin/employees/options/grade_id';
        $this->as('staff')->getJson($options)->assertNotFound();
        $this->as('staff')->postJson($options, ['name' => 'A'])->assertNotFound();
        $this->as('hr')->getJson($options)->assertOk();
        $this->as('hr')->postJson($options, ['name' => 'A'])->assertForbidden();
        $this->as('admin')->postJson($options, ['name' => 'A'])->assertCreated();
    }

    public function test_hidden_values_cannot_be_inferred_or_exported(): void
    {
        $names = fn (string $role, string $query): array => array_column(
            $this->props($role, "/admin/employees?{$query}")['records']['data'],
            'name',
        );

        $this->assertSame(['High', 'Mid', 'Low'], $names('admin', 'sort=salary&direction=desc'));
        $this->assertSame(['Mid', 'High', 'Low'], $names('staff', 'sort=salary'));
        $this->assertSame(['High'], $names('hr', 'filters[pay]=9000'));
        $this->assertCount(3, $names('staff', 'filters[pay]=9000'));
        $this->assertSame([], $names('staff', 'search=9000'));

        $this->assertStringNotContainsString('9000', $this->as('staff')->get('/admin/employees/export')->assertOk()->getContent());
        $this->assertStringContainsString('9000', $this->as('hr')->get('/admin/employees/export')->assertOk()->getContent());

        $this->as('staff')->getJson('/admin/search?q=9000')->assertExactJson(['results' => []]);
        $this->assertNotSame([], $this->as('admin')->getJson('/admin/search?q=9000')->json('results'));
    }

    public function test_relation_managers_apply_their_forms_permissions(): void
    {
        $url = '/admin/employees/1/relations/bonuses';

        $manager = $this->props('staff', '/admin/employees/1')['relationManagers'][0];
        $this->assertSame(['name'], array_column($manager['form']['fields'], 'name'));
        $this->assertSame(['name'], array_column($manager['table']['columns'], 'name'));
        $this->assertStringNotContainsString('777', $this->as('staff')->getJson($url)->assertOk()->getContent());
        $this->assertStringNotContainsString('777', $this->as('staff')->getJson("{$url}/1")->assertOk()->getContent());

        $this->as('staff')->put("{$url}/1", ['name' => 'Eid 2', 'amount' => 1]);
        $this->assertSame(777, DB::table('bonuses')->where('id', 1)->value('amount'));
        $this->as('staff')->post($url, ['name' => 'New', 'amount' => 1]);
        $this->assertSame(100, DB::table('bonuses')->where('name', 'New')->value('amount'));

        $this->assertStringContainsString('777', $this->as('admin')->getJson($url)->getContent());
    }
}
