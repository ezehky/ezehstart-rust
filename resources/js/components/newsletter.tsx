import { useForm, usePage } from '@inertiajs/react';
import { X } from 'lucide-react';
import { useEffect, useState } from 'react';

import { AnnouncementIcon } from '@/components/announcement-icon';
import { InputError } from '@/components/field';
import { Turnstile } from '@/components/turnstile';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { cn } from '@/lib/utils';
import type { SharedProps } from '@/types';

const SUBSCRIBED_KEY = 'newsletter-subscribed';

/** The sign-up form, in the footer and inside the popup. */
export function NewsletterForm({ onSubscribed, compact }: { onSubscribed?: () => void; compact?: boolean }) {
    const form = useForm({ email: '', captcha: '' });
    const [done, setDone] = useState(false);

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.post('/newsletter', {
            preserveScroll: true,
            onSuccess: () => {
                form.reset();
                setDone(true);
                localStorage.setItem(SUBSCRIBED_KEY, '1');
                onSubscribed?.();
            },
        });
    }

    if (done) {
        return <p className="text-sm">You are on the list. Thank you!</p>;
    }

    return (
        <form onSubmit={submit} className="grid gap-2">
            <div className={cn('flex gap-2', compact && 'max-w-sm')}>
                <Input
                    type="email"
                    required
                    aria-label="Email address"
                    placeholder="you@example.com"
                    value={form.data.email}
                    onChange={(event) => form.setData('email', event.target.value)}
                />
                <Button type="submit" disabled={form.processing}>
                    Subscribe
                </Button>
            </div>
            <InputError message={form.errors.email} />
            {form.data.email !== '' && (
                <Turnstile
                    action="newsletter"
                    errors={form.errors}
                    onToken={(token) => form.setData('captcha', token)}
                />
            )}
        </form>
    );
}

/**
 * The latest announcement, or the plain sign-up, after a few seconds on a page. Dismissing it is
 * remembered per announcement, and an edited one has a new key so it is shown again.
 */
export function SitePopup() {
    const { popup } = usePage<SharedProps>().props;
    const [open, setOpen] = useState(false);

    useEffect(() => {
        if (!popup || localStorage.getItem(`popup:${popup.key}`)) {
            return;
        }
        // The plain sign-up has nothing to say to somebody already on the list.
        if (popup.key === 'newsletter' && localStorage.getItem(SUBSCRIBED_KEY)) {
            return;
        }

        const timer = window.setTimeout(() => setOpen(true), popup.delay * 1000);

        return () => window.clearTimeout(timer);
    }, [popup]);

    if (!popup || !open) {
        return null;
    }

    function dismiss() {
        localStorage.setItem(`popup:${popup!.key}`, '1');
        setOpen(false);
    }

    const imageOnly = popup.image && !popup.title && !popup.body && !popup.newsletter;
    const split = popup.layout === 'split' && !imageOnly;
    const picture = popup.image ? (
        <img
            src={popup.image.url}
            alt={popup.image.alt}
            className={cn('w-full object-cover', split ? 'h-full sm:max-h-none' : 'max-h-64')}
        />
    ) : popup.icon ? (
        <div className="flex h-full min-h-32 items-center justify-center bg-primary/10 text-primary">
            <AnnouncementIcon name={popup.icon} className="size-14" />
        </div>
    ) : null;
    const linked = picture && popup.link_url ? <a href={popup.link_url}>{picture}</a> : picture;
    const title = popup.title ?? (popup.key === 'newsletter' ? 'Stay in the loop' : null);
    const body =
        popup.body ?? (popup.key === 'newsletter' ? 'News and updates, now and then. Unsubscribe any time.' : null);

    return (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4" onClick={dismiss}>
            <div
                role="dialog"
                aria-modal="true"
                aria-label={title ?? 'Announcement'}
                onClick={(event) => event.stopPropagation()}
                className={cn(
                    'relative w-full overflow-hidden rounded-xl bg-background shadow-xl',
                    split ? 'grid max-w-3xl sm:grid-cols-2' : 'max-w-md',
                )}
            >
                <button
                    type="button"
                    aria-label="Close"
                    onClick={dismiss}
                    className="absolute top-2 right-2 z-10 rounded-full bg-background/80 p-1.5"
                >
                    <X className="size-4" />
                </button>

                {linked && <div className={cn(split && 'order-2')}>{linked}</div>}

                {!imageOnly && (
                    <div className="grid content-center gap-3 p-6">
                        {title && <h2 className="text-xl font-semibold tracking-tight">{title}</h2>}
                        {body && <p className="text-sm whitespace-pre-line text-muted-foreground">{body}</p>}
                        {popup.link_url && popup.link_label && (
                            <div>
                                <Button asChild>
                                    <a href={popup.link_url}>{popup.link_label}</a>
                                </Button>
                            </div>
                        )}
                        {popup.newsletter && (
                            <NewsletterForm onSubscribed={() => localStorage.setItem(`popup:${popup.key}`, '1')} />
                        )}
                    </div>
                )}
            </div>
        </div>
    );
}
