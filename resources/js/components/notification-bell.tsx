import { Link, router, usePage } from '@inertiajs/react';
import {
    Banknote,
    Bell,
    BellOff,
    CalendarX,
    ChevronRight,
    CircleX,
    Scale,
    ShieldAlert,
    Sparkles,
    Trash2,
    TriangleAlert,
    Undo2,
    type LucideIcon,
} from 'lucide-react';
import { useState } from 'react';

import { formatDate } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { Button } from '@/components/ui/button';
import {
    DropdownMenu,
    DropdownMenuContent,
    DropdownMenuItem,
    DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu';
import { cn } from '@/lib/utils';
import type { NotificationEntry, SharedProps } from '@/types';

const icons: Record<string, LucideIcon> = {
    'shield-alert': ShieldAlert,
    banknote: Banknote,
    'circle-x': CircleX,
    undo: Undo2,
    sparkles: Sparkles,
    'triangle-alert': TriangleAlert,
    'calendar-x': CalendarX,
    scale: Scale,
};

const tones: Record<NotificationEntry['tone'], string> = {
    green: 'bg-emerald-500/10 text-emerald-600 dark:text-emerald-400',
    red: 'bg-rose-500/10 text-rose-600 dark:text-rose-400',
    amber: 'bg-amber-500/10 text-amber-600 dark:text-amber-400',
    blue: 'bg-blue-500/10 text-blue-600 dark:text-blue-400',
    neutral: 'bg-muted text-muted-foreground',
};

/**
 * The badge comes with every workspace page; the entries are fetched when the menu opens. While
 * impersonating, entries open without being marked read: the member hasn't seen them.
 */
export function NotificationBell() {
    const { auth, notifications, notificationFeed, impersonating } = usePage<SharedProps>().props;
    const prefix = auth.user?.user_type === 'admin' ? '/app-splash' : '/app';
    const [loading, setLoading] = useState(false);
    const [clearing, setClearing] = useState(false);

    if (!notifications) {
        return null;
    }

    const { unread, waiting } = notifications;
    const badge = unread + waiting;

    function load(open: boolean) {
        if (!open) {
            return;
        }

        router.reload({
            only: ['notificationFeed', 'notifications'],
            onStart: () => setLoading(true),
            onFinish: () => setLoading(false),
        });
    }

    function open(entry: NotificationEntry) {
        if (impersonating) {
            if (entry.url) {
                router.visit(entry.url);
            }
            return;
        }

        router.post(`${prefix}/notifications/${entry.id}/read`, {}, { preserveScroll: true });
    }

    const entries = notificationFeed?.entries ?? [];
    const queues = notificationFeed?.waiting ?? [];

    return (
        <>
            <DropdownMenu onOpenChange={load}>
                <DropdownMenuTrigger asChild>
                    <Button variant="ghost" size="icon" className="relative" aria-label="Notifications">
                        <Bell />
                        {badge > 0 && (
                            <span
                                aria-hidden="true"
                                className={cn(
                                    'absolute -top-0.5 -right-0.5 inline-flex min-w-4 items-center justify-center rounded-full px-1 text-[10px] leading-4 font-semibold text-white tabular-nums',
                                    waiting > 0 ? 'bg-amber-500' : 'bg-rose-500',
                                )}
                            >
                                {badge > 9 ? '9+' : badge}
                            </span>
                        )}
                        {badge > 0 && (
                            <span className="sr-only">
                                {unread} unread{waiting > 0 ? `, ${waiting} awaiting action` : ''}
                            </span>
                        )}
                    </Button>
                </DropdownMenuTrigger>

                <DropdownMenuContent align="end" className="w-[min(22rem,calc(100vw-2rem))] p-0">
                    <div className="flex items-center justify-between gap-3 border-b px-4 py-3">
                        <span className="text-sm font-medium">Notifications</span>
                        {unread > 0 && !impersonating && (
                            <Button
                                variant="ghost"
                                size="sm"
                                className="h-7 px-2 text-xs"
                                onClick={() => router.put(`${prefix}/notifications`, {}, { preserveScroll: true })}
                            >
                                Mark all read
                            </Button>
                        )}
                    </div>

                    <div className={cn('max-h-96 overflow-y-auto', loading && !notificationFeed && 'opacity-60')}>
                        {queues.length > 0 && (
                            <div className="border-b bg-amber-500/5">
                                <p className="px-4 pt-3 text-[11px] font-semibold tracking-wide text-amber-700 uppercase dark:text-amber-400">
                                    Needs your action
                                </p>
                                {queues.map((queue) => (
                                    <DropdownMenuItem key={queue.key} asChild className="rounded-none px-4 py-3">
                                        <Link href={queue.href} className="flex items-start gap-3">
                                            <span
                                                className={cn(
                                                    'mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-full',
                                                    tones.amber,
                                                )}
                                            >
                                                <TriangleAlert className="size-4" />
                                            </span>
                                            <span className="grid min-w-0 flex-1 gap-0.5">
                                                <span className="truncate text-sm font-medium">{queue.label}</span>
                                                <span className="text-xs text-muted-foreground">{queue.message}</span>
                                            </span>
                                            <ChevronRight className="mt-2 size-4 shrink-0 text-muted-foreground" />
                                        </Link>
                                    </DropdownMenuItem>
                                ))}
                            </div>
                        )}

                        {entries.map((entry) => {
                            const Icon = icons[entry.icon] ?? Bell;

                            return (
                                <DropdownMenuItem
                                    key={entry.id}
                                    onSelect={() => open(entry)}
                                    className={cn(
                                        'flex items-start gap-3 rounded-none px-4 py-3',
                                        !entry.read && 'bg-muted/50',
                                    )}
                                >
                                    <span
                                        className={cn(
                                            'mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-full',
                                            tones[entry.tone],
                                        )}
                                    >
                                        <Icon className="size-4" />
                                    </span>
                                    <span className="grid min-w-0 flex-1 gap-0.5">
                                        <span className="flex items-center gap-2">
                                            <span className="truncate text-sm font-medium">{entry.label}</span>
                                            {!entry.read && (
                                                <span
                                                    className="size-1.5 shrink-0 rounded-full bg-rose-500"
                                                    aria-label="Unread"
                                                />
                                            )}
                                        </span>
                                        <span className="text-xs text-muted-foreground">{entry.message}</span>
                                        <span className="text-[11px] text-muted-foreground">
                                            {formatDate(entry.created_at)}
                                        </span>
                                    </span>
                                </DropdownMenuItem>
                            );
                        })}

                        {notificationFeed && entries.length === 0 && queues.length === 0 && (
                            <div className="flex flex-col items-center gap-2 px-4 py-8 text-center text-sm text-muted-foreground">
                                <BellOff className="size-5" />
                                Nothing new. Payments, subscriptions and security changes show up here.
                            </div>
                        )}

                        {!notificationFeed && (
                            <p className="px-4 py-8 text-center text-sm text-muted-foreground">Loading…</p>
                        )}
                    </div>

                    {entries.length > 0 && !impersonating && (
                        <div className="flex justify-end border-t px-2 py-1.5">
                            <DropdownMenuItem onSelect={() => setClearing(true)} className="h-7 px-2 text-xs">
                                <Trash2 /> Clear all
                            </DropdownMenuItem>
                        </div>
                    )}
                </DropdownMenuContent>
            </DropdownMenu>

            <ConfirmDialog
                open={clearing}
                onOpenChange={setClearing}
                title="Clear every notification?"
                consequence="Your notifications are removed for good, read or not. Anything still waiting on an administrator stays in its queue."
                confirmLabel="Clear all"
                href={`${prefix}/notifications`}
            />
        </>
    );
}
