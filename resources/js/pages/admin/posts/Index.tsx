import { Link, usePage } from '@inertiajs/react';
import { Eye, Megaphone, PencilLine, Plus, Trash2 } from 'lucide-react';

import { formatDate } from '@/components/activity-list';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { DataTable, SearchFilter, SelectFilter, visitListing, type TableState } from '@/components/data-table';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type BlogCategory, type Paginated, type PostStatus, type SharedProps } from '@/types';

interface PostRow {
    id: number;
    title: string;
    slug: string;
    views: number;
    status: PostStatus;
    published_at: string | null;
    user: { name: string } | null;
    categories: BlogCategory[];
}

interface Filters {
    search: string | null;
    status: PostStatus | null;
    [key: string]: string | null;
}

const url = '/app-splash/posts';

export default function Index({
    posts,
    filters,
    metrics,
    ownPostsOnly,
    statuses,
    table,
}: {
    posts: Paginated<PostRow>;
    filters: Filters;
    metrics: { published: number; drafts: number; reads: number };
    ownPostsOnly: boolean;
    statuses: { value: PostStatus; label: string }[];
    table: TableState;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['content.blogs'];
    const labels = Object.fromEntries(statuses.map((status) => [status.value, status.label])) as Record<
        PostStatus,
        string
    >;
    const set = (key: keyof Filters, value: string | null) => visitListing(url, { ...filters, [key]: value }, table);

    return (
        <WorkspaceLayout title="Blog posts">
            <PageHeader
                title="Blog posts"
                description={
                    ownPostsOnly
                        ? 'The posts you wrote. As an author, these are the ones you can work on.'
                        : 'Everything written for the blog, live or not.'
                }
                actions={
                    covers(access, 'create') && (
                        <Button asChild>
                            <Link href={`${url}/create`}>
                                <Plus /> New post
                            </Link>
                        </Button>
                    )
                }
            />

            <div className="grid gap-4 sm:grid-cols-3">
                <Metric icon={Megaphone} label="Published" value={metrics.published} />
                <Metric icon={PencilLine} label="Drafts" value={metrics.drafts} />
                <Metric icon={Eye} label="Total reads" value={metrics.reads} />
            </div>

            <DataTable
                table={table}
                page={posts}
                url={url}
                filters={filters}
                subject="posts"
                dateLabel="Published"
                empty="No posts match."
                toolbar={
                    <>
                        <SearchFilter
                            value={filters.search}
                            placeholder="Search titles"
                            onSearch={(value) => set('search', value)}
                        />
                        <SelectFilter
                            label="Status"
                            value={filters.status}
                            options={statuses.map((status) => [status.value, status.label])}
                            onChange={(value) => set('status', value)}
                        />
                    </>
                }
                activeFilters={[
                    ...(filters.search ? [{ key: 'search', label: 'Search', value: filters.search }] : []),
                    ...(filters.status ? [{ key: 'status', label: 'Status', value: labels[filters.status] }] : []),
                ]}
                cell={(post, column) => {
                    switch (column) {
                        case 'title':
                            return (
                                <div className="flex items-center justify-between gap-2">
                                    {covers(access, 'modify') ? (
                                        <Link href={`${url}/${post.id}/edit`} className="font-medium hover:underline">
                                            {post.title}
                                        </Link>
                                    ) : (
                                        <span className="font-medium">{post.title}</span>
                                    )}
                                    {covers(access, 'full') && (
                                        <ConfirmDialog
                                            trigger={
                                                <Button size="icon" variant="ghost" aria-label={`Delete ${post.title}`}>
                                                    <Trash2 />
                                                </Button>
                                            }
                                            title={`Delete “${post.title}”?`}
                                            consequence="The post and its address are gone for good. Archive it instead to take it down but keep it."
                                            href={`${url}/${post.id}`}
                                        />
                                    )}
                                </div>
                            );
                        case 'categories':
                            return post.categories.map((category) => category.name).join(', ') || '—';
                        case 'user':
                            return post.user?.name ?? <span className="text-muted-foreground">No author</span>;
                        case 'views':
                            return post.views.toLocaleString();
                        case 'status':
                            return (
                                <Badge variant={post.status === 'published' ? 'secondary' : 'outline'}>
                                    {labels[post.status]}
                                </Badge>
                            );
                        case 'published_at':
                            return (
                                <span className="text-muted-foreground">
                                    {post.published_at ? formatDate(post.published_at) : '—'}
                                </span>
                            );
                        default:
                            return null;
                    }
                }}
            />
        </WorkspaceLayout>
    );
}

function Metric({ icon: Icon, label, value }: { icon: typeof Eye; label: string; value: number }) {
    return (
        <Card>
            <CardContent className="flex items-center gap-3">
                <Icon className="size-5 text-muted-foreground" />
                <div>
                    <p className="text-sm text-muted-foreground">{label}</p>
                    <p className="text-2xl font-semibold">{value.toLocaleString()}</p>
                </div>
            </CardContent>
        </Card>
    );
}
