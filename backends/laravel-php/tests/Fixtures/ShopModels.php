<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Fixtures;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\BelongsTo;
use Illuminate\Database\Eloquent\Relations\BelongsToMany;
use Illuminate\Database\Eloquent\Relations\HasMany;
use Illuminate\Foundation\Auth\User as Authenticatable;

class Category extends Model
{
    protected $table = 'categories';

    protected $guarded = [];
}

class Tag extends Model
{
    protected $table = 'tags';

    protected $guarded = [];
}

class ProductNote extends Model
{
    protected $table = 'product_notes';

    protected $guarded = [];
}

class ShopProduct extends Model
{
    protected $table = 'shop_products';

    protected $guarded = [];

    protected $casts = [
        'tags_list' => 'array',
        'specs' => 'array',
        'blocks' => 'array',
        'metadata' => 'array',
        'flags' => 'array',
    ];

    public function category(): BelongsTo
    {
        return $this->belongsTo(Category::class);
    }

    public function notes(): HasMany
    {
        return $this->hasMany(ProductNote::class, 'shop_product_id');
    }

    public function tags(): BelongsToMany
    {
        return $this->belongsToMany(Tag::class, 'shop_product_tag', 'shop_product_id', 'tag_id');
    }
}

class TestUser extends Authenticatable
{
    protected $table = 'users';

    protected $guarded = [];

    protected $hidden = ['password'];
}
