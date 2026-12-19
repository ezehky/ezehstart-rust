import { Link } from '@inertiajs/react';

import { cn } from '@/lib/utils';

const tabs = [
    { key: 'delivery', label: 'Delivery', href: '/app-splash/email-delivery' },
    { key: 'sender', label: 'Sender', href: '/app-splash/email-senders' },
] as const;

/** Two forms side by side, so saving one never saves the other. */
export function EmailSettingsTabs({ active }: { active: (typeof tabs)[number]['key'] }) {
    return (
        <nav className="flex gap-1 border-b">
            {tabs.map((tab) => (
                <Link
                    key={tab.key}
                    href={tab.href}
                    className={cn(
                        '-mb-px border-b-2 px-3 py-2 text-sm transition-colors',
                        tab.key === active
                            ? 'border-primary font-medium text-foreground'
                            : 'border-transparent text-muted-foreground hover:text-foreground',
                    )}
                >
                    {tab.label}
                </Link>
            ))}
        </nav>
    );
}
