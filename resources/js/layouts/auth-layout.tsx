import { Head, Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Analytics, CookieBanner } from '@/components/cookie-consent';
import { StatusBanner } from '@/components/status-banner';
import type { SharedProps } from '@/types';

export default function AuthLayout({
    title,
    description,
    children,
}: {
    title: string;
    description?: ReactNode;
    children: ReactNode;
}) {
    const { name } = usePage<SharedProps>().props;

    return (
        <div className="flex min-h-svh flex-col items-center justify-center gap-6 bg-muted/40 p-6 md:p-10">
            <Head title={title} />

            <div className="flex w-full max-w-sm flex-col gap-6">
                <Link href="/" className="self-center text-lg font-semibold tracking-tight">
                    {name}
                </Link>

                <div className="rounded-xl border bg-card p-6 shadow-xs sm:p-8">
                    <div className="mb-6 grid gap-1 text-center">
                        <h1 className="text-xl font-semibold">{title}</h1>
                        {description && <p className="text-sm text-muted-foreground">{description}</p>}
                    </div>

                    <div className="mb-4 empty:hidden">
                        <StatusBanner />
                    </div>

                    {children}
                </div>
            </div>

            <Analytics />
            <CookieBanner />
        </div>
    );
}
