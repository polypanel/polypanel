<?php

declare(strict_types=1);

namespace PolyPanel;

use Closure;
use Illuminate\Contracts\Auth\Authenticatable;
use Illuminate\Http\Request;
use PolyPanel\Widgets\Widget;

/**
 * Configures an admin panel: its URL prefix, branding, resources, widgets,
 * localization, authentication, and authorization.
 */
class Panel
{
    private string $id;

    private string $path = '/admin';

    private string $brandName = 'PolyPanel';

    private ?string $brandLogo = null;

    private ?string $darkBrandLogo = null;

    private string $brandLogoHeight = '1.5rem';

    private ?string $favicon = null;

    private string $primaryColor = 'amber';

    private bool $sidebarCollapsible = false;

    private bool $topNavigation = false;

    private bool $unsavedChangesAlerts = false;

    private bool $useCompiledSchemas = false;

    private bool $dynamicModules = false;

    private bool $builder = false;

    private bool $authenticated = false;

    private bool $login = false;

    private bool $registration = false;

    /** @var array<int, string> */
    private array $middleware = ['web'];

    /** @var array<int, string> */
    private array $authMiddleware = ['auth'];

    private ?Closure $canAccess = null;

    private ?\PolyPanel\Tenancy\Tenancy $tenancy = null;

    /** @var (Closure(mixed): array<int, string>)|null */
    private ?Closure $roleResolver = null;

    /** @var array<string, Resource> */
    private array $resources = [];

    /** @var array<int, Widget> */
    private array $widgets = [];

    private string $locale = 'en';

    /** @var array<int, string> */
    private array $locales = ['en'];

    /** @var array<string, array<string, string>> */
    private array $translations = [];

    private const RTL_LOCALES = ['ar', 'he', 'fa', 'ur'];

    private const LOCALE_LABELS = [
        'en' => 'English',
        'ar' => 'العربية',
        'fr' => 'Français',
        'es' => 'Español',
        'de' => 'Deutsch',
    ];

    public function __construct(string $id = 'admin')
    {
        $this->id = $id;
    }

    public static function make(string $id = 'admin'): static
    {
        return new static($id);
    }

    public function id(): string
    {
        return $this->id;
    }

    public function path(string $path): static
    {
        $this->path = '/'.trim($path, '/');

        return $this;
    }

    public function getPath(): string
    {
        return $this->path;
    }

    public function brandName(string $name): static
    {
        $this->brandName = $name;

        return $this;
    }

    public function brandLogo(?string $url, ?string $darkUrl = null, string $height = '1.5rem'): static
    {
        $this->brandLogo = $url;
        $this->darkBrandLogo = $darkUrl;
        $this->brandLogoHeight = $height;

        return $this;
    }

    public function favicon(?string $url): static
    {
        $this->favicon = $url;

        return $this;
    }

    public function primaryColor(string $color): static
    {
        $this->primaryColor = $color;

        return $this;
    }

    public function sidebarCollapsible(bool $collapsible = true): static
    {
        $this->sidebarCollapsible = $collapsible;

        return $this;
    }

    public function topNavigation(bool $top = true): static
    {
        $this->topNavigation = $top;

        return $this;
    }

    public function unsavedChangesAlerts(bool $enabled = true): static
    {
        $this->unsavedChangesAlerts = $enabled;

        return $this;
    }

    public function useCompiledSchemas(bool $enabled = true): static
    {
        $this->useCompiledSchemas = $enabled;

        return $this;
    }

    public function usesCompiledSchemas(): bool
    {
        return $this->useCompiledSchemas;
    }

    public function dynamicModules(bool $enabled = true): static
    {
        $this->dynamicModules = $enabled;

        return $this;
    }

    public function hasDynamicModules(): bool
    {
        return $this->dynamicModules;
    }

    public function builder(bool $enabled = true): static
    {
        $this->builder = $enabled;
        if ($enabled) {
            $this->dynamicModules = true;
        }

        return $this;
    }

    public function hasBuilder(): bool
    {
        return $this->builder;
    }

    public function tenant(\PolyPanel\Tenancy\Tenancy $tenancy): static
    {
        $this->tenancy = $tenancy;

        return $this;
    }

    public function getTenancy(): ?\PolyPanel\Tenancy\Tenancy
    {
        return $this->tenancy;
    }

    /**
     * Customize how a user's RBAC roles are resolved for field-level permissions.
     *
     * @param  Closure(mixed): array<int, string>  $resolver
     */
    public function resolveRolesUsing(Closure $resolver): static
    {
        $this->roleResolver = $resolver;

        return $this;
    }

    /**
     * Resolve RBAC role identifiers for `$user`.
     *
     * @return array<int, string>
     */
    public function rolesFor(mixed $user): array
    {
        if ($this->roleResolver !== null) {
            return array_values(array_filter(array_map('strval', ($this->roleResolver)($user))));
        }

        if ($user === null) {
            return [];
        }

        $roles = [];
        if (isset($user->roles)) {
            $raw = $user->roles;
            if ($raw instanceof \Illuminate\Support\Collection) {
                $raw = $raw->all();
            }
            if (is_array($raw)) {
                foreach ($raw as $item) {
                    if (is_string($item) && trim($item) !== '') {
                        $roles[] = trim($item);
                    } elseif (is_object($item) && isset($item->name)) {
                        $roles[] = (string) $item->name;
                    }
                }
            }
        }
        if (isset($user->role) && is_string($user->role) && trim($user->role) !== '') {
            $roles[] = trim($user->role);
        }

        return array_values(array_unique($roles));
    }

    public function authenticated(bool $required = true): static
    {
        $this->authenticated = $required;

        return $this;
    }

    public function requiresAuthentication(): bool
    {
        return $this->authenticated;
    }

    public function login(bool $enabled = true): static
    {
        $this->login = $enabled;
        if ($enabled) {
            $this->authenticated = true;
        }

        return $this;
    }

    public function hasLogin(): bool
    {
        return $this->login;
    }

    public function registration(bool $enabled = true): static
    {
        $this->registration = $enabled;

        return $this;
    }

    public function hasRegistration(): bool
    {
        return $this->registration;
    }

    /**
     * @param  array<int, string>  $middleware
     */
    public function middleware(array $middleware): static
    {
        $this->middleware = $middleware;

        return $this;
    }

    /**
     * @return array<int, string>
     */
    public function getMiddleware(): array
    {
        return $this->middleware;
    }

    /**
     * @param  array<int, string>  $middleware
     */
    public function authMiddleware(array $middleware): static
    {
        $this->authMiddleware = $middleware;

        return $this;
    }

    /**
     * @return array<int, string>
     */
    public function getAuthMiddleware(): array
    {
        return $this->authMiddleware;
    }

    /**
     * @param  Closure(?Authenticatable): bool  $callback
     */
    public function canAccess(Closure $callback): static
    {
        $this->canAccess = $callback;

        return $this;
    }

    public function allowsAccess(?Authenticatable $user): bool
    {
        if ($this->canAccess === null) {
            return true;
        }

        return (bool) ($this->canAccess)($user);
    }

    /**
     * @param  Resource|class-string<Resource>  $resource
     */
    public function resource(Resource|string $resource): static
    {
        $instance = is_string($resource) ? new $resource() : $resource;
        $this->resources[$instance->slug()] = $instance;

        return $this;
    }

    /**
     * @param  array<int, Resource|class-string<Resource>>  $resources
     */
    public function resources(array $resources): static
    {
        foreach ($resources as $resource) {
            $this->resource($resource);
        }

        return $this;
    }

    /**
     * @return array<string, Resource>
     */
    public function getResources(): array
    {
        return $this->resources;
    }

    public function findResource(string $slug): ?Resource
    {
        return $this->resources[$slug] ?? null;
    }

    public function widget(Widget $widget): static
    {
        $this->widgets[] = $widget;

        return $this;
    }

    /**
     * @param  array<int, Widget>  $widgets
     */
    public function widgets(array $widgets): static
    {
        foreach ($widgets as $widget) {
            $this->widget($widget);
        }

        return $this;
    }

    /**
     * @return array<int, Widget>
     */
    public function getWidgets(): array
    {
        return $this->widgets;
    }

    public function locale(string $locale): static
    {
        $this->locale = $locale;
        if (! in_array($locale, $this->locales, true)) {
            $this->locales[] = $locale;
        }

        return $this;
    }

    /**
     * @param  array<int, string>  $locales
     */
    public function locales(array $locales): static
    {
        $this->locales = array_values(array_unique($locales));

        return $this;
    }

    /**
     * @return array<int, string>
     */
    public function getLocales(): array
    {
        return $this->locales;
    }

    /**
     * @param  array<string, string>  $translations
     */
    public function translations(string $locale, array $translations): static
    {
        $this->translations[$locale] = array_merge($this->translations[$locale] ?? [], $translations);

        return $this;
    }

    public function resolveLocale(Request $request): string
    {
        $sessionLocale = $request->hasSession()
            ? $request->session()->get("polypanel.{$this->id}.locale")
            : null;

        if (is_string($sessionLocale) && in_array($sessionLocale, $this->locales, true)) {
            return $sessionLocale;
        }

        return $this->locale;
    }

    public function baseUrl(string ...$segments): string
    {
        $base = rtrim($this->path, '/');
        $trimmed = array_values(array_filter(
            array_map(static fn (string $segment): string => trim($segment, '/'), $segments),
            static fn (string $segment): bool => $segment !== ''
        ));

        if ($trimmed === []) {
            return $base === '' ? '/' : $base;
        }

        return $base.'/'.implode('/', $trimmed);
    }

    public function url(string ...$segments): string
    {
        $prefix = [];
        if ($this->tenancy !== null && function_exists('app') && app()->bound(\PolyPanel\Tenancy\TenantContext::class)) {
            /** @var \PolyPanel\Tenancy\TenantContext $ctx */
            $ctx = app(\PolyPanel\Tenancy\TenantContext::class);
            if ($ctx->active() && $ctx->slug() !== null) {
                $prefix[] = $ctx->slug();
            }
        }

        return $this->baseUrl(...$prefix, ...$segments);
    }

    /**
     * Serializes the panel into the `PanelProps` contract expected by `@polypanel/react`.
     *
     * @return array<string, mixed>
     */
    public function toProps(Request $request, ?string $activeResource = null): array
    {
        $user = $request->user();
        $locale = $this->resolveLocale($request);
        $direction = in_array($locale, self::RTL_LOCALES, true) ? 'rtl' : 'ltr';

        $navigation = [];
        foreach ($this->resources as $resource) {
            if (! $resource->canViewAny($user)) {
                continue;
            }

            $navigation[] = [
                'label' => $resource->pluralLabel(),
                'icon' => $resource->navigationIcon(),
                'group' => $resource->navigationGroup(),
                'url' => $this->url($resource->slug()),
                'active' => $activeResource === $resource->slug(),
                'external' => false,
                'badge' => $resource->navigationBadge(),
            ];
        }

        if ($this->dynamicModules && function_exists('app') && app()->bound(\PolyPanel\Engine\Dynamic\DynamicModuleResolver::class)) {
            /** @var \PolyPanel\Engine\Dynamic\DynamicModuleResolver $resolver */
            $resolver = app(\PolyPanel\Engine\Dynamic\DynamicModuleResolver::class);
            foreach ($resolver->forPanel($this) as $schema) {
                $slug = \PolyPanel\Engine\Dynamic\DynamicModuleResolver::slugFor($schema);
                $res = is_array($schema->schema['resource'] ?? null) ? $schema->schema['resource'] : [];
                $navigation[] = [
                    'label' => (string) ($res['pluralLabel'] ?? \PolyPanel\Support\Str::headline($slug)),
                    'icon' => (string) ($res['navigationIcon'] ?? 'squares-2x2'),
                    'group' => isset($res['navigationGroup']) ? (string) $res['navigationGroup'] : null,
                    'url' => $this->url($slug),
                    'active' => $activeResource === $slug,
                    'external' => false,
                    'badge' => null,
                ];
            }
        }

        if ($this->builder) {
            $navigation[] = [
                'label' => $locale === 'ar' ? 'منشئ الوحدات' : 'Module Builder',
                'icon' => 'wrench-screwdriver',
                'group' => $locale === 'ar' ? 'الاستوديو' : 'Studio',
                'url' => $this->url('builder'),
                'active' => $activeResource === '__builder',
                'external' => false,
                'badge' => null,
            ];
        }

        $account = null;
        if ($user !== null) {
            $account = [
                'name' => $user->name ?? null,
                'email' => $user->email ?? null,
                'profileUrl' => $this->baseUrl('profile'),
                'logoutUrl' => $this->baseUrl('logout'),
                'items' => [],
            ];
        }

        $hasSearch = false;
        foreach ($this->resources as $resource) {
            if ($resource->canViewAny($user) && $resource->globallySearchableAttributes() !== []) {
                $hasSearch = true;
                break;
            }
        }

        $tenantProps = null;
        if ($this->tenancy !== null && function_exists('app') && app()->bound(\PolyPanel\Tenancy\TenantContext::class)) {
            /** @var \PolyPanel\Tenancy\TenantContext $ctx */
            $ctx = app(\PolyPanel\Tenancy\TenantContext::class);
            if ($ctx->active()) {
                $userTenants = $this->tenancy->tenantsOf($user);
                $tenantProps = [
                    'label' => $this->tenancy->getLabel(),
                    'name' => (string) $ctx->name(),
                    'url' => $this->url(),
                    'mode' => $this->tenancy->mode()->value,
                    'tenants' => array_map(
                        fn (object $item): array => [
                            'name' => $this->tenancy->titleOf($item),
                            'url' => $this->baseUrl($this->tenancy->slugOf($item)),
                            'current' => $this->tenancy->slugOf($item) === $ctx->slug(),
                        ],
                        $userTenants,
                    ),
                ];
            }
        }

        $dashboardUrl = $this->url();
        $props = [
            'id' => $this->id,
            'brandName' => $this->brandName,
            'primaryColor' => $this->primaryColor,
            'layout' => [
                'sidebarCollapsible' => $this->sidebarCollapsible,
                'topNavigation' => $this->topNavigation,
                'unsavedChangesAlerts' => $this->unsavedChangesAlerts,
            ],
            'dashboardUrl' => $dashboardUrl,
            'dashboardActive' => $activeResource === null && '/'.trim($request->path(), '/') === $dashboardUrl,
            'navigation' => $navigation,
            'subNavigation' => null,
            'searchUrl' => $hasSearch ? $this->url('search') : null,
            'account' => $account,
            'notifications' => null,
            'tenant' => $tenantProps,
            'language' => [
                'locale' => $locale,
                'direction' => $direction,
                'locales' => array_map(
                    static fn (string $code): array => [
                        'code' => $code,
                        'label' => self::LOCALE_LABELS[$code] ?? strtoupper($code),
                    ],
                    $this->locales
                ),
                'localeUrl' => $this->baseUrl('locale'),
                'translations' => $this->translations[$locale] ?? [],
            ],
        ];

        if ($this->brandLogo !== null || $this->darkBrandLogo !== null || $this->favicon !== null) {
            $props['brand'] = [
                'logo' => $this->brandLogo,
                'darkLogo' => $this->darkBrandLogo,
                'logoHeight' => $this->brandLogoHeight,
                'favicon' => $this->favicon,
            ];
        }

        return $props;
    }

    /**
     * Serializes minimal panel branding and language props for guest auth pages (`Login`, `Register`).
     *
     * @return array<string, mixed>
     */
    public function toGuestProps(Request $request): array
    {
        $locale = $this->resolveLocale($request);
        $direction = in_array($locale, self::RTL_LOCALES, true) ? 'rtl' : 'ltr';

        $props = [
            'id' => $this->id,
            'brandName' => $this->brandName,
            'primaryColor' => $this->primaryColor,
            'language' => [
                'locale' => $locale,
                'direction' => $direction,
                'locales' => array_map(
                    static fn (string $code): array => [
                        'code' => $code,
                        'label' => self::LOCALE_LABELS[$code] ?? strtoupper($code),
                    ],
                    $this->locales
                ),
                'localeUrl' => $this->url('locale'),
                'translations' => $this->translations[$locale] ?? [],
            ],
        ];

        if ($this->brandLogo !== null || $this->darkBrandLogo !== null || $this->favicon !== null) {
            $props['brand'] = [
                'logo' => $this->brandLogo,
                'darkLogo' => $this->darkBrandLogo,
                'logoHeight' => $this->brandLogoHeight,
                'favicon' => $this->favicon,
            ];
        }

        return $props;
    }
}
