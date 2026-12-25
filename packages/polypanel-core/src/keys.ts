export type Binding = {
    key: string;
    mod: boolean;
    ctrl: boolean;
    meta: boolean;
    alt: boolean;
    shift: boolean;
};

export type KeyboardEventLike = {
    key: string;
    code: string;
    ctrlKey: boolean;
    metaKey: boolean;
    altKey: boolean;
    shiftKey: boolean;
};

export function isMac(): boolean {
    return typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
}

export function parseBinding(binding: string): Binding {
    const parts = binding.toLowerCase().split('+');
    const key = parts.pop() ?? '';
    return {
        key: key === 'esc' ? 'escape' : key,
        mod: parts.includes('mod'),
        ctrl: parts.includes('ctrl'),
        meta: parts.includes('meta') || parts.includes('cmd'),
        alt: parts.includes('alt') || parts.includes('option'),
        shift: parts.includes('shift'),
    };
}

/** Whether `event` presses `binding`. */
export function matchesBinding(event: KeyboardEventLike, binding: string, mac = isMac()): boolean {
    const wanted = parseBinding(binding);
    const ctrl = wanted.ctrl || (wanted.mod && !mac);
    const meta = wanted.meta || (wanted.mod && mac);
    // `event.code` keeps the shortcut on the same key on other keyboard layouts, such as Arabic.
    const code = event.code.startsWith('Key')
        ? event.code.slice(3).toLowerCase()
        : event.code.startsWith('Digit')
          ? event.code.slice(5)
          : null;
    const key = event.key.toLowerCase();
    const pressed = key === wanted.key || code === wanted.key;
    return pressed && event.ctrlKey === ctrl && event.metaKey === meta && event.altKey === wanted.alt && event.shiftKey === wanted.shift;
}

/** Whether a shortcut can fire while the user types in a field: those with Ctrl, ⌘, or Alt, and Escape. */
export function worksWhileTyping(binding: string): boolean {
    const wanted = parseBinding(binding);
    return wanted.mod || wanted.ctrl || wanted.meta || wanted.alt || wanted.key === 'escape';
}

const names: Record<string, string> = {
    escape: 'Esc',
    enter: 'Enter',
    arrowup: '↑',
    arrowdown: '↓',
    arrowleft: '←',
    arrowright: '→',
    space: 'Space',
};

/** `mod+shift+p` → `⌘⇧P` on a Mac, `Ctrl+Shift+P` elsewhere. */
export function formatBindingForPlatform(binding: string, mac: boolean): string {
    const wanted = parseBinding(binding);
    const key = names[wanted.key] ?? wanted.key.toUpperCase();
    const parts: string[] = [];
    if (wanted.ctrl || (wanted.mod && !mac)) parts.push(mac ? '⌃' : 'Ctrl');
    if (wanted.alt) parts.push(mac ? '⌥' : 'Alt');
    if (wanted.shift) parts.push(mac ? '⇧' : 'Shift');
    if (wanted.meta || (wanted.mod && mac)) parts.push(mac ? '⌘' : 'Meta');
    parts.push(key);
    return mac ? parts.join('') : parts.join('+');
}

/** `mod+shift+p` → `⌘⇧P` on a Mac, `Ctrl+Shift+P` elsewhere. Safe to pass directly to `Array.prototype.map`. */
export function formatBinding(binding: string): string {
    return formatBindingForPlatform(binding, isMac());
}

/** The value of `aria-keyshortcuts` for `bindings`, such as `Control+S Meta+S`. */
export function ariaKeys(bindings: string[], mac = isMac()): string {
    return bindings
        .map((binding) => {
            const wanted = parseBinding(binding);
            const key = wanted.key.length === 1 ? wanted.key.toUpperCase() : wanted.key.charAt(0).toUpperCase() + wanted.key.slice(1);
            const parts = [
                wanted.ctrl || (wanted.mod && !mac) ? 'Control' : null,
                wanted.alt ? 'Alt' : null,
                wanted.shift ? 'Shift' : null,
                wanted.meta || (wanted.mod && mac) ? 'Meta' : null,
                key,
            ];
            return parts.filter(Boolean).join('+');
        })
        .join(' ');
}
