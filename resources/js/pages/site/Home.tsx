import { Link, usePage } from '@inertiajs/react';
import { ChevronDown, Mail, MapPin, Phone } from 'lucide-react';

import { PostCard } from '@/components/post-card';
import { Button } from '@/components/ui/button';
import SiteLayout from '@/layouts/site-layout';
import type { ContactLocation, Faq, PostCard as PostCardData, SharedProps } from '@/types';

export default function Home({
    faqs,
    locations,
    canRegister,
    latestPosts,
}: {
    faqs: Faq[];
    locations: ContactLocation[];
    canRegister: boolean;
    latestPosts: PostCardData[];
}) {
    const { name, auth } = usePage<SharedProps>().props;

    return (
        <SiteLayout>
            <section className="border-b bg-muted/30">
                <div className="mx-auto grid w-full max-w-6xl gap-6 px-4 py-20 md:px-8 md:py-28">
                    <h1 className="max-w-3xl text-4xl font-semibold tracking-tight md:text-5xl">Welcome to {name}</h1>
                    <p className="max-w-2xl text-lg text-muted-foreground">
                        Everything you need in one place. Create an account in under a minute and pick up where you left
                        off on any device.
                    </p>
                    <div className="flex flex-wrap gap-3">
                        {auth.user ? (
                            <Button asChild size="lg">
                                <Link href={auth.user.user_type === 'admin' ? '/app-splash' : '/app'}>
                                    Go to your dashboard
                                </Link>
                            </Button>
                        ) : (
                            <>
                                {canRegister && (
                                    <Button asChild size="lg">
                                        <Link href="/register">Create an account</Link>
                                    </Button>
                                )}
                                <Button asChild size="lg" variant="outline">
                                    <Link href="/login">Sign in</Link>
                                </Button>
                            </>
                        )}
                    </div>
                </div>
            </section>

            {latestPosts.length > 0 && (
                <section className="mx-auto grid w-full max-w-6xl gap-8 px-4 py-20 md:px-8">
                    <div className="flex items-end justify-between gap-4">
                        <h2 className="text-2xl font-semibold tracking-tight">From the blog</h2>
                        <Link href="/blog" className="text-sm font-medium underline underline-offset-4">
                            All posts
                        </Link>
                    </div>
                    <div className="grid gap-x-6 gap-y-10 sm:grid-cols-2 lg:grid-cols-3">
                        {latestPosts.map((post) => (
                            <PostCard key={post.id} post={post} />
                        ))}
                    </div>
                </section>
            )}

            {faqs.length > 0 && (
                <section id="faqs" className="mx-auto w-full max-w-3xl px-4 py-20 md:px-8">
                    <h2 className="mb-8 text-center text-3xl font-semibold tracking-tight">
                        Frequently asked questions
                    </h2>
                    <div className="divide-y rounded-xl border">
                        {faqs.map((faq) => (
                            <details key={faq.id} className="group px-5">
                                <summary className="flex cursor-pointer list-none items-center justify-between gap-4 py-4 font-medium">
                                    {faq.question}
                                    <ChevronDown className="size-4 shrink-0 text-muted-foreground transition-transform group-open:rotate-180" />
                                </summary>
                                {/* Sanitised on save by actions::rich_text... */}
                                <div
                                    className="rich-text pb-5 text-muted-foreground"
                                    dangerouslySetInnerHTML={{ __html: faq.answer }}
                                />
                            </details>
                        ))}
                    </div>
                </section>
            )}

            {locations.length > 0 && (
                <section id="contact" className="border-t bg-muted/30">
                    <div className="mx-auto w-full max-w-6xl px-4 py-20 md:px-8">
                        <h2 className="mb-8 text-3xl font-semibold tracking-tight">Get in touch</h2>
                        <div className="grid gap-6 md:grid-cols-2 lg:grid-cols-3">
                            {locations.map((location) => (
                                <article
                                    key={location.label}
                                    className="grid content-start gap-3 rounded-xl border bg-card p-5"
                                >
                                    <h3 className="font-semibold">{location.label}</h3>
                                    {location.address && (
                                        <p className="flex gap-2 text-sm whitespace-pre-line text-muted-foreground">
                                            <MapPin className="mt-0.5 size-4 shrink-0" />
                                            {location.address}
                                        </p>
                                    )}
                                    {location.phones.map((phone) => (
                                        <a
                                            key={phone}
                                            href={`tel:${phone.replace(/\s/g, '')}`}
                                            className="flex items-center gap-2 text-sm hover:underline"
                                        >
                                            <Phone className="size-4 text-muted-foreground" />
                                            {phone}
                                        </a>
                                    ))}
                                    {location.emails.map((email) => (
                                        <a
                                            key={email}
                                            href={`mailto:${email}`}
                                            className="flex items-center gap-2 text-sm hover:underline"
                                        >
                                            <Mail className="size-4 text-muted-foreground" />
                                            {email}
                                        </a>
                                    ))}
                                    {location.map && (
                                        <iframe
                                            src={location.map}
                                            title={`Map of ${location.label}`}
                                            loading="lazy"
                                            referrerPolicy="no-referrer-when-downgrade"
                                            className="mt-2 h-48 w-full rounded-md border"
                                        />
                                    )}
                                </article>
                            ))}
                        </div>
                    </div>
                </section>
            )}
        </SiteLayout>
    );
}
