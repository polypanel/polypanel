<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Feature;

use Inertia\Testing\AssertableInertia as Assert;
use PolyPanel\Tests\Fixtures\Product;
use PolyPanel\Tests\Fixtures\ProductResource;
use PolyPanel\Tests\TestCase;

class PanelTest extends TestCase
{
    public function test_dashboard_renders_panel_and_stat_widgets(): void
    {
        Product::create(['name' => 'Coffee', 'sku' => 'COF-1', 'price' => 12.5, 'status' => 'published']);
        Product::create(['name' => 'Tea', 'sku' => 'TEA-1', 'price' => 8.0, 'status' => 'draft']);

        $this->get('/admin')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/Dashboard')
                ->where('panel.id', 'admin')
                ->where('panel.brandName', 'Acme')
                ->where('panel.primaryColor', 'amber')
                ->where('panel.dashboardActive', true)
                ->has('panel.navigation', 1)
                ->where('panel.navigation.0.label', 'Products')
                ->where('panel.navigation.0.url', '/admin/products')
                ->has('widgets', 1)
                ->where('widgets.0.type', 'stat')
                ->where('widgets.0.label', 'Products')
                ->where('widgets.0.value', 2)
            );

        $this->getJson('/admin/widgets/0')
            ->assertOk()
            ->assertJson([
                'id' => 0,
                'type' => 'stat',
                'label' => 'Products',
                'value' => 2,
            ]);
    }

    public function test_list_records_supports_search_sort_and_filters(): void
    {
        Product::create(['name' => 'Zebra Mug', 'sku' => 'Z-1', 'price' => 20, 'status' => 'published', 'is_featured' => true]);
        Product::create(['name' => 'Alpha Cup', 'sku' => 'A-1', 'price' => 10, 'status' => 'draft', 'is_featured' => false]);
        Product::create(['name' => 'Beta Cup', 'sku' => 'B-1', 'price' => 15, 'status' => 'published', 'is_featured' => false]);

        // Default sort ascending by name.
        $this->get('/admin/products')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/ListRecords')
                ->where('resource.slug', 'products')
                ->where('records.total', 3)
                ->where('records.data.0.name', 'Alpha Cup')
                ->where('records.data.2.name', 'Zebra Mug')
                ->where('records.data.0._can.edit', true)
                ->where('records.data.0._can.delete', true)
            );

        // Search + sort descending by price.
        $this->get('/admin/products?search=Cup&sort=price&direction=desc')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('records.total', 2)
                ->where('records.data.0.name', 'Beta Cup')
                ->where('records.data.1.name', 'Alpha Cup')
            );

        // SelectFilter + TernaryFilter.
        $this->get('/admin/products?filters[status]=published&filters[is_featured]=true')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('records.total', 1)
                ->where('records.data.0.name', 'Zebra Mug')
                ->has('indicators', 2)
            );
    }

    public function test_create_and_store_validates_and_persists_record(): void
    {
        $this->get('/admin/products/create')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/CreateRecord')
                ->where('form.columns', 2)
                ->where('record.status', 'draft')
            );

        // Missing required fields fails validation.
        $this->post('/admin/products', ['name' => ''])
            ->assertSessionHasErrors(['name', 'sku', 'price', 'status']);

        // Valid payload succeeds.
        $this->post('/admin/products', [
            'name' => 'Espresso',
            'sku' => 'ESP-1',
            'description' => 'Rich roast',
            'price' => 18.50,
            'status' => 'published',
            'is_featured' => true,
        ])
            ->assertRedirect('/admin/products')
            ->assertSessionHas('polypanel.type', 'success');

        $this->assertDatabaseHas('products', [
            'name' => 'Espresso',
            'sku' => 'ESP-1',
            'status' => 'published',
        ]);

        // Duplicate SKU fails unique validation.
        $this->post('/admin/products', [
            'name' => 'Another',
            'sku' => 'ESP-1',
            'price' => 10,
            'status' => 'draft',
        ])->assertSessionHasErrors(['sku']);
    }

    public function test_view_edit_and_update_record(): void
    {
        $product = Product::create([
            'name' => 'Latte',
            'sku' => 'LAT-1',
            'price' => 5.5,
            'status' => 'draft',
            'is_featured' => false,
        ]);

        // ViewRecord auto-mirrors the form into an infolist.
        $this->get("/admin/products/{$product->id}")
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/ViewRecord')
                ->where('recordTitle', 'Latte')
                ->where('record.sku', 'LAT-1')
                ->has('infolist.fields', 1)
            );

        // EditRecord renders with existing values.
        $this->get("/admin/products/{$product->id}/edit")
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('PolyPanel/EditRecord')
                ->where('recordTitle', 'Latte')
                ->where('record.name', 'Latte')
            );

        // Update keeping the same SKU passes unique validation.
        $this->put("/admin/products/{$product->id}", [
            'name' => 'Oat Latte',
            'sku' => 'LAT-1',
            'price' => 6.25,
            'status' => 'published',
            'is_featured' => true,
        ])->assertRedirect('/admin/products');

        $this->assertDatabaseHas('products', [
            'id' => $product->id,
            'name' => 'Oat Latte',
            'status' => 'published',
        ]);
    }

    public function test_soft_delete_restore_force_delete_and_bulk_delete(): void
    {
        $a = Product::create(['name' => 'Item A', 'sku' => 'A1', 'price' => 10, 'status' => 'draft']);
        $b = Product::create(['name' => 'Item B', 'sku' => 'B1', 'price' => 20, 'status' => 'draft']);

        // Soft delete A.
        $this->delete("/admin/products/{$a->id}")->assertRedirect('/admin/products');
        $this->assertSoftDeleted('products', ['id' => $a->id]);

        // Trashed filter shows A.
        $this->get('/admin/products?filters[trashed]=only')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('resource.trashed', true)
                ->where('records.total', 1)
                ->where('records.data.0.id', $a->id)
                ->where('records.data.0._can.restore', true)
                ->where('records.data.0._can.forceDelete', true)
            );

        // Restore A.
        $this->post("/admin/products/{$a->id}/restore")->assertRedirect('/admin/products');
        $this->assertDatabaseHas('products', ['id' => $a->id, 'deleted_at' => null]);

        // Bulk delete A and B.
        $this->post('/admin/products/bulk-delete', ['ids' => [$a->id, $b->id]])
            ->assertRedirect('/admin/products');
        $this->assertSoftDeleted('products', ['id' => $a->id]);
        $this->assertSoftDeleted('products', ['id' => $b->id]);

        // Force delete A.
        $this->delete("/admin/products/{$a->id}/force")->assertRedirect('/admin/products');
        $this->assertDatabaseMissing('products', ['id' => $a->id]);
    }

    public function test_inline_editable_columns(): void
    {
        $product = Product::create(['name' => 'Mocha', 'sku' => 'M-1', 'price' => 5, 'status' => 'draft', 'is_featured' => false]);

        $this->patchJson("/admin/products/{$product->id}/columns/is_featured", ['value' => true])
            ->assertOk()
            ->assertJson(['value' => true]);

        $this->patchJson("/admin/products/{$product->id}/columns/status", ['value' => 'published'])
            ->assertOk()
            ->assertJson(['value' => 'published']);

        // Invalid select option fails validation.
        $this->patchJson("/admin/products/{$product->id}/columns/status", ['value' => 'invalid'])
            ->assertStatus(422);
    }

    public function test_authorization_blocks_forbidden_actions(): void
    {
        $product = Product::create(['name' => 'Locked', 'sku' => 'L-1', 'price' => 9, 'status' => 'draft']);

        ProductResource::$allowCreate = false;
        ProductResource::$allowDelete = false;

        $this->get('/admin/products/create')->assertForbidden();
        $this->post('/admin/products', ['name' => 'X', 'sku' => 'X', 'price' => 1, 'status' => 'draft'])->assertForbidden();
        $this->delete("/admin/products/{$product->id}")->assertForbidden();

        // Bulk delete skips records the user cannot delete.
        $this->post('/admin/products/bulk-delete', ['ids' => [$product->id]])->assertRedirect('/admin/products');
        $this->assertDatabaseHas('products', ['id' => $product->id, 'deleted_at' => null]);
    }

    public function test_locale_switching_enables_rtl_and_translations(): void
    {
        $this->post('/admin/locale', ['locale' => 'ar'])->assertRedirect();

        $this->get('/admin')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('panel.language.locale', 'ar')
                ->where('panel.language.direction', 'rtl')
                ->where('panel.language.translations.Products', 'المنتجات')
            );
    }
}
