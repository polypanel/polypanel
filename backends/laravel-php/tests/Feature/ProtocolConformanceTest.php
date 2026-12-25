<?php

declare(strict_types=1);

namespace PolyPanel\Tests\Feature;

use PHPUnit\Framework\Attributes\DataProvider;
use PolyPanel\Engine\Compile\SchemaLinter;
use PolyPanel\Engine\Compile\SchemaLintException;
use PolyPanel\Tests\TestCase;

/**
 * Cross-language protocol conformance tests verifying that PHP's `SchemaLinter`
 * agrees with Rust and `@polypanel/core` on every shared fixture in `protocol/conformance/`.
 */
class ProtocolConformanceTest extends TestCase
{
    private static function conformanceDir(): string
    {
        $path = realpath(__DIR__.'/../../../../protocol/conformance');
        self::assertIsString($path, 'protocol/conformance directory should exist.');

        return $path;
    }

    /**
     * @return array<string, array{0: string}>
     */
    public static function validFixturesProvider(): array
    {
        return self::discoverFixtures('fixtures/valid');
    }

    /**
     * @return array<string, array{0: string}>
     */
    public static function invalidFixturesProvider(): array
    {
        return self::discoverFixtures('fixtures/invalid');
    }

    /**
     * @return array<string, array{0: string}>
     */
    private static function discoverFixtures(string $subDir): array
    {
        $dir = realpath(__DIR__.'/../../../../protocol/conformance/'.$subDir);
        if (! is_string($dir)) {
            return [];
        }

        $files = glob($dir.'/*.json') ?: [];
        sort($files);

        $cases = [];
        foreach ($files as $file) {
            $cases[basename($file)] = [$file];
        }

        return $cases;
    }

    public function test_protocol_json_schema_v1_is_valid_json(): void
    {
        $raw = file_get_contents(self::conformanceDir().'/schema.v1.json');
        $this->assertIsString($raw);

        $parsed = json_decode($raw, true, 512, JSON_THROW_ON_ERROR);
        $this->assertSame('PolyPanel Canonical Module Schema v1', $parsed['title']);
        $this->assertIsArray($parsed['$defs']['fieldKind']['enum']);
        $this->assertIsArray($parsed['$defs']['columnFormatType']['enum']);
    }

    #[DataProvider('validFixturesProvider')]
    public function test_valid_conformance_fixture_passes_schema_linter(string $filePath): void
    {
        $schema = json_decode((string) file_get_contents($filePath), true, 512, JSON_THROW_ON_ERROR);
        $key = pathinfo($filePath, PATHINFO_FILENAME);

        $linter = new SchemaLinter();
        $result = $linter->apply($key, $schema);

        $this->assertSame($schema, $result);
    }

    #[DataProvider('invalidFixturesProvider')]
    public function test_invalid_conformance_fixture_fails_schema_linter(string $filePath): void
    {
        $schema = json_decode((string) file_get_contents($filePath), true, 512, JSON_THROW_ON_ERROR);
        $key = pathinfo($filePath, PATHINFO_FILENAME);

        $linter = new SchemaLinter();

        $this->expectException(SchemaLintException::class);
        $linter->apply($key, $schema);
    }
}
