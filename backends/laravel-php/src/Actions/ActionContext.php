<?php

declare(strict_types=1);

namespace PolyPanel\Actions;

use Illuminate\Contracts\Auth\Authenticatable;
use Illuminate\Database\Eloquent\Collection;
use Illuminate\Database\Eloquent\Model;

/**
 * Execution context passed to an `Action` callback.
 */
class ActionContext
{
    /**
     * @param  Collection<int, Model>  $records
     * @param  array<string, mixed>  $data
     */
    public function __construct(
        public readonly ?Model $record,
        public readonly Collection $records,
        public readonly array $data,
        public readonly ?Authenticatable $user,
        public readonly string $scope,
    ) {}

    public function get(string $key, mixed $default = null): mixed
    {
        return $this->data[$key] ?? $default;
    }
}
