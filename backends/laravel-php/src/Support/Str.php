<?php

declare(strict_types=1);

namespace PolyPanel\Support;

use Illuminate\Support\Str as LaravelStr;

/**
 * String helpers for deriving labels and slugs from table and column names.
 */
final class Str
{
    public static function headline(string $value): string
    {
        return LaravelStr::headline(str_replace('.', ' ', $value));
    }

    public static function slug(string $value): string
    {
        return LaravelStr::slug($value);
    }

    public static function singular(string $value): string
    {
        return LaravelStr::singular($value);
    }
}
