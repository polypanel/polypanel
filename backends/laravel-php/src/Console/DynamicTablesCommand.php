<?php

declare(strict_types=1);

namespace PolyPanel\Console;

use Illuminate\Console\Command;
use Illuminate\Support\Facades\File;

/**
 * Generates the migration for `dynamic_records` and `dynamic_record_indexes`.
 */
class DynamicTablesCommand extends Command
{
    protected $signature = 'polypanel:dynamic-tables {--force : Overwrite existing migration if found}';

    protected $description = 'Create migrations for dynamic_records and dynamic_record_indexes';

    public function handle(): int
    {
        $migrationsDir = database_path('migrations');
        File::ensureDirectoryExists($migrationsDir);

        $existing = File::glob("{$migrationsDir}/*_create_polypanel_dynamic_tables.php");
        if ($existing !== [] && ! $this->option('force')) {
            $this->warn("Migration already exists: {$existing[0]}");

            return self::SUCCESS;
        }

        $filename = date('Y_m_d_His').'_create_polypanel_dynamic_tables.php';
        $path = "{$migrationsDir}/{$filename}";

        $stub = <<<'PHP'
<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration
{
    public function up(): void
    {
        Schema::create('dynamic_records', function (Blueprint $table): void {
            $table->id();
            $table->string('schema_key')->index();
            $table->unsignedInteger('schema_version')->default(1);
            $table->string('tenant_id')->nullable()->index();
            $table->string('context')->nullable()->index();
            $table->json('payload');
            $table->json('meta')->nullable();
            $table->softDeletes();
            $table->timestamps();

            $table->index(['schema_key', 'tenant_id']);
        });

        Schema::create('dynamic_record_indexes', function (Blueprint $table): void {
            $table->id();
            $table->unsignedBigInteger('record_id')->index();
            $table->string('schema_key')->index();
            $table->string('field_path')->index();
            $table->string('val_string')->nullable()->index();
            $table->double('val_number')->nullable()->index();
            $table->string('val_date', 64)->nullable()->index();

            $table->index(['schema_key', 'field_path']);
        });

        Schema::create('dynamic_record_revisions', function (Blueprint $table): void {
            $table->id();
            $table->unsignedBigInteger('record_id')->index();
            $table->string('schema_key')->index();
            $table->unsignedInteger('schema_version')->default(1);
            $table->string('tenant_id')->nullable()->index();
            $table->string('action', 64)->index();
            $table->string('actor_id')->nullable()->index();
            $table->string('actor_name')->nullable();
            $table->json('before_payload')->nullable();
            $table->json('after_payload')->nullable();
            $table->json('changed_fields');
            $table->timestamp('created_at')->nullable();

            $table->index(['schema_key', 'record_id']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('dynamic_record_revisions');
        Schema::dropIfExists('dynamic_record_indexes');
        Schema::dropIfExists('dynamic_records');
    }
};
PHP;

        File::put($path, $stub."\n");
        $this->info("Created migration: {$path}");
        $this->line('Run `php artisan migrate` to create the dynamic tables.');

        return self::SUCCESS;
    }
}
