<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Auth;
use Illuminate\Support\Facades\Hash;
use Illuminate\Validation\Rule;
use Illuminate\Validation\ValidationException;
use Inertia\Inertia;
use Inertia\Response;
use PolyPanel\Panel;
use PolyPanel\PanelRegistry;

/**
 * Built-in panel authentication (login, registration, logout) and profile management
 * rendered through `@polypanel/react`'s `Login`, `Register`, and `EditProfile` pages.
 */
class AuthController
{
    public function __construct(private readonly PanelRegistry $panels) {}

    public function showLogin(Request $request, string $panelId): Response|RedirectResponse
    {
        $panel = $this->panels->get($panelId);
        if ($request->user() !== null && $panel->allowsAccess($request->user())) {
            return redirect()->to($panel->url());
        }

        return Inertia::render('PolyPanel/Login', [
            'panel' => $panel->toGuestProps($request),
            'loginUrl' => $panel->url('login'),
            'registerUrl' => $panel->hasRegistration() ? $panel->url('register') : null,
            'passwordRequestUrl' => null,
        ]);
    }

    public function login(Request $request, string $panelId): RedirectResponse
    {
        $panel = $this->panels->get($panelId);
        $credentials = $request->validate([
            'email' => ['required', 'email'],
            'password' => ['required', 'string'],
        ]);

        $remember = (bool) $request->boolean('remember');

        if (! Auth::attempt($credentials, $remember)) {
            throw ValidationException::withMessages([
                'email' => 'These credentials do not match our records.',
            ]);
        }

        $user = Auth::user();
        if (! $panel->allowsAccess($user)) {
            Auth::logout();
            throw ValidationException::withMessages([
                'email' => 'You do not have access to this panel.',
            ]);
        }

        if ($request->hasSession()) {
            $request->session()->regenerate();
        }

        return redirect()->intended($panel->url());
    }

    public function showRegister(Request $request, string $panelId): Response|RedirectResponse
    {
        $panel = $this->panels->get($panelId);
        if (! $panel->hasRegistration()) {
            abort(404);
        }
        if ($request->user() !== null) {
            return redirect()->to($panel->url());
        }

        return Inertia::render('PolyPanel/Register', [
            'panel' => $panel->toGuestProps($request),
            'registerUrl' => $panel->url('register'),
            'loginUrl' => $panel->url('login'),
        ]);
    }

    public function register(Request $request, string $panelId): RedirectResponse
    {
        $panel = $this->panels->get($panelId);
        if (! $panel->hasRegistration()) {
            abort(404);
        }

        /** @var class-string<Model> $userModel */
        $userModel = (string) config('auth.providers.users.model', 'App\\Models\\User');
        $userTable = (new $userModel())->getTable();

        $validated = $request->validate([
            'name' => ['required', 'string', 'max:255'],
            'email' => ['required', 'email', 'max:255', Rule::unique($userTable, 'email')],
            'password' => ['required', 'string', 'min:8', 'confirmed'],
        ]);

        /** @var Model $user */
        $user = new $userModel();
        $user->forceFill([
            'name' => $validated['name'],
            'email' => $validated['email'],
            'password' => Hash::make($validated['password']),
        ]);
        $user->save();

        Auth::login($user);
        if ($request->hasSession()) {
            $request->session()->regenerate();
        }

        return redirect()->to($panel->url());
    }

    public function logout(Request $request): RedirectResponse
    {
        /** @var Panel $panel */
        $panel = $request->attributes->get('polypanel.panel');

        Auth::logout();
        if ($request->hasSession()) {
            $request->session()->invalidate();
            $request->session()->regenerateToken();
        }

        return redirect()->to($panel->hasLogin() ? $panel->url('login') : '/');
    }

    public function showProfile(Request $request): Response
    {
        /** @var Panel $panel */
        $panel = $request->attributes->get('polypanel.panel');
        $user = $request->user();

        return Inertia::render('PolyPanel/EditProfile', [
            'panel' => $panel->toProps($request),
            'profile' => [
                'name' => $user?->name ?? null,
                'email' => $user?->email ?? null,
            ],
            'profileUrl' => $panel->url('profile'),
            'mfa' => null,
            'emailMfa' => null,
        ]);
    }

    public function updateProfile(Request $request): RedirectResponse
    {
        /** @var Panel $panel */
        $panel = $request->attributes->get('polypanel.panel');
        /** @var Model|null $user */
        $user = $request->user();
        if ($user === null) {
            abort(403);
        }

        $validated = $request->validate([
            'name' => ['required', 'string', 'max:255'],
            'email' => ['required', 'email', 'max:255', Rule::unique($user->getTable(), 'email')->ignore($user->getKey(), $user->getKeyName())],
            'current_password' => ['nullable', 'string'],
            'password' => ['nullable', 'string', 'min:8', 'confirmed'],
        ]);

        $updates = [
            'name' => $validated['name'],
            'email' => $validated['email'],
        ];

        if (! empty($validated['password'])) {
            $current = (string) ($validated['current_password'] ?? '');
            if (! Hash::check($current, (string) $user->getAttribute('password'))) {
                throw ValidationException::withMessages([
                    'current_password' => 'The current password is incorrect.',
                ]);
            }
            $updates['password'] = Hash::make($validated['password']);
        }

        $user->forceFill($updates);
        $user->save();

        if ($request->hasSession()) {
            $request->session()->flash('polypanel', [
                'type' => 'success',
                'message' => 'Profile saved.',
            ]);
        }

        return redirect()->to($panel->url('profile'));
    }
}
