import { useForm, usePage } from '@inertiajs/react';
import { ImageIcon, Pencil, Plus, Trash2, X } from 'lucide-react';
import { useState } from 'react';

import { formatDate } from '@/components/activity-list';
import { AnnouncementIcon } from '@/components/announcement-icon';
import { ConfirmDialog } from '@/components/confirm-dialog';
import { DataTable, type TableState } from '@/components/data-table';
import { Field, InputError } from '@/components/field';
import { ImagePicker } from '@/components/library/media-picker';
import { selectClass } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { cn } from '@/lib/utils';
import { covers, type Paginated, type SharedProps } from '@/types';

type Layout = 'stacked' | 'split';

interface Row {
    id: number;
    title: string | null;
    label: string;
    body: string | null;
    image: { id: number; title: string; url: string } | null;
    icon: string | null;
    link_url: string | null;
    link_label: string | null;
    show_newsletter: boolean;
    layout: Layout;
    starts_at: string | null;
    ends_at: string | null;
    starts_on: string | null;
    ends_on: string | null;
    is_active: boolean;
    is_live: boolean;
}

const url = '/app-splash/announcements';

export default function Announcements({
    announcements,
    currentId,
    icons,
    layouts,
    table,
}: {
    announcements: Paginated<Row>;
    currentId: number | null;
    icons: string[];
    layouts: { value: Layout; label: string; description: string }[];
    table: TableState;
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const access = gates['content.announcements'];
    const [editing, setEditing] = useState<Row | 'new' | null>(null);

    return (
        <WorkspaceLayout title="Announcements">
            <PageHeader
                title="Announcements"
                description="The popup on the public pages. Only the newest live one is shown; older ones are history, not a queue."
                actions={
                    covers(access, 'create') && (
                        <Button onClick={() => setEditing('new')}>
                            <Plus /> New announcement
                        </Button>
                    )
                }
            />

            <DataTable
                table={table}
                page={announcements}
                url={url}
                filters={{}}
                subject="announcements"
                empty="No announcements yet. Without one, the popup is the newsletter sign-up."
                cell={(row, column) => {
                    switch (column) {
                        case 'title':
                            return (
                                <div className="flex items-center gap-3">
                                    {row.image ? (
                                        <img src={row.image.url} alt="" className="size-10 rounded object-cover" />
                                    ) : row.icon ? (
                                        <span className="flex size-10 items-center justify-center rounded bg-primary/10 text-primary">
                                            <AnnouncementIcon name={row.icon} className="size-5" />
                                        </span>
                                    ) : null}
                                    <div>
                                        <p className="font-medium">{row.label}</p>
                                        {row.id === currentId && (
                                            <p className="text-xs text-emerald-600">Showing now</p>
                                        )}
                                    </div>
                                </div>
                            );
                        case 'show_newsletter':
                            return row.show_newsletter ? 'Yes' : 'No';
                        case 'starts_at':
                            return (
                                <span className="text-muted-foreground">
                                    {row.starts_at ? formatDate(row.starts_at) : 'Now'} –{' '}
                                    {row.ends_at ? formatDate(row.ends_at) : 'until replaced'}
                                </span>
                            );
                        case 'is_active':
                            return (
                                <div className="flex flex-wrap items-center gap-2">
                                    <Badge variant={row.is_live ? 'secondary' : 'outline'}>
                                        {row.is_live ? 'Live' : row.is_active ? 'Scheduled or ended' : 'Off'}
                                    </Badge>
                                    {covers(access, 'modify') && (
                                        <Button size="sm" variant="outline" onClick={() => setEditing(row)}>
                                            <Pencil /> Edit
                                        </Button>
                                    )}
                                    {covers(access, 'full') && (
                                        <ConfirmDialog
                                            trigger={
                                                <Button size="sm" variant="outline">
                                                    <Trash2 /> Delete
                                                </Button>
                                            }
                                            title={`Delete ${row.label}?`}
                                            consequence="It comes off the site at once, and its picture is released so the library can delete it."
                                            href={`${url}/${row.id}`}
                                        />
                                    )}
                                </div>
                            );
                        default:
                            return null;
                    }
                }}
            />

            {editing && (
                <AnnouncementDialog
                    key={editing === 'new' ? 'new' : editing.id}
                    announcement={editing === 'new' ? null : editing}
                    icons={icons}
                    layouts={layouts}
                    onClose={() => setEditing(null)}
                />
            )}
        </WorkspaceLayout>
    );
}

function AnnouncementDialog({
    announcement,
    icons,
    layouts,
    onClose,
}: {
    announcement: Row | null;
    icons: string[];
    layouts: { value: Layout; label: string; description: string }[];
    onClose: () => void;
}) {
    const [picking, setPicking] = useState(false);
    const [image, setImage] = useState(announcement?.image ?? null);
    const form = useForm({
        title: announcement?.title ?? '',
        body: announcement?.body ?? '',
        media: announcement?.icon && !announcement.image ? 'icon' : 'image',
        image_id: announcement?.image?.id ?? (null as number | null),
        icon: announcement?.icon ?? '',
        link_url: announcement?.link_url ?? '',
        link_label: announcement?.link_label ?? '',
        show_newsletter: announcement?.show_newsletter ?? true,
        layout: announcement?.layout ?? ('stacked' as Layout),
        starts_on: announcement?.starts_on ?? '',
        ends_on: announcement?.ends_on ?? '',
        is_active: announcement?.is_active ?? true,
    });

    function submit(event: React.FormEvent) {
        event.preventDefault();
        const options = { preserveScroll: true, onSuccess: onClose };

        if (announcement) {
            form.put(`${url}/${announcement.id}`, options);
        } else {
            form.post(url, options);
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent className="max-h-[90svh] overflow-y-auto sm:max-w-2xl">
                <DialogHeader>
                    <DialogTitle>{announcement ? 'Edit the announcement' : 'New announcement'}</DialogTitle>
                    <DialogDescription>
                        A picture alone is a promo. Add copy, a link or the sign-up form to say more.
                    </DialogDescription>
                </DialogHeader>

                <form onSubmit={submit} className="grid gap-4">
                    <Field label="Title" htmlFor="title" error={form.errors.title}>
                        <Input
                            id="title"
                            value={form.data.title}
                            onChange={(e) => form.setData('title', e.target.value)}
                        />
                    </Field>
                    <Field
                        label="Copy"
                        htmlFor="body"
                        error={form.errors.body}
                        hint="Plain text, up to 1,000 characters."
                    >
                        <Textarea
                            id="body"
                            rows={3}
                            value={form.data.body}
                            onChange={(e) => form.setData('body', e.target.value)}
                        />
                    </Field>

                    <div className="grid gap-2">
                        <Label>Beside the copy</Label>
                        <div className="flex gap-2">
                            {(['image', 'icon'] as const).map((media) => (
                                <Button
                                    key={media}
                                    type="button"
                                    size="sm"
                                    variant={form.data.media === media ? 'default' : 'outline'}
                                    onClick={() => form.setData('media', media)}
                                >
                                    {media === 'image' ? 'A picture' : 'An icon'}
                                </Button>
                            ))}
                        </div>
                    </div>

                    {form.data.media === 'image' ? (
                        <div className="grid gap-2">
                            {image && (
                                <div className="relative w-48">
                                    <img
                                        src={image.url}
                                        alt=""
                                        className="aspect-video w-full rounded-md border object-cover"
                                    />
                                    <button
                                        type="button"
                                        aria-label="Remove the picture"
                                        className="absolute top-1 right-1 rounded bg-background/80 p-1"
                                        onClick={() => {
                                            setImage(null);
                                            form.setData('image_id', null);
                                        }}
                                    >
                                        <X className="size-4" />
                                    </button>
                                </div>
                            )}
                            <div>
                                <Button type="button" variant="outline" size="sm" onClick={() => setPicking(true)}>
                                    <ImageIcon /> {image ? 'Change the picture' : 'Choose a picture'}
                                </Button>
                            </div>
                            <InputError message={form.errors.image_id} />
                            <ImagePicker
                                open={picking}
                                onOpenChange={setPicking}
                                onPick={(picked) => {
                                    setImage({ id: picked.id, title: picked.title, url: picked.url });
                                    form.setData('image_id', picked.id);
                                }}
                            />
                        </div>
                    ) : (
                        <div className="grid gap-2">
                            <div className="flex flex-wrap gap-2">
                                {icons.map((icon) => (
                                    <button
                                        key={icon}
                                        type="button"
                                        aria-label={icon}
                                        onClick={() => form.setData('icon', icon)}
                                        className={cn(
                                            'flex size-10 items-center justify-center rounded-md border',
                                            form.data.icon === icon
                                                ? 'border-primary bg-primary/10 text-primary'
                                                : 'hover:bg-muted',
                                        )}
                                    >
                                        <AnnouncementIcon name={icon} className="size-5" />
                                    </button>
                                ))}
                            </div>
                            <InputError message={form.errors.icon} />
                        </div>
                    )}

                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field label="Link" htmlFor="link_url" error={form.errors.link_url}>
                            <Input
                                id="link_url"
                                type="url"
                                placeholder="https://"
                                value={form.data.link_url}
                                onChange={(e) => form.setData('link_url', e.target.value)}
                            />
                        </Field>
                        <Field
                            label="Button label"
                            htmlFor="link_label"
                            error={form.errors.link_label}
                            hint="Optional."
                        >
                            <Input
                                id="link_label"
                                value={form.data.link_label}
                                onChange={(e) => form.setData('link_label', e.target.value)}
                            />
                        </Field>
                        <Field
                            label="First day"
                            htmlFor="starts_on"
                            error={form.errors.starts_on}
                            hint="Empty starts now."
                        >
                            <Input
                                id="starts_on"
                                type="date"
                                value={form.data.starts_on}
                                onChange={(e) => form.setData('starts_on', e.target.value)}
                            />
                        </Field>
                        <Field
                            label="Last day"
                            htmlFor="ends_on"
                            error={form.errors.ends_on}
                            hint="Empty runs until replaced."
                        >
                            <Input
                                id="ends_on"
                                type="date"
                                value={form.data.ends_on}
                                onChange={(e) => form.setData('ends_on', e.target.value)}
                            />
                        </Field>
                        <Field label="Layout" htmlFor="layout" error={form.errors.layout}>
                            <select
                                id="layout"
                                className={selectClass}
                                value={form.data.layout}
                                onChange={(e) => form.setData('layout', e.target.value as Layout)}
                            >
                                {layouts.map((layout) => (
                                    <option key={layout.value} value={layout.value}>
                                        {layout.label}: {layout.description}
                                    </option>
                                ))}
                            </select>
                        </Field>
                    </div>

                    <Label htmlFor="show_newsletter" className="font-normal">
                        <Checkbox
                            id="show_newsletter"
                            checked={form.data.show_newsletter}
                            onCheckedChange={(checked) => form.setData('show_newsletter', checked === true)}
                        />
                        Include the newsletter sign-up form
                    </Label>
                    <Label htmlFor="is_active" className="font-normal">
                        <Checkbox
                            id="is_active"
                            checked={form.data.is_active}
                            onCheckedChange={(checked) => form.setData('is_active', checked === true)}
                        />
                        Switched on
                    </Label>

                    <div className="flex justify-end gap-2">
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Save
                        </Button>
                    </div>
                </form>
            </DialogContent>
        </Dialog>
    );
}
