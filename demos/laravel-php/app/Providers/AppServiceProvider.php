<?php

namespace App\Providers;

use App\PolyPanel\Resources\CategoryResource;
use App\PolyPanel\Resources\ProductResource;
use Illuminate\Support\ServiceProvider;
use PolyPanel\Facades\PolyPanel;
use PolyPanel\Panel;
use PolyPanel\Widgets\Stat;

class AppServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        //
    }

    public function boot(): void
    {
        PolyPanel::register(
            Panel::make('admin')
                ->path('/admin')
                ->brandName('PolyPanel Laravel')
                ->primaryColor('amber')
                ->sidebarCollapsible()
                ->locale('en')
                ->locales(['en', 'ar'])
                ->translations('ar', [
                    'Catalog' => 'الكتالوج',
                    'Products' => 'المنتجات',
                    'Product' => 'منتج',
                    'Categories' => 'الفئات',
                    'Category' => 'فئة',
                    'Name' => 'الاسم',
                    'Price' => 'السعر',
                    'Stock' => 'المخزون',
                    'Status' => 'الحالة',
                    'Featured' => 'مميز',
                    'Active' => 'نشط',
                    'Total Stock' => 'إجمالي المخزون',
                    'Average Price' => 'متوسط السعر',
                ])
                ->resources([
                    ProductResource::class,
                    CategoryResource::class,
                ])
                ->widgets([
                    Stat::count('Products', 'products')->icon('shopping-bag')->color('primary'),
                    Stat::count('Categories', 'categories')->icon('tag')->color('info'),
                    Stat::sum('Total Stock', 'products', 'stock')->icon('cube')->color('success'),
                    Stat::avg('Average Price', 'products', 'price')->prefix('$')->icon('currency-dollar')->color('warning'),
                ])
        );
    }
}
