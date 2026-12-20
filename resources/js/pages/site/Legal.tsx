import { Link } from '@inertiajs/react';

import { PreviewBanner } from '@/components/site-sections';
import SiteLayout from '@/layouts/site-layout';

interface Section {
    id: string;
    title: string | null;
    html: string;
}

interface Props {
    title: string;
    intro: string | null;
    version: string | null;
    updatedAt: string | null;
    superseded: boolean;
    currentUrl: string;
    sections: Section[];
    related: { label: string; href: string }[];
    preview?: boolean;
}

export default function Legal({
    title,
    intro,
    version,
    updatedAt,
    superseded,
    currentUrl,
    sections,
    related,
    preview = false,
}: Props) {
    const contents = sections.filter((section) => section.title);

    return (
        <SiteLayout>
            {preview && <PreviewBanner what={`version ${version ?? ''} of this policy`} />}
            <div className="mx-auto grid w-full max-w-6xl gap-10 px-4 py-12 md:px-8 lg:grid-cols-[14rem_1fr]">
                {contents.length > 0 && (
                    <aside className="hidden lg:block">
                        <nav className="sticky top-8 grid gap-1 text-sm" aria-label="Contents">
                            <p className="mb-2 font-medium">Contents</p>
                            {contents.map((section) => (
                                <a
                                    key={section.id}
                                    href={`#${section.id}`}
                                    className="rounded px-2 py-1 text-muted-foreground hover:bg-muted hover:text-foreground"
                                >
                                    {section.title}
                                </a>
                            ))}
                        </nav>
                    </aside>
                )}

                <article className="min-w-0 lg:col-start-2">
                    <header className="mb-8 grid gap-2 border-b pb-6">
                        <h1 className="text-3xl font-semibold tracking-tight">{title}</h1>
                        {intro && <p className="text-lg text-muted-foreground">{intro}</p>}
                        {version && (
                            <p className="text-sm text-muted-foreground">
                                Version {version}
                                {updatedAt &&
                                    ` · updated ${new Date(updatedAt).toLocaleDateString(undefined, { dateStyle: 'long' })}`}
                            </p>
                        )}
                        {superseded && (
                            <p
                                role="status"
                                className="rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-sm"
                            >
                                This is an earlier version.{' '}
                                <Link href={currentUrl} className="font-medium underline underline-offset-4">
                                    Read the version in force
                                </Link>
                            </p>
                        )}
                    </header>

                    {sections.length === 0 ? (
                        <p className="text-muted-foreground">This page hasn't been published yet.</p>
                    ) : (
                        sections.map((section) => (
                            <section key={section.id} id={section.id} className="mb-8 scroll-mt-8">
                                {section.title && <h2 className="mb-3 text-xl font-semibold">{section.title}</h2>}
                                {/* Sanitised on save by actions::rich_text... */}
                                <div className="rich-text" dangerouslySetInnerHTML={{ __html: section.html }} />
                            </section>
                        ))
                    )}

                    {related.length > 0 && (
                        <footer className="mt-12 flex flex-wrap gap-4 border-t pt-6 text-sm">
                            <span className="text-muted-foreground">See also</span>
                            {related.map((page) => (
                                <Link key={page.href} href={page.href} className="font-medium hover:underline">
                                    {page.label}
                                </Link>
                            ))}
                        </footer>
                    )}
                </article>
            </div>
        </SiteLayout>
    );
}
