<?php

declare(strict_types=1);

namespace App\PolyPanel\Resources;

use App\Models\Category;
use PolyPanel\Forms\Form;
use PolyPanel\Forms\Textarea;
use PolyPanel\Forms\TextInput;
use PolyPanel\Forms\Toggle;
use PolyPanel\Resource;
use PolyPanel\Tables\Table;
use PolyPanel\Tables\TernaryFilter;
use PolyPanel\Tables\TextColumn;
use PolyPanel\Tables\ToggleColumn;

class CategoryResource extends Resource
{
    public function model(): string
    {
        return Category::class;
    }

    public function navigationIcon(): string
    {
        return 'tag';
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
            TextInput::make('name')->required()->maxLength(255),
            TextInput::make('slug')->required()->unique()->maxLength(255),
            Textarea::make('description')->columnSpanFull(),
            Toggle::make('is_active')->label('Active')->default(true),
        ]);
    }

    public function table(Table $table): Table
    {
        return $table
            ->columns([
                TextColumn::make('name')->searchable()->sortable()->description('slug'),
                ToggleColumn::make('is_active')->label('Active'),
                TextColumn::make('created_at')->label('Created')->since()->sortable(),
            ])
            ->filters([
                TernaryFilter::make('is_active')->label('Active'),
            ])
            ->defaultSort('name');
    }
}
