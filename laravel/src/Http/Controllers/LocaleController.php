<?php

declare(strict_types=1);

namespace PolyPanel\Http\Controllers;

use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use PolyPanel\PanelRegistry;

class LocaleController
{
    public function __construct(private readonly PanelRegistry $panels) {}

    public function update(Request $request, string $panelId): RedirectResponse
    {
        $panel = $this->panels->get($panelId);
        $locale = (string) $request->input('locale', '');

        if (in_array($locale, $panel->getLocales(), true) && $request->hasSession()) {
            $request->session()->put("polypanel.{$panel->id()}.locale", $locale);
        }

        return redirect()->back();
    }
}
