import { Link, usePage } from '@inertiajs/react';

import { PostCard } from '@/components/post-card';
import { ContactLocations, FaqSection } from '@/components/site-sections';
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

            <FaqSection faqs={faqs} />

            <ContactLocations locations={locations} />
        </SiteLayout>
    );
}
