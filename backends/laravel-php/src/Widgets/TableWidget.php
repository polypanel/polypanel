<?php

declare(strict_types=1);

namespace PolyPanel\Widgets;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Support\Facades\DB;
use PolyPanel\Tables\Column;

/**
 * Dashboard table widget displaying a short list of recent/top records.
 */
class TableWidget extends Widget
{
    private string $heading;

    private string $table;

    /** @var array<int, Column> */
    private array $columns = [];

    private string $sortColumn = 'id';

    private string $sortDirection = 'desc';

    private int $limit = 5;

    private string $span = 'full';

    private string $url = '';

    private function __construct(string $heading, string $tableOrModel)
    {
        $this->heading = $heading;
        $this->table = is_subclass_of($tableOrModel, Model::class)
            ? (new $tableOrModel())->getTable()
            : $tableOrModel;
    }

    public static function make(string $heading, string $tableOrModel): static
    {
        return new static($heading, $tableOrModel);
    }

    /**
     * @param  array<int, Column>  $columns
     */
    public function columns(array $columns): static
    {
        $this->columns = $columns;

        return $this;
    }

    public function sort(string $column, bool $descending = false): static
    {
        $this->sortColumn = $column;
        $this->sortDirection = $descending ? 'desc' : 'asc';

        return $this;
    }

    public function limit(int $limit): static
    {
        $this->limit = max(1, $limit);

        return $this;
    }

    public function url(string $url): static
    {
        $this->url = $url;

        return $this;
    }

    public function span(string $span): static
    {
        $this->span = $span === 'half' ? 'half' : 'full';

        return $this;
    }

    public function resolve(int $id): array
    {
        $rows = DB::table($this->table)
            ->orderBy($this->sortColumn, $this->sortDirection)
            ->limit($this->limit)
            ->get()
            ->map(static fn (object $row): array => (array) $row)
            ->all();

        return [
            'id' => $id,
            'type' => 'table',
            'heading' => $this->heading,
            'span' => $this->span,
            'url' => $this->url,
            'columns' => array_map(static fn (Column $column): array => $column->toArray(), $this->columns),
            'records' => $rows,
            'polling' => $this->polling,
        ];
    }
}
