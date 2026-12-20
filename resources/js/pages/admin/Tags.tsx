import { router, useForm, usePage } from '@inertiajs/react';
import { Pencil, Plus, Trash2 } from 'lucide-react';
import { useState } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { SearchFilter } from '@/components/data-table';
import { Field } from '@/components/field';
import { ImportDialog } from '@/components/import-dialog';
import { PageHeader } from '@/components/page-header';
import { Pagination } from '@/components/pagination';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type BlogTag, type Paginated, type SharedProps } from '@/types';

type Row = BlogTag & { posts_count: number };

const url = '/app-splash/tags';

export default function Tags({ tags, filters }: { tags: Paginated<Row>; filters: { search: string | null } }) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['content.tags'];
    const [editing, setEditing] = useState<Row | 'new' | null>(null);

    return (
        <WorkspaceLayout title="Tags">
            <PageHeader
                title="Tags"
                description="Labels on posts. Writers add new ones from the editor; deleting one only takes it off its posts."
                actions={
                    covers(access, 'create') && (
                        <>
                            <ImportDialog url="/app-splash/tags/import" subject="tags" columns={['name']} />
                            <Button onClick={() => setEditing('new')}>
                                <Plus /> New tag
                            </Button>
                        </>
                    )
                }
            />

            <div>
                <SearchFilter
                    value={filters.search}
                    placeholder="Search tags"
                    onSearch={(search) => router.get(url, search ? { search } : {}, { preserveState: true })}
                />
            </div>

            <Card>
                <CardContent className="divide-y p-0">
                    {tags.data.length === 0 && (
                        <p className="px-6 py-10 text-center text-sm text-muted-foreground">No tags match.</p>
                    )}
                    {tags.data.map((tag) => (
                        <div key={tag.id} className="flex items-center gap-3 px-6 py-3">
                            <div className="flex-1">
                                <p className="font-medium">{tag.name}</p>
                                <p className="text-xs text-muted-foreground">
                                    {tag.posts_count} post{tag.posts_count === 1 ? '' : 's'}
                                </p>
                            </div>
                            {!tag.is_active && <Badge variant="outline">Hidden</Badge>}
                            {covers(access, 'modify') && (
                                <Button
                                    size="icon"
                                    variant="ghost"
                                    aria-label={`Edit ${tag.name}`}
                                    onClick={() => setEditing(tag)}
                                >
                                    <Pencil />
                                </Button>
                            )}
                            {covers(access, 'full') && (
                                <ConfirmDialog
                                    trigger={
                                        <Button size="icon" variant="ghost" aria-label={`Delete ${tag.name}`}>
                                            <Trash2 />
                                        </Button>
                                    }
                                    title={`Delete “${tag.name}”?`}
                                    consequence={`It comes off ${tag.posts_count} post${tag.posts_count === 1 ? '' : 's'}. The posts themselves stay.`}
                                    href={`${url}/${tag.id}`}
                                />
                            )}
                        </div>
                    ))}
                </CardContent>
            </Card>

            <Pagination page={tags} />

            {editing && <TagDialog tag={editing === 'new' ? null : editing} onClose={() => setEditing(null)} />}
        </WorkspaceLayout>
    );
}

function TagDialog({ tag, onClose }: { tag: Row | null; onClose: () => void }) {
    const form = useForm({ name: tag?.name ?? '', is_active: tag?.is_active ?? true });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: onClose };

        if (tag) {
            form.put(`${url}/${tag.id}`, options);
        } else {
            form.post(url, options);
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{tag ? 'Edit tag' : 'New tag'}</DialogTitle>
                    </DialogHeader>
                    <Field label="Name" htmlFor="name" error={form.errors.name}>
                        <Input
                            id="name"
                            maxLength={50}
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                            required
                        />
                    </Field>
                    <Label htmlFor="is_active" className="font-normal">
                        <Checkbox
                            id="is_active"
                            checked={form.data.is_active}
                            onCheckedChange={(checked) => form.setData('is_active', checked === true)}
                        />
                        Shown on the blog and offered in the editor
                    </Label>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Save tag
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}
