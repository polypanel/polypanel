<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Fixtures;

use Illuminate\Contracts\Auth\Authenticatable;
use Illuminate\Database\Eloquent\Model;
use PolyPanel\Forms\Form;
use PolyPanel\Forms\Section;
use PolyPanel\Forms\Select;
use PolyPanel\Forms\Textarea;
use PolyPanel\Forms\TextInput;
use PolyPanel\Forms\Toggle;
use PolyPanel\Resource;
use PolyPanel\Tables\IconColumn;
use PolyPanel\Tables\SelectColumn;
use PolyPanel\Tables\SelectFilter;
use PolyPanel\Tables\Table;
use PolyPanel\Tables\TernaryFilter;
use PolyPanel\Tables\TextColumn;
use PolyPanel\Tables\ToggleColumn;

class ProductResource extends Resource
{
    public static bool $allowDelete = true;

    public static bool $allowCreate = true;

    public function model(): string
    {
        return Product::class;
    }

    public function navigationIcon(): string
    {
        return 'shopping-bag';
    }

    public function recordTitleAttribute(): ?string
    {
        return 'name';
    }

    public function form(Form $form): Form
    {
        return $form->columns(2)->schema([
            Section::make('Details')->columns(2)->schema([
                TextInput::make('name')->required()->maxLength(255),
                TextInput::make('sku')->label('SKU')->required()->unique(),
                Textarea::make('description')->columnSpanFull(),
                TextInput::make('price')->numeric()->required()->minValue(0)->prefix('$'),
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
                SelectColumn::make('status')->options(['draft' => 'Draft', 'published' => 'Published']),
                ToggleColumn::make('is_featured')->label('Featured'),
                IconColumn::make('is_featured')->label('Flag')->boolean(),
            ])
            ->filters([
                SelectFilter::make('status')->options(['draft' => 'Draft', 'published' => 'Published']),
                TernaryFilter::make('is_featured'),
            ])
            ->defaultSort('name');
    }

    public function canCreate(?Authenticatable $user): bool
    {
        return self::$allowCreate;
    }

    public function canDelete(?Authenticatable $user, Model $record): bool
    {
        return self::$allowDelete;
    }
}
