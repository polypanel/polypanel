# Testing a PHP panel

PolyPanel's pages are normal Laravel routes that answer with Inertia, so you test them with PHPUnit and
Inertia's assertions:

```php
namespace Tests\Feature;

use App\Models\Product;
use App\Models\User;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Inertia\Testing\AssertableInertia as Assert;
use Tests\TestCase;

class ProductResourceTest extends TestCase
{
    use RefreshDatabase;

    public function test_it_lists_and_searches_products(): void
    {
        Product::create(['name' => 'Desk', 'sku' => 'DESK-1']);
        Product::create(['name' => 'Lamp', 'sku' => 'LAMP-1']);

        $this->actingAs(User::factory()->create())
            ->get('/admin/products?search=Desk')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/ListRecords')
                ->has('records.data', 1)
                ->where('records.data.0.name', 'Desk')
            );
    }

    public function test_it_validates_and_creates_a_product(): void
    {
        $this->actingAs(User::factory()->create());

        $this->post('/admin/products', ['name' => ''])->assertSessionHasErrors('name');

        $this->post('/admin/products', ['name' => 'Chair', 'sku' => 'CHAIR-1'])
            ->assertRedirect('/admin/products');

        $this->assertDatabaseHas('products', ['name' => 'Chair']);
    }
}
```

`component()` also checks that the page's file exists. Inertia looks for it in the folders of its
`testing.page_paths` (or `pages.paths`) setting; if yours are elsewhere, change that, or set
`inertia.testing.ensure_pages_exist` to `false`.

## Requests

| Request | What it does |
| --- | --- |
| `GET /admin/products` | the list, with `search`, `sort`, `direction`, `page`, `per_page`, and `filters[status]` |
| `POST /admin/products` | creates a record |
| `GET /admin/products/{id}`, `GET /admin/products/{id}/edit` | the view and edit pages |
| `PUT /admin/products/{id}`, `DELETE /admin/products/{id}` | saves and deletes |
| `POST /admin/products/bulk-delete` | deletes the records in `ids` |
| `PATCH /admin/products/{id}/columns/{column}` | saves `value` from an inline column |
| `POST /admin/products/actions/record/{action}` | runs a record action on `_record` |
| `POST /admin/products/actions/bulk/{action}` | runs a bulk action on `_ids` |
| `POST /admin/products/actions/header/{action}` | runs a header action |

In a [tenant panel](tenancy.md), the tenant's slug comes after the panel's path:
`/workspace/cairo/products`.

```php
$this->actingAs($user)
    ->post('/admin/products/actions/record/publish', ['_record' => $product->id])
    ->assertRedirect('/admin/products');

$this->assertSame('published', $product->fresh()->status);
```

## Permissions

Test what a user must not do as well:

```php
$this->actingAs($guest)->get('/admin/products')->assertForbidden();

$this->actingAs($editor)
    ->get('/admin/products')
    ->assertInertia(fn (Assert $page) => $page->missing('records.data.0.cost'));
```
