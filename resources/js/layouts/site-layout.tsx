import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Analytics, CookieBanner, openCookieSettings } from '@/components/cookie-consent';
import { NewsletterForm, SitePopup } from '@/components/newsletter';
import { Button } from '@/components/ui/button';
import type { SharedProps } from '@/types';

/** The public site: crawlable pages with a header and a footer that links every legal page. */
export default function SiteLayout({ children }: { children: ReactNode }) {
    const { name, auth, legalPages, cookieBanner, footerNewsletter } = usePage<SharedProps>().props;
    const workspace = auth.user?.user_type === 'admin' ? '/app-splash' : '/app';

    return (
        <div className="flex min-h-svh flex-col bg-background">
            <header className="border-b">
                <div className="mx-auto flex h-16 w-full max-w-6xl items-center justify-between gap-4 px-4 md:px-8">
                    <Link href="/" className="text-lg font-semibold tracking-tight">
                        {name}
                    </Link>
                    <nav className="flex items-center gap-2">
                        <Button asChild variant="ghost" size="sm">
                            <Link href="/blog">Blog</Link>
                        </Button>
                        <Button asChild variant="ghost" size="sm">
                            <Link href="/careers">Careers</Link>
                        </Button>
                        <Button asChild variant="ghost" size="sm">
                            <Link href="/contact">Contact</Link>
                        </Button>
                        {auth.user ? (
                            <Button asChild size="sm">
                                <Link href={workspace}>Dashboard</Link>
                            </Button>
                        ) : (
                            <>
                                <Button asChild variant="ghost" size="sm">
                                    <Link href="/login">Sign in</Link>
                                </Button>
                                <Button asChild size="sm">
                                    <Link href="/register">Get started</Link>
                                </Button>
                            </>
                        )}
                    </nav>
                </div>
            </header>

            <main className="flex-1">{children}</main>

            <footer className="border-t">
                {footerNewsletter && (
                    <div className="mx-auto grid w-full max-w-6xl gap-3 border-b px-4 py-8 md:grid-cols-2 md:items-center md:px-8">
                        <div>
                            <p className="font-medium">Get the newsletter</p>
                            <p className="text-sm text-muted-foreground">News and updates, now and then.</p>
                        </div>
                        <NewsletterForm compact />
                    </div>
                )}
                <div className="mx-auto flex w-full max-w-6xl flex-wrap items-center justify-between gap-4 px-4 py-8 text-sm text-muted-foreground md:px-8">
                    <span>
                        © {new Date().getFullYear()} {name}
                    </span>
                    <nav className="flex flex-wrap gap-4">
                        {legalPages.map((page) => (
                            <Link key={page.href} href={page.href} className="hover:text-foreground">
                                {page.label}
                            </Link>
                        ))}
                        {cookieBanner?.consent && (
                            <button type="button" onClick={openCookieSettings} className="hover:text-foreground">
                                Cookie settings
                            </button>
                        )}
                    </nav>
                </div>
            </footer>

            <Analytics />
            <CookieBanner />
            <SitePopup />
        </div>
    );
}
