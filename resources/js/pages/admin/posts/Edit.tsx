import { Link, useForm } from '@inertiajs/react';
import { ImageIcon, X } from 'lucide-react';
import { useState } from 'react';

import { Field, InputError } from '@/components/field';
import { ImagePicker } from '@/components/library/media-picker';
import { selectClass } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { RichTextEditor } from '@/components/rich-text-editor';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import type { BlogCategory, PostStatus } from '@/types';

interface Post {
    id: number;
    title: string;
    excerpt: string;
    content: string;
    image_id: number | null;
    meta_title: string | null;
    meta_description: string | null;
    is_featured: boolean;
    status: PostStatus;
    published_at: string | null;
    slug: string;
}

interface Cover {
    id: number;
    title: string;
    url: string;
}

/** A stored moment as the value a datetime-local input wants, in the writer's own time zone. */
function toLocalInput(value: string | null) {
    if (!value) {
        return '';
    }

    const date = new Date(value);
    const offset = date.getTimezoneOffset() * 60_000;

    return new Date(date.getTime() - offset).toISOString().slice(0, 16);
}

export default function Edit({
    post,
    cover: initialCover,
    selected,
    categories,
    tags,
    statuses,
}: {
    post: Post | null;
    cover: Cover | null;
    selected: { category_ids: number[]; tag_names: string[] };
    categories: BlogCategory[];
    tags: string[];
    statuses: { value: PostStatus; label: string }[];
}) {
    const [cover, setCover] = useState<Cover | null>(initialCover);
    const [picking, setPicking] = useState(false);
    const [newTag, setNewTag] = useState('');

    const form = useForm({
        title: post?.title ?? '',
        excerpt: post?.excerpt ?? '',
        content: post?.content ?? '',
        image_id: post?.image_id ?? (null as number | null),
        meta_title: post?.meta_title ?? '',
        meta_description: post?.meta_description ?? '',
        is_featured: post?.is_featured ?? false,
        status: post?.status ?? ('draft' as PostStatus),
        published_at: toLocalInput(post?.published_at ?? null),
        category_ids: selected.category_ids,
        tag_names: selected.tag_names,
    });

    const tagOptions = [...new Set([...form.data.tag_names, ...tags])];
    const slugOf = (name: string) => name.trim().toLowerCase();

    function toggleTag(name: string, checked: boolean) {
        form.setData(
            'tag_names',
            checked
                ? [...form.data.tag_names, name]
                : form.data.tag_names.filter((tag) => slugOf(tag) !== slugOf(name)),
        );
    }

    /** A typed tag that matches one already offered ticks that one rather than adding a twin. */
    function addTag() {
        const name = newTag.trim();

        if (!name) {
            return;
        }

        const existing = tagOptions.find((tag) => slugOf(tag) === slugOf(name));
        if (!form.data.tag_names.some((tag) => slugOf(tag) === slugOf(name))) {
            form.setData('tag_names', [...form.data.tag_names, existing ?? name]);
        }
        setNewTag('');
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.transform((data) => ({
            ...data,
            published_at: data.published_at ? new Date(data.published_at).toISOString() : null,
        }));

        if (post) {
            form.put(`/app-splash/posts/${post.id}`, { preserveScroll: true });
        } else {
            form.post('/app-splash/posts', { preserveScroll: true });
        }
    }

    const errors = form.errors as Record<string, string | undefined>;
    const dated = form.data.status === 'scheduled' || form.data.status === 'published';

    return (
        <WorkspaceLayout title={post ? 'Edit post' : 'New post'}>
            <PageHeader
                title={post ? 'Edit post' : 'New post'}
                description={
                    post?.status === 'published' ? (
                        <>
                            Live at{' '}
                            <a href={`/blog/${post.slug}`} className="underline underline-offset-4">
                                /blog/{post.slug}
                            </a>
                        </>
                    ) : (
                        'Nothing here is public until the status says published and its date has come.'
                    )
                }
                actions={
                    post && (
                        <Button asChild variant="outline">
                            <a href={`/app-splash/posts/${post.id}/preview`} target="_blank" rel="noreferrer">
                                Preview saved version
                            </a>
                        </Button>
                    )
                }
            />

            <form onSubmit={submit} className="grid gap-6 lg:grid-cols-[1fr_20rem]">
                <div className="grid content-start gap-6">
                    <Card>
                        <CardContent className="grid gap-5">
                            <Field label="Title" htmlFor="title" error={errors.title}>
                                <Input
                                    id="title"
                                    value={form.data.title}
                                    onChange={(event) => form.setData('title', event.target.value)}
                                    required
                                />
                            </Field>
                            <Field
                                label="Excerpt"
                                htmlFor="excerpt"
                                error={errors.excerpt}
                                hint="The summary on cards, in the feed, and the default search description."
                            >
                                <Textarea
                                    id="excerpt"
                                    rows={3}
                                    maxLength={500}
                                    value={form.data.excerpt}
                                    onChange={(event) => form.setData('excerpt', event.target.value)}
                                    required
                                />
                            </Field>
                            <div className="grid gap-2">
                                <Label htmlFor="content">Content</Label>
                                <RichTextEditor
                                    id="content"
                                    media
                                    value={form.data.content}
                                    onChange={(html) => form.setData('content', html)}
                                />
                                <InputError message={errors.content} />
                            </div>
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Search engines</CardTitle>
                            <CardDescription>
                                Optional. The title and excerpt stand in when these are empty.
                            </CardDescription>
                        </CardHeader>
                        <CardContent className="grid gap-5">
                            <Field label="Meta title" htmlFor="meta_title" error={errors.meta_title}>
                                <Input
                                    id="meta_title"
                                    value={form.data.meta_title}
                                    onChange={(event) => form.setData('meta_title', event.target.value)}
                                />
                            </Field>
                            <Field label="Meta description" htmlFor="meta_description" error={errors.meta_description}>
                                <Textarea
                                    id="meta_description"
                                    rows={2}
                                    maxLength={500}
                                    value={form.data.meta_description}
                                    onChange={(event) => form.setData('meta_description', event.target.value)}
                                />
                            </Field>
                        </CardContent>
                    </Card>
                </div>

                <div className="grid content-start gap-6">
                    <Card>
                        <CardHeader>
                            <CardTitle>Publishing</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <Field label="Status" htmlFor="status" error={errors.status}>
                                <select
                                    id="status"
                                    className={selectClass}
                                    value={form.data.status}
                                    onChange={(event) => form.setData('status', event.target.value as PostStatus)}
                                >
                                    {statuses.map((status) => (
                                        <option key={status.value} value={status.value}>
                                            {status.label}
                                        </option>
                                    ))}
                                </select>
                            </Field>
                            {dated && (
                                <Field
                                    label={form.data.status === 'scheduled' ? 'Goes live at' : 'Published at'}
                                    htmlFor="published_at"
                                    error={errors.published_at}
                                    hint={
                                        form.data.status === 'scheduled'
                                            ? 'In your time zone. A time already past publishes on save.'
                                            : 'Leave empty for now. An earlier date back-dates the post.'
                                    }
                                >
                                    <Input
                                        id="published_at"
                                        type="datetime-local"
                                        value={form.data.published_at}
                                        onChange={(event) => form.setData('published_at', event.target.value)}
                                    />
                                </Field>
                            )}
                            <Label htmlFor="is_featured" className="font-normal">
                                <Checkbox
                                    id="is_featured"
                                    checked={form.data.is_featured}
                                    onCheckedChange={(checked) => form.setData('is_featured', checked === true)}
                                />
                                Feature this post
                            </Label>
                            <div className="flex gap-2">
                                <Button type="submit" disabled={form.processing}>
                                    Save post
                                </Button>
                                <Button asChild variant="outline">
                                    <Link href="/app-splash/posts">Cancel</Link>
                                </Button>
                            </div>
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Cover image</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-3">
                            {cover ? (
                                <div className="relative">
                                    <img
                                        src={cover.url}
                                        alt=""
                                        className="aspect-video w-full rounded-md border object-cover"
                                    />
                                    <Button
                                        type="button"
                                        size="icon"
                                        variant="secondary"
                                        aria-label="Remove the cover"
                                        className="absolute top-2 right-2"
                                        onClick={() => {
                                            setCover(null);
                                            form.setData('image_id', null);
                                        }}
                                    >
                                        <X />
                                    </Button>
                                </div>
                            ) : null}
                            <Button type="button" variant="outline" onClick={() => setPicking(true)}>
                                <ImageIcon /> {cover ? 'Change the cover' : 'Choose a cover'}
                            </Button>
                            <InputError message={errors.image_id} />
                            <ImagePicker
                                open={picking}
                                onOpenChange={setPicking}
                                onPick={(image) => {
                                    setCover({ id: image.id, title: image.title, url: image.url });
                                    form.setData('image_id', image.id);
                                }}
                            />
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Categories</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-2">
                            {categories.length === 0 && (
                                <p className="text-sm text-muted-foreground">No categories yet.</p>
                            )}
                            {categories.map((category) => (
                                <Label key={category.id} className="font-normal">
                                    <Checkbox
                                        checked={form.data.category_ids.includes(category.id)}
                                        onCheckedChange={(checked) =>
                                            form.setData(
                                                'category_ids',
                                                checked === true
                                                    ? [...form.data.category_ids, category.id]
                                                    : form.data.category_ids.filter((id) => id !== category.id),
                                            )
                                        }
                                    />
                                    <span className={category.parent_id ? 'pl-4' : undefined}>{category.name}</span>
                                </Label>
                            ))}
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Tags</CardTitle>
                            <CardDescription>A new tag is created when the post is saved.</CardDescription>
                        </CardHeader>
                        <CardContent className="grid gap-3">
                            <div className="flex gap-2">
                                <Input
                                    aria-label="New tag"
                                    placeholder="Add a tag"
                                    maxLength={50}
                                    value={newTag}
                                    onChange={(event) => setNewTag(event.target.value)}
                                    onKeyDown={(event) => {
                                        if (event.key === 'Enter') {
                                            event.preventDefault();
                                            addTag();
                                        }
                                    }}
                                />
                                <Button type="button" variant="outline" onClick={addTag}>
                                    Add
                                </Button>
                            </div>
                            <div className="flex max-h-56 flex-wrap gap-2 overflow-y-auto">
                                {tagOptions.map((tag) => {
                                    const checked = form.data.tag_names.some((name) => slugOf(name) === slugOf(tag));

                                    return (
                                        <button
                                            key={tag}
                                            type="button"
                                            aria-pressed={checked}
                                            onClick={() => toggleTag(tag, !checked)}
                                            className={
                                                checked
                                                    ? 'rounded-full border border-primary bg-primary px-3 py-1 text-xs text-primary-foreground'
                                                    : 'rounded-full border px-3 py-1 text-xs hover:bg-accent'
                                            }
                                        >
                                            {tag}
                                        </button>
                                    );
                                })}
                            </div>
                            <InputError message={errors.tag_names} />
                        </CardContent>
                    </Card>
                </div>
            </form>
        </WorkspaceLayout>
    );
}
