import { usePage } from '@inertiajs/react';
import { useEffect, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import type { SharedProps } from '@/types';

const COOKIE = 'site_consent';
const VERSION = 'v1';
const DAYS = 180;
const SETTINGS_EVENT = 'cookie-settings';
const UPDATED_EVENT = 'cookie-consent-updated';

type Category = 'necessary' | 'measurement';

const categories: { value: Category; label: string; description: string; required?: boolean }[] = [
    {
        value: 'necessary',
        label: 'Strictly necessary',
        description: 'Keeps you signed in and protects forms. The site cannot work without these.',
        required: true,
    },
    {
        value: 'measurement',
        label: 'Measurement',
        description:
            'Lets Google Analytics count visits and the pages read, so we can improve the site. It never receives your name or email.',
    },
];

/** The stored answer, or null when this visitor hasn't given one for the current version. */
function readConsent(): Category[] | null {
    const pair = document.cookie.split('; ').find((row) => row.startsWith(`${COOKIE}=`));
    const value = pair ? decodeURIComponent(pair.split('=')[1]) : '';

    return value.startsWith(`${VERSION}:`) ? (value.slice(VERSION.length + 1).split(',') as Category[]) : null;
}

export function openCookieSettings() {
    window.dispatchEvent(new Event(SETTINGS_EVENT));
}

/**
 * A notice while the site sets only the cookies it needs, a choice once analytics is on.
 * Either way the answer is one plain cookie, so it applies on the next page without an account.
 */
export function CookieBanner() {
    const { cookieBanner } = usePage<SharedProps>().props;
    const [open, setOpen] = useState(false);
    const [managing, setManaging] = useState(false);
    const [measurement, setMeasurement] = useState(false);

    useEffect(() => {
        const stored = readConsent();

        if (stored) {
            setMeasurement(stored.includes('measurement'));
        } else {
            setOpen(true);
        }

        const reopen = () => {
            setOpen(true);
            setManaging(true);
        };

        window.addEventListener(SETTINGS_EVENT, reopen);

        return () => window.removeEventListener(SETTINGS_EVENT, reopen);
    }, []);

    if (!cookieBanner || !open) {
        return null;
    }

    function save(chosen: Category[]) {
        const previous = readConsent() ?? [];
        const secure = location.protocol === 'https:' ? '; secure' : '';

        document.cookie = `${COOKIE}=${encodeURIComponent(`${VERSION}:${chosen.join(',')}`)}; path=/; max-age=${DAYS * 86400}; samesite=lax${secure}`;
        setMeasurement(chosen.includes('measurement'));
        setOpen(false);
        setManaging(false);

        // A script that has already run can't be unrun: taking consent back reloads, and the tag stays out...
        if (previous.some((category) => !chosen.includes(category))) {
            window.location.reload();

            return;
        }

        window.dispatchEvent(new CustomEvent(UPDATED_EVENT, { detail: chosen }));
    }

    const all = categories.map((category) => category.value);

    return (
        <div
            role={cookieBanner.consent ? 'dialog' : 'region'}
            aria-label={cookieBanner.consent ? 'Your cookie choices' : 'Cookie notice'}
            aria-describedby="cookie-banner-text"
            className="fixed inset-x-3 bottom-3 z-50 sm:inset-x-auto sm:right-5 sm:bottom-5 sm:w-96"
        >
            <div className="rounded-xl border bg-card p-5 shadow-2xl">
                <h2 className="font-semibold">
                    {cookieBanner.consent ? 'Choose your cookie preferences.' : 'We use cookies.'}
                </h2>
                <p id="cookie-banner-text" className="mt-1.5 text-sm text-muted-foreground">
                    {cookieBanner.consent
                        ? 'We use essential cookies to run the site, and count visits with Google Analytics only if you allow it.'
                        : 'This site only uses the essential cookies it needs to work, such as keeping you signed in.'}{' '}
                    See our{' '}
                    <a href="/cookies" className="font-medium text-primary underline underline-offset-2">
                        Cookie Policy
                    </a>
                    .
                </p>

                {cookieBanner.consent ? (
                    <>
                        {managing && (
                            <div className="mt-4 grid gap-3 border-t pt-4">
                                {categories.map((category) => (
                                    <label key={category.value} className="flex items-start justify-between gap-4">
                                        <span>
                                            <span className="block text-sm font-medium">{category.label}</span>
                                            <span className="block text-xs text-muted-foreground">
                                                {category.description}
                                            </span>
                                        </span>
                                        {category.required ? (
                                            <span className="shrink-0 rounded-full bg-primary/10 px-2 py-0.5 text-xs font-medium text-primary">
                                                Always on
                                            </span>
                                        ) : (
                                            <Checkbox
                                                checked={measurement}
                                                onCheckedChange={(checked) => setMeasurement(checked === true)}
                                                className="mt-0.5"
                                            />
                                        )}
                                    </label>
                                ))}
                            </div>
                        )}
                        <div className="mt-4 grid grid-cols-2 gap-2">
                            <Button onClick={() => save(all)}>Accept all</Button>
                            <Button variant="outline" onClick={() => save(['necessary'])}>
                                Reject optional
                            </Button>
                            {managing ? (
                                <Button
                                    variant="secondary"
                                    className="col-span-2"
                                    onClick={() => save(measurement ? all : ['necessary'])}
                                >
                                    Save preferences
                                </Button>
                            ) : (
                                <Button variant="ghost" className="col-span-2" onClick={() => setManaging(true)}>
                                    Manage preferences
                                </Button>
                            )}
                        </div>
                    </>
                ) : (
                    <Button className="mt-4 w-full" onClick={() => save(['necessary'])}>
                        Got it
                    </Button>
                )}
            </div>
        </div>
    );
}

declare global {
    interface Window {
        dataLayer?: unknown[];
        gtag?: (...args: unknown[]) => void;
    }
}

let loaded = false;

function loadTag(id: string) {
    if (loaded) {
        return;
    }

    loaded = true;
    window.dataLayer = window.dataLayer ?? [];
    window.gtag = function gtag() {
        // gtag reads `arguments`, not an array...
        // eslint-disable-next-line prefer-rest-params
        window.dataLayer?.push(arguments);
    };
    window.gtag('js', new Date());
    window.gtag('config', id);

    const script = document.createElement('script');
    script.async = true;
    script.src = `https://www.googletagmanager.com/gtag/js?id=${encodeURIComponent(id)}`;
    document.head.appendChild(script);
}

/** Google Analytics 4, on public pages only and only after consent. Page views, nothing else. */
export function Analytics() {
    const { analytics, cookieBanner } = usePage<SharedProps>().props;

    useEffect(() => {
        if (!analytics) {
            return;
        }

        // With the banner switched off there is nobody to ask, so nothing optional ever loads...
        if (!cookieBanner) {
            return;
        }

        if (readConsent()?.includes('measurement')) {
            loadTag(analytics);

            return;
        }

        // Consent withdrawn: clear the cookies GA left behind...
        document.cookie
            .split('; ')
            .map((row) => row.split('=')[0])
            .filter((name) => name === '_ga' || name.startsWith('_ga_'))
            .forEach((name) => {
                const host = location.hostname.split('.').slice(-2).join('.');
                document.cookie = `${name}=; path=/; max-age=0`;
                document.cookie = `${name}=; path=/; max-age=0; domain=.${host}`;
            });

        const onUpdate = (event: Event) => {
            if (((event as CustomEvent<Category[]>).detail ?? []).includes('measurement')) {
                loadTag(analytics);
            }
        };

        window.addEventListener(UPDATED_EVENT, onUpdate);

        return () => window.removeEventListener(UPDATED_EVENT, onUpdate);
    }, [analytics, cookieBanner]);

    return null;
}
