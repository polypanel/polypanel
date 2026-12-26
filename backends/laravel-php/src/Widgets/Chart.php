<?php

declare(strict_types=1);

namespace PolyPanel\Widgets;

use Closure;
use Illuminate\Support\Facades\DB;

/**
 * Dashboard chart widget: bar, line, pie, doughnut, radar, and polar area charts
 * backed by database aggregations or custom datasets.
 */
class Chart extends Widget
{
    private string $chartType;

    private string $heading;

    private ?string $table;

    private ?string $description = null;

    private string $color = 'primary';

    private string $span = 'half';

    private ?string $period = null;

    private ?string $groupBy = null;

    private string $aggregate = 'count';

    private ?string $aggregateColumn = null;

    /** @var array<string, string> */
    private array $labelMap = [];

    /** @var Closure(): array{labels: array<int, string>, data: array<int, int|float>}|null */
    private ?Closure $customData = null;

    private function __construct(string $chartType, string $heading, ?string $table = null)
    {
        $this->chartType = $chartType;
        $this->heading = $heading;
        $this->table = $table;
    }

    public static function bar(string $heading, ?string $table = null): static
    {
        return new static('bar', $heading, $table);
    }

    public static function line(string $heading, ?string $table = null): static
    {
        return new static('line', $heading, $table);
    }

    public static function pie(string $heading, ?string $table = null): static
    {
        return new static('pie', $heading, $table);
    }

    public static function doughnut(string $heading, ?string $table = null): static
    {
        return new static('doughnut', $heading, $table);
    }

    public static function radar(string $heading, ?string $table = null): static
    {
        return new static('radar', $heading, $table);
    }

    public static function polarArea(string $heading, ?string $table = null): static
    {
        return new static('polar_area', $heading, $table);
    }

    public function description(string $description): static
    {
        $this->description = $description;

        return $this;
    }

    public function color(string $color): static
    {
        $this->color = $color;

        return $this;
    }

    public function span(string $span): static
    {
        $this->span = $span === 'full' ? 'full' : 'half';

        return $this;
    }

    public function columnSpanFull(): static
    {
        $this->span = 'full';

        return $this;
    }

    public function groupBy(string $column): static
    {
        $this->groupBy = $column;

        return $this;
    }

    /**
     * @param  array<string, string>  $labels
     */
    public function labels(array $labels): static
    {
        $this->labelMap = $labels;

        return $this;
    }

    public function sum(string $column): static
    {
        $this->aggregate = 'sum';
        $this->aggregateColumn = $column;

        return $this;
    }

    public function avg(string $column): static
    {
        $this->aggregate = 'avg';
        $this->aggregateColumn = $column;

        return $this;
    }

    /**
     * @param  array<int, string>  $labels
     * @param  array<int, int|float>  $values
     */
    public function dataset(array $labels, array $values): static
    {
        $this->customData = static fn (): array => [
            'labels' => array_values($labels),
            'data' => array_values($values),
        ];

        return $this;
    }

    /**
     * @param  Closure(): array{labels: array<int, string>, data: array<int, int|float>}  $resolver
     */
    public function using(Closure $resolver): static
    {
        $this->customData = $resolver;

        return $this;
    }

    public function resolve(int $id): array
    {
        [$labels, $data] = $this->computeSeries();

        return [
            'id' => $id,
            'type' => 'chart',
            'chartType' => $this->chartType,
            'heading' => $this->heading,
            'description' => $this->description,
            'color' => $this->color,
            'span' => $this->span,
            'period' => $this->period,
            'labels' => $labels,
            'data' => $data,
            'polling' => $this->polling,
        ];
    }

    /**
     * @return array{0: array<int, string>, 1: array<int, int|float>}
     */
    private function computeSeries(): array
    {
        if ($this->customData !== null) {
            $result = ($this->customData)();

            return [
                array_values($result['labels'] ?? []),
                array_values($result['data'] ?? []),
            ];
        }

        if ($this->table === null || $this->groupBy === null) {
            return [[], []];
        }

        $groupCol = $this->groupBy;
        $aggExpr = match ($this->aggregate) {
            'sum' => DB::raw("COALESCE(SUM({$this->aggregateColumn}), 0) as agg_value"),
            'avg' => DB::raw("COALESCE(AVG({$this->aggregateColumn}), 0) as agg_value"),
            default => DB::raw('COUNT(*) as agg_value'),
        };

        $rows = self::rows($this->table)
            ->select([$groupCol, $aggExpr])
            ->groupBy($groupCol)
            ->orderBy($groupCol)
            ->get();

        $labels = [];
        $values = [];
        foreach ($rows as $row) {
            $rawKey = (string) ($row->{$groupCol} ?? '');
            $labels[] = $this->labelMap[$rawKey] ?? $rawKey;
            $val = $row->agg_value;
            $values[] = $this->aggregate === 'count' ? (int) $val : round((float) $val, 2);
        }

        return [$labels, $values];
    }
}
