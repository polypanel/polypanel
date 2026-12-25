<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Feature;

use Illuminate\Database\Schema\Blueprint;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Hash;
use Illuminate\Support\Facades\Schema;
use Illuminate\Support\Facades\Storage;
use Inertia\Testing\AssertableInertia as Assert;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Panel;
use PolyPanel\Tables\TextColumn;
use PolyPanel\Tests\Fixtures\Category;
use PolyPanel\Tests\Fixtures\ProductNote;
use PolyPanel\Tests\Fixtures\ShopProduct;
use PolyPanel\Tests\Fixtures\ShopProductResource;
use PolyPanel\Tests\Fixtures\Tag;
use PolyPanel\Tests\Fixtures\TestUser;
use PolyPanel\Tests\TestCase;
use PolyPanel\Widgets\Chart;
use PolyPanel\Widgets\TableWidget;

require_once __DIR__.'/../Fixtures/ShopModels.php';

class FilamentParityTest extends TestCase
{
    protected function defineEnvironment($app): void
    {
        parent::defineEnvironment($app);

        $app['config']->set('auth.providers.users.model', TestUser::class);

        PolyPanel::register(
            Panel::make('shop')
                ->path('/shop')
                ->brandName('PolyShop')
                ->resource(ShopProductResource::class)
                ->widgets([
                    Chart::bar('By Status', 'shop_products')
                        ->groupBy('status')
                        ->labels(['draft' => 'Draft', 'published' => 'Published']),
                    TableWidget::make('Latest Shop Products', ShopProduct::class)
                        ->columns([TextColumn::make('name'), TextColumn::make('price')->money('USD')])
                        ->sort('id', true)
                        ->limit(5),
                ])
        );

        PolyPanel::register(
            Panel::make('secure')
                ->path('/secure')
                ->brandName('Secure Admin')
                ->login()
                ->registration()
                ->canAccess(static fn ($user): bool => $user !== null && str_ends_with((string) $user->email, '@acme.test'))
        );
    }

    protected function setUp(): void
    {
        parent::setUp();

        ShopProductResource::$headerActionRuns = 0;

        Schema::create('users', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
            $table->string('email')->unique();
            $table->string('password');
            $table->rememberToken();
            $table->timestamps();
        });

        Schema::create('categories', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
            $table->timestamps();
        });

        Schema::create('tags', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
            $table->timestamps();
        });

        Schema::create('shop_products', function (Blueprint $table): void {
            $table->id();
            $table->string('name');
            $table->foreignId('category_id')->nullable();
            $table->string('status')->default('draft');
            $table->decimal('price', 10, 2)->default(10);
            $table->string('cover_image')->nullable();
            $table->text('body')->nullable();
            $table->text('summary')->nullable();
            $table->string('accent_color')->nullable();
            $table->string('visibility')->nullable();
            $table->json('flags')->nullable();
            $table->json('tags_list')->nullable();
            $table->json('metadata')->nullable();
            $table->json('specs')->nullable();
            $table->json('blocks')->nullable();
            $table->string('wizard_note')->nullable();
            $table->timestamps();
        });

        Schema::create('product_notes', function (Blueprint $table): void {
            $table->id();
            $table->foreignId('shop_product_id');
            $table->string('body');
            $table->timestamps();
        });

        Schema::create('shop_product_tag', function (Blueprint $table): void {
            $table->foreignId('shop_product_id');
            $table->foreignId('tag_id');
        });
    }

    public function test_record_bulk_header_replicate_actions_and_csv_export(): void
    {
        $cat = Category::create(['name' => 'Hardware']);
        $draft = ShopProduct::create(['name' => '=SUM(A1)', 'category_id' => $cat->id, 'status' => 'draft', 'price' => 25]);
        $published = ShopProduct::create(['name' => 'Keycaps', 'category_id' => $cat->id, 'status' => 'published', 'price' => 40]);

        // List page includes actions, ActionGroup metadata, and per-row _hiddenActions.
        $this->get('/shop/shop-products')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/ListRecords')
                ->has('table.actions', 3)
                ->where('table.actions.1.group.label', 'More')
                ->where('table.actions.2.replicate', true)
                ->where('table.exportable', true)
            );

        // Record action executes on visible record and is forbidden on hidden record.
        $this->post('/shop/shop-products/actions/record/publish', ['_record' => $draft->id])
            ->assertRedirect('/shop/shop-products');
        $this->assertSame('published', $draft->fresh()->status);

        $this->post('/shop/shop-products/actions/record/publish', ['_record' => $published->id])
            ->assertStatus(403);

        // Modal form action validates and updates.
        $this->post('/shop/shop-products/actions/record/reprice', ['_record' => $draft->id, 'price' => 0])
            ->assertSessionHasErrors(['price']);
        $this->post('/shop/shop-products/actions/record/reprice', ['_record' => $draft->id, 'price' => 99])
            ->assertRedirect('/shop/shop-products');
        $this->assertEquals(99, (float) $draft->fresh()->price);

        // Action::replicate duplicates record with form override.
        $this->post('/shop/shop-products/actions/record/duplicate', [
            '_record' => $published->id,
            'name' => 'Keycaps Copy',
        ])->assertRedirect('/shop/shop-products');
        $this->assertDatabaseHas('shop_products', ['name' => 'Keycaps Copy', 'status' => 'published']);

        // Bulk action & header action.
        $draft2 = ShopProduct::create(['name' => 'Cable', 'category_id' => $cat->id, 'status' => 'draft', 'price' => 12]);
        $this->post('/shop/shop-products/actions/bulk/bulk_publish', ['_ids' => [$draft2->id]])
            ->assertRedirect('/shop/shop-products');
        $this->assertSame('published', $draft2->fresh()->status);

        $this->post('/shop/shop-products/actions/header/recalculate')
            ->assertRedirect('/shop/shop-products');
        $this->assertSame(1, ShopProductResource::$headerActionRuns);

        // CSV export defuses formula-like values (=SUM(A1) -> '=SUM(A1)).
        $csv = $this->get('/shop/shop-products/export')
            ->assertOk()
            ->assertHeader('Content-Type', 'text/csv; charset=utf-8')
            ->getContent();
        $this->assertStringContainsString("'=SUM(A1)", (string) $csv);
        $this->assertStringContainsString('Hardware', (string) $csv);
    }

    public function test_relationships_dotted_columns_pivots_create_option_and_relation_managers(): void
    {
        $cat = Category::create(['name' => 'Audio']);
        $tag1 = Tag::create(['name' => 'Wireless']);
        $tag2 = Tag::create(['name' => 'Studio']);

        // Remote relationship options search and inline createOptionForm.
        $this->getJson('/shop/shop-products/options/category_id?q=Aud')
            ->assertOk()
            ->assertJsonPath('options.0.label', 'Audio');

        $createdCat = $this->postJson('/shop/shop-products/options/category_id', ['name' => 'Displays'])
            ->assertCreated()
            ->assertJsonPath('label', 'Displays')
            ->json('value');

        // Store with relationship + pivot tags + rich text sanitization.
        $this->post('/shop/shop-products', [
            'name' => 'Studio Headphones',
            'category_id' => $createdCat,
            'tag_ids' => [$tag1->id, $tag2->id],
            'status' => 'published',
            'body' => '<p onclick="evil()">Clean</p><script>alert(1)</script><a href="javascript:alert(1)">Link</a>',
        ])->assertRedirect('/shop/shop-products');

        $product = ShopProduct::where('name', 'Studio Headphones')->firstOrFail();
        $this->assertSame([$tag1->id, $tag2->id], $product->tags()->pluck('tags.id')->all());
        $this->assertStringNotContainsString('<script>', (string) $product->body);
        $this->assertStringNotContainsString('onclick', (string) $product->body);
        $this->assertStringNotContainsString('javascript:', (string) $product->body);
        $this->assertStringContainsString('<p>Clean</p>', (string) $product->body);

        // Dotted column eager-loading & whereHas search.
        $this->get('/shop/shop-products?search=Displays')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('records.total', 1)
                ->where('records.data.0.category.name', 'Displays')
            );

        // Edit page loads pivot tag IDs and relationManagers schema.
        $this->get("/shop/shop-products/{$product->id}/edit")
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('record.tag_ids', [(string) $tag1->id, (string) $tag2->id])
                ->has('relationManagers', 2)
                ->where('relationManagers.0.name', 'notes')
                ->where('relationManagers.1.pivot', true)
                ->where('relationManagers.1.canAttach', true)
            );

        // HasMany RelationManager CRUD.
        $this->post("/shop/shop-products/{$product->id}/relations/notes", ['body' => 'Check warranty'])
            ->assertRedirect();
        $note = ProductNote::firstOrFail();

        $this->getJson("/shop/shop-products/{$product->id}/relations/notes?search=warranty")
            ->assertOk()
            ->assertJsonPath('records.total', 1)
            ->assertJsonPath('records.data.0.body', 'Check warranty');

        $this->put("/shop/shop-products/{$product->id}/relations/notes/{$note->id}", ['body' => 'Warranty verified'])
            ->assertRedirect();
        $this->assertSame('Warranty verified', $note->fresh()->body);

        $this->delete("/shop/shop-products/{$product->id}/relations/notes/{$note->id}")
            ->assertRedirect();
        $this->assertDatabaseCount('product_notes', 0);

        // BelongsToMany RelationManager attachable, attach, detach.
        $tag3 = Tag::create(['name' => 'Pro']);
        $this->getJson("/shop/shop-products/{$product->id}/relations/tags/attachable?q=Pro")
            ->assertOk()
            ->assertJsonPath('options.0.label', 'Pro');

        $this->post("/shop/shop-products/{$product->id}/relations/tags/attach", ['records' => [$tag3->id]])
            ->assertRedirect();
        $this->assertTrue($product->tags()->where('tags.id', $tag3->id)->exists());

        $this->post("/shop/shop-products/{$product->id}/relations/tags/detach", ['records' => [$tag1->id]])
            ->assertRedirect();
        $this->assertFalse($product->tags()->where('tags.id', $tag1->id)->exists());
    }

    public function test_file_upload_session_verification_cleanup_and_image_urls(): void
    {
        Storage::fake('public');

        // Reject unverified forged path.
        $this->post('/shop/shop-products', [
            'name' => 'Forged Cover',
            'status' => 'draft',
            'cover_image' => 'covers/not-uploaded.png',
        ])->assertStatus(422);

        // Upload real image and save.
        $upload1 = $this->postJson('/shop/shop-products/upload', [
            'field' => 'cover_image',
            'file' => UploadedFile::fake()->image('first.png', 100, 100),
        ])->assertOk()->json();

        $path1 = $upload1['path'];
        Storage::disk('public')->assertExists($path1);

        $this->post('/shop/shop-products', [
            'name' => 'Desk Lamp',
            'status' => 'published',
            'cover_image' => $path1,
        ])->assertRedirect('/shop/shop-products');

        $product = ShopProduct::where('name', 'Desk Lamp')->firstOrFail();

        // View page attaches `_files` URL map.
        $this->get("/shop/shop-products/{$product->id}")
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/ViewRecord')
                ->where('record._files', static fn ($files): bool => is_array($files) || $files instanceof \Illuminate\Support\Collection
                    ? isset($files[$path1]['url']) && is_string($files[$path1]['url'])
                    : false)
            );

        // Replacing cover_image deletes old file from disk.
        $upload2 = $this->postJson('/shop/shop-products/upload', [
            'field' => 'cover_image',
            'file' => UploadedFile::fake()->image('second.png', 100, 100),
        ])->assertOk()->json();
        $path2 = $upload2['path'];

        $this->put("/shop/shop-products/{$product->id}", [
            'name' => 'Desk Lamp',
            'status' => 'published',
            'cover_image' => $path2,
        ])->assertRedirect('/shop/shop-products');

        Storage::disk('public')->assertMissing($path1);
        Storage::disk('public')->assertExists($path2);
    }

    public function test_charts_table_widget_global_search_and_builtin_auth(): void
    {
        $cat = Category::create(['name' => 'Peripherals']);
        ShopProduct::create(['name' => 'Mechanical Mouse', 'category_id' => $cat->id, 'status' => 'published', 'price' => 55]);
        ShopProduct::create(['name' => 'Draft Pad', 'category_id' => $cat->id, 'status' => 'draft', 'price' => 15]);

        // Dashboard renders Chart + TableWidget and panel includes searchUrl.
        $this->get('/shop')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/Dashboard')
                ->where('panel.searchUrl', '/shop/search')
                ->where('widgets.0.type', 'chart')
                ->where('widgets.0.chartType', 'bar')
                ->where('widgets.0.labels', ['Draft', 'Published'])
                ->where('widgets.0.data', [1, 1])
                ->where('widgets.1.type', 'table')
                ->has('widgets.1.records', 2)
            );

        // Global search matches across both own column and related category.name.
        $this->getJson('/shop/search?q=Peripherals')
            ->assertOk()
            ->assertJsonPath('results.0.items.0.title', 'Mechanical Mouse');

        // Built-in Auth panel redirects guests to /secure/login.
        $this->get('/secure')->assertRedirect('/secure/login');

        $this->get('/secure/login')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/Login')
                ->where('loginUrl', '/secure/login')
                ->where('registerUrl', '/secure/register')
            );

        // Registration creates user, signs in, and enforces canAccess.
        $this->post('/secure/register', [
            'name' => 'Amira',
            'email' => 'amira@acme.test',
            'password' => 'secret1234',
            'password_confirmation' => 'secret1234',
        ])->assertRedirect('/secure');

        $this->get('/secure')->assertOk();

        // Profile view & update.
        $this->get('/secure/profile')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/EditProfile')
                ->where('profile.email', 'amira@acme.test')
            );

        $this->put('/secure/profile', [
            'name' => 'Amira Updated',
            'email' => 'amira@acme.test',
            'current_password' => 'secret1234',
            'password' => 'newpass1234',
            'password_confirmation' => 'newpass1234',
        ])->assertRedirect('/secure/profile');

        $user = TestUser::where('email', 'amira@acme.test')->firstOrFail();
        $this->assertSame('Amira Updated', $user->name);
        $this->assertTrue(Hash::check('newpass1234', $user->password));

        // Logout redirects back to /secure/login.
        $this->post('/secure/logout')->assertRedirect('/secure/login');
        $this->get('/secure')->assertRedirect('/secure/login');
    }
}
