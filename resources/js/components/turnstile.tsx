import { usePage } from '@inertiajs/react';
import { useEffect, useRef, useState } from 'react';

import { InputError } from '@/components/field';
import type { SharedProps } from '@/types';

const SCRIPT = 'https://challenges.cloudflare.com/turnstile/v0/api.js?render=explicit';

interface TurnstileApi {
    render: (element: HTMLElement, options: Record<string, unknown>) => string;
    reset: (widgetId: string) => void;
    remove: (widgetId: string) => void;
}

declare global {
    interface Window {
        turnstile?: TurnstileApi;
    }
}

let loading: Promise<TurnstileApi> | null = null;

function loadTurnstile(): Promise<TurnstileApi> {
    if (window.turnstile) {
        return Promise.resolve(window.turnstile);
    }

    loading ??= new Promise((resolve, reject) => {
        const script = document.createElement('script');
        script.src = SCRIPT;
        script.async = true;
        script.onload = () =>
            window.turnstile ? resolve(window.turnstile) : reject(new Error('Turnstile failed to load'));
        script.onerror = () => reject(new Error('Turnstile failed to load'));
        document.head.appendChild(script);
    });

    return loading;
}

/**
 * The Cloudflare check on a guest form. The token rides in a hidden `captcha` input, so an
 * Inertia `<Form>` sends it with everything else; `onToken` serves forms built on `useForm`.
 * A token is accepted once, so the widget issues a fresh one whenever the form comes back
 * with errors. Renders nothing while the captcha is off.
 */
export function Turnstile({
    action,
    errors,
    onToken,
}: {
    action: string;
    errors?: Record<string, string | undefined>;
    onToken?: (token: string) => void;
}) {
    const { captchaSiteKey } = usePage<SharedProps>().props;
    const container = useRef<HTMLDivElement>(null);
    const widget = useRef<string | null>(null);
    const [token, setToken] = useState('');
    const failed = errors && Object.values(errors).some(Boolean);

    useEffect(() => {
        if (!captchaSiteKey || !container.current) {
            return;
        }

        let cancelled = false;
        const update = (value: string) => {
            setToken(value);
            onToken?.(value);
        };

        loadTurnstile()
            .then((turnstile) => {
                if (cancelled || !container.current) {
                    return;
                }
                widget.current = turnstile.render(container.current, {
                    sitekey: captchaSiteKey,
                    action,
                    'response-field': false,
                    callback: update,
                    'expired-callback': () => update(''),
                    'error-callback': () => update(''),
                });
            })
            .catch(() => update(''));

        return () => {
            cancelled = true;
            if (widget.current && window.turnstile) {
                window.turnstile.remove(widget.current);
            }
            widget.current = null;
        };
        // eslint-disable-next-line react-hooks/exhaustive-deps -- the widget is created once per key and action
    }, [captchaSiteKey, action]);

    useEffect(() => {
        if (failed && widget.current && window.turnstile) {
            window.turnstile.reset(widget.current);
            setToken('');
            onToken?.('');
        }
        // eslint-disable-next-line react-hooks/exhaustive-deps -- only a new set of errors asks for a new token
    }, [errors]);

    if (!captchaSiteKey) {
        return null;
    }

    return (
        <div className="grid gap-1.5">
            <div ref={container} className="min-h-[65px]" />
            <input type="hidden" name="captcha" value={token} />
            <InputError message={errors?.captcha} />
        </div>
    );
}
