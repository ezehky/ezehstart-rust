import { Link, router } from '@inertiajs/react';
import { Rss, Search } from 'lucide-react';
import { useState } from 'react';

import { Pagination } from '@/components/pagination';
import { PostCard } from '@/components/post-card';
import { Input } from '@/components/ui/input';
import SiteLayout from '@/layouts/site-layout';
import { cn } from '@/lib/utils';
import type { BlogCategory, BlogTag, Paginated, PostCard as Card } from '@/types';

interface Filters {
    search: string | null;
    category: string | null;
    tag: string | null;
}

export default function Index({
    posts,
    filters,
    categories,
    activeCategory,
    activeTag,
}: {
    posts: Paginated<Card>;
    filters: Filters;
    categories: BlogCategory[];
    activeCategory: BlogCategory | null;
    activeTag: BlogTag | null;
}) {
    const [search, setSearch] = useState(filters.search ?? '');

    function visit(next: Partial<Filters>) {
        const query = Object.fromEntries(
            Object.entries({ ...filters, ...next }).filter(([, value]) => value !== null && value !== ''),
        );
        router.get('/blog', query, { preserveState: true });
    }

    const heading = activeCategory?.name ?? (activeTag ? `Tagged “${activeTag.name}”` : 'Blog');

    return (
        <SiteLayout>
            <div className="mx-auto grid w-full max-w-6xl gap-8 px-4 py-12 md:px-8">
                <header className="flex flex-wrap items-end justify-between gap-4">
                    <div className="grid gap-2">
                        <h1 className="text-3xl font-semibold tracking-tight">{heading}</h1>
                        {activeCategory?.description && (
                            <p className="max-w-2xl text-muted-foreground">{activeCategory.description}</p>
                        )}
                    </div>
                    <div className="flex items-center gap-2">
                        <form
                            onSubmit={(event) => {
                                event.preventDefault();
                                visit({ search });
                            }}
                            className="relative"
                        >
                            <Search className="absolute top-2.5 left-2.5 size-4 text-muted-foreground" />
                            <Input
                                type="search"
                                aria-label="Search posts"
                                placeholder="Search posts"
                                className="w-56 pl-8"
                                value={search}
                                onChange={(event) => setSearch(event.target.value)}
                            />
                        </form>
                        <a
                            href="/blog/feed"
                            aria-label="RSS feed"
                            title="RSS feed"
                            className="rounded-md border p-2 text-muted-foreground hover:text-foreground"
                        >
                            <Rss className="size-4" />
                        </a>
                    </div>
                </header>

                {categories.length > 0 && (
                    <nav className="flex flex-wrap gap-2" aria-label="Categories">
                        <CategoryLink active={!filters.category} onClick={() => visit({ category: null })}>
                            All
                        </CategoryLink>
                        {categories.map((category) => (
                            <CategoryLink
                                key={category.id}
                                active={filters.category === category.slug}
                                onClick={() => visit({ category: category.slug })}
                            >
                                {category.name}
                            </CategoryLink>
                        ))}
                    </nav>
                )}

                {activeTag && (
                    <p className="text-sm">
                        <Link href="/blog" className="text-muted-foreground underline underline-offset-4">
                            Clear the tag
                        </Link>
                    </p>
                )}

                {posts.data.length > 0 ? (
                    <div className="grid gap-x-6 gap-y-10 sm:grid-cols-2 lg:grid-cols-3">
                        {posts.data.map((post) => (
                            <PostCard key={post.id} post={post} />
                        ))}
                    </div>
                ) : (
                    <p className="py-16 text-center text-muted-foreground">No posts here yet.</p>
                )}

                <Pagination page={posts} />
            </div>
        </SiteLayout>
    );
}

function CategoryLink({
    active,
    onClick,
    children,
}: {
    active: boolean;
    onClick: () => void;
    children: React.ReactNode;
}) {
    return (
        <button
            type="button"
            onClick={onClick}
            aria-pressed={active}
            className={cn(
                'rounded-full border px-3 py-1 text-sm',
                active ? 'border-primary bg-primary text-primary-foreground' : 'hover:bg-accent',
            )}
        >
            {children}
        </button>
    );
}
