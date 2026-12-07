<?php

declare(strict_types=1);

namespace App\PolyPanel\Resources;

use App\Models\Product;
use PolyPanel\Forms\Form;
use PolyPanel\Forms\Section;
use PolyPanel\Forms\Select;
use PolyPanel\Forms\Textarea;
use PolyPanel\Forms\TextInput;
use PolyPanel\Forms\Toggle;
use PolyPanel\Resource;
use PolyPanel\Tables\SelectColumn;
use PolyPanel\Tables\SelectFilter;
use PolyPanel\Tables\Table;
use PolyPanel\Tables\TernaryFilter;
use PolyPanel\Tables\TextColumn;
use PolyPanel\Tables\ToggleColumn;

class ProductResource extends Resource
{
    public function model(): string
    {
        return Product::class;
    }

    public function navigationIcon(): string
    {
        return 'shopping-bag';
    }

    public function navigationGroup(): ?string
    {
        return 'Catalog';
    }

    public function recordTitleAttribute(): ?string
    {
        return 'name';
    }

    public function form(Form $form): Form
    {
        return $form->columns(2)->schema([
            Section::make('Product Information')->columns(2)->schema([
                TextInput::make('name')->required()->maxLength(255),
                TextInput::make('sku')->label('SKU')->required()->unique()->maxLength(64),
                Textarea::make('description')->rows(4)->columnSpanFull(),
            ]),
            Section::make('Pricing & Status')->columns(2)->schema([
                TextInput::make('price')->numeric()->required()->minValue(0)->step(0.01)->prefix('$'),
                TextInput::make('stock')->numeric()->required()->minValue(0)->default(0),
                Select::make('status')
                    ->options(['draft' => 'Draft', 'published' => 'Published'])
                    ->required()
                    ->default('draft'),
                Toggle::make('is_featured')->label('Featured'),
            ]),
        ]);
    }

    public function table(Table $table): Table
    {
        return $table
            ->columns([
                TextColumn::make('name')->searchable()->sortable()->description('sku'),
                TextColumn::make('price')->money('USD')->sortable(),
                TextColumn::make('stock')->numeric()->sortable(),
                SelectColumn::make('status')->options(['draft' => 'Draft', 'published' => 'Published']),
                ToggleColumn::make('is_featured')->label('Featured'),
            ])
            ->filters([
                SelectFilter::make('status')->options(['draft' => 'Draft', 'published' => 'Published']),
                TernaryFilter::make('is_featured')->label('Featured'),
            ])
            ->defaultSort('name');
    }
}
