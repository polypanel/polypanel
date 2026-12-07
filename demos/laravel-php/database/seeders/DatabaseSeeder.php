<?php

declare(strict_types=1);

namespace Database\Seeders;

use App\Models\Category;
use App\Models\Product;
use Illuminate\Database\Seeder;

class DatabaseSeeder extends Seeder
{
    public function run(): void
    {
        $categories = [
            ['name' => 'Coffee Beans', 'slug' => 'coffee-beans', 'description' => 'Single-origin roasted beans', 'is_active' => true],
            ['name' => 'Brewing Gear', 'slug' => 'brewing-gear', 'description' => 'Pour-over drippers, grinders, and kettles', 'is_active' => true],
            ['name' => 'Merchandise', 'slug' => 'merchandise', 'description' => 'Mugs, tumblers, and tote bags', 'is_active' => false],
        ];

        foreach ($categories as $category) {
            Category::firstOrCreate(['slug' => $category['slug']], $category);
        }

        $products = [
            ['name' => 'Ethiopian Yirgacheffe', 'sku' => 'COF-ETH-01', 'description' => 'Floral notes with bright citrus acidity.', 'price' => 18.50, 'stock' => 42, 'status' => 'published', 'is_featured' => true],
            ['name' => 'Colombian Supremo', 'sku' => 'COF-COL-02', 'description' => 'Balanced caramel sweetness and nutty finish.', 'price' => 16.00, 'stock' => 65, 'status' => 'published', 'is_featured' => true],
            ['name' => 'V60 Ceramic Dripper', 'sku' => 'GEAR-V60-01', 'description' => 'Classic conical pour-over coffee maker.', 'price' => 28.00, 'stock' => 19, 'status' => 'published', 'is_featured' => false],
            ['name' => 'Gooseneck Kettle', 'sku' => 'GEAR-KET-02', 'description' => 'Precision pour temperature-controlled kettle.', 'price' => 79.99, 'stock' => 8, 'status' => 'draft', 'is_featured' => false],
            ['name' => 'Insulated Travel Mug', 'sku' => 'MERCH-MUG-01', 'description' => 'Keeps drinks hot for 8 hours.', 'price' => 24.00, 'stock' => 30, 'status' => 'published', 'is_featured' => false],
        ];

        foreach ($products as $product) {
            Product::firstOrCreate(['sku' => $product['sku']], $product);
        }
    }
}
