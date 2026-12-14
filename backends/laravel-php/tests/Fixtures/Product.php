<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Fixtures;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\SoftDeletes;

class Product extends Model
{
    use SoftDeletes;

    protected $table = 'products';

    protected $guarded = [];

    protected $casts = [
        'price' => 'float',
        'is_featured' => 'boolean',
    ];
}
