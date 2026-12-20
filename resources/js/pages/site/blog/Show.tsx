import { Link } from '@inertiajs/react';

import { PostCard } from '@/components/post-card';
import { PreviewBanner } from '@/components/site-sections';
import SiteLayout from '@/layouts/site-layout';
import { postDate, type BlogCategory, type BlogTag, type PostCard as Card } from '@/types';

interface Post {
    title: string;
    excerpt: string;
    content: string;
    author: string;
    published_at: string | null;
    read_minutes: number;
    cover: { src: string; alt: string } | null;
    categories: BlogCategory[];
    tags: BlogTag[];
}

export default function Show({ post, related, preview = false }: { post: Post; related: Card[]; preview?: boolean }) {
    return (
        <SiteLayout>
            {preview && <PreviewBanner what="this post" />}
            <article className="mx-auto grid w-full max-w-3xl gap-8 px-4 py-12 md:px-8">
                <header className="grid gap-3">
                    {post.categories.length > 0 && (
                        <p className="flex flex-wrap gap-3 text-xs font-medium tracking-wide uppercase">
                            {post.categories.map((category) => (
                                <Link
                                    key={category.id}
                                    href={`/blog?category=${category.slug}`}
                                    className="text-primary"
                                >
                                    {category.name}
                                </Link>
                            ))}
                        </p>
                    )}
                    <h1 className="text-4xl font-semibold tracking-tight">{post.title}</h1>
                    <p className="text-lg text-muted-foreground">{post.excerpt}</p>
                    <p className="text-sm text-muted-foreground">
                        {post.author} · {postDate(post.published_at)} · {post.read_minutes} min read
                    </p>
                </header>

                {post.cover && (
                    <img src={post.cover.src} alt={post.cover.alt} className="w-full rounded-lg border object-cover" />
                )}

                {/* Cleaned by actions::rich_text before it was stored... */}
                <div className="rich-text" dangerouslySetInnerHTML={{ __html: post.content }} />

                {post.tags.length > 0 && (
                    <footer className="flex flex-wrap gap-2 border-t pt-6">
                        {post.tags.map((tag) => (
                            <Link
                                key={tag.id}
                                href={`/blog?tag=${tag.slug}`}
                                className="rounded-full border px-3 py-1 text-sm hover:bg-accent"
                            >
                                #{tag.name}
                            </Link>
                        ))}
                    </footer>
                )}
            </article>

            {related.length > 0 && (
                <section className="border-t bg-muted/30">
                    <div className="mx-auto grid w-full max-w-6xl gap-6 px-4 py-12 md:px-8">
                        <h2 className="text-xl font-semibold">Read next</h2>
                        <div className="grid gap-x-6 gap-y-10 sm:grid-cols-2 lg:grid-cols-3">
                            {related.map((other) => (
                                <PostCard key={other.id} post={other} />
                            ))}
                        </div>
                    </div>
                </section>
            )}
        </SiteLayout>
    );
}
