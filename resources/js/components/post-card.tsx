import { Link } from '@inertiajs/react';

import { postDate, type PostCard as Card } from '@/types';

export function PostCard({ post }: { post: Card }) {
    return (
        <article className="group grid content-start gap-3">
            <Link href={`/blog/${post.slug}`} className="overflow-hidden rounded-lg border bg-muted">
                {post.cover ? (
                    <img
                        src={post.cover}
                        alt=""
                        loading="lazy"
                        className="aspect-video w-full object-cover transition-transform group-hover:scale-[1.02]"
                    />
                ) : (
                    <div className="aspect-video w-full" />
                )}
            </Link>
            {post.categories.length > 0 && (
                <p className="text-xs font-medium tracking-wide text-primary uppercase">
                    {post.categories.map((category) => category.name).join(' · ')}
                </p>
            )}
            <h2 className="text-lg leading-snug font-semibold">
                <Link href={`/blog/${post.slug}`} className="hover:underline">
                    {post.title}
                </Link>
            </h2>
            <p className="line-clamp-3 text-sm text-muted-foreground">{post.excerpt}</p>
            <p className="text-xs text-muted-foreground">
                {post.author} · {postDate(post.published_at)} · {post.read_minutes} min read
            </p>
        </article>
    );
}
