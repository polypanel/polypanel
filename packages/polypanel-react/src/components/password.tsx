import { type InputHTMLAttributes, useState } from 'react';

import { useT } from './i18n';
import { Icon } from './Icon';

type Props = InputHTMLAttributes<HTMLInputElement> & {
    /** Whether a button shows and hides what was typed. */
    revealable?: boolean;
};

/** A password input, with a button that shows what was typed when it's `revealable`. */
export function PasswordInput({ revealable = true, className = '', ...props }: Props) {
    const t = useT();
    const [shown, setShown] = useState(false);
    if (!revealable) return <input {...props} type="password" className={className} />;
    const label = shown ? t('Hide password') : t('Show password');
    return (
        <div className="relative">
            <input {...props} type={shown ? 'text' : 'password'} className={`${className} pe-10`} />
            <button
                type="button"
                onClick={() => setShown(!shown)}
                aria-label={label}
                aria-pressed={shown}
                title={label}
                disabled={props.disabled}
                className="absolute inset-y-0 end-0 flex items-center px-3 text-gray-400 hover:text-gray-600 disabled:cursor-not-allowed"
            >
                <Icon name={shown ? 'eye-slash' : 'eye'} className="size-5" />
            </button>
        </div>
    );
}
