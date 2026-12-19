import { Link, router, useForm } from '@inertiajs/react';
import { ArrowLeft, Check, ExternalLink, FolderInput, Pencil, Play, Plus, Search, Trash2, Video } from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { Field } from '@/components/field';
import { FolderDialog, FolderList, MoveDialog } from '@/components/library/folders';
import { VisibilityFields, selectClass, type Audience } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { Pagination } from '@/components/pagination';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { cn } from '@/lib/utils';
import { mediaVisibilityLabels, type LibraryFolder, type MediaVisibility, type Paginated } from '@/types';

interface LibraryVideo {
    id: number;
    title: string;
    description: string | null;
    provider: 'youtube' | 'vimeo';
    provider_label: string;
    embed_url: string;
    watch_url: string;
    thumbnail_url: string | null;
    duration: number | null;
    video_folder_id: number | null;
    visibility: MediaVisibility;
    visible_to_type: 'user' | 'admin' | null;
    created_at: string;
}

interface Props {
    videos: Paginated<LibraryVideo>;
    folders: LibraryFolder[];
    current: number | null;
    filters: { search: string | null; folder: number | null; sort: string | null };
    owner: { id: number; name: string } | null;
    remaining: number | null;
    base: string;
    abilities: { create: boolean; import: boolean; modify: boolean; delete: boolean };
}

type Panel =
    | { kind: 'add' }
    | { kind: 'edit'; video: LibraryVideo }
    | { kind: 'watch'; video: LibraryVideo }
    | { kind: 'move' }
    | { kind: 'folder'; folder: LibraryFolder | null };

const sorts = [
    { value: 'newest', label: 'Newest first' },
    { value: 'oldest', label: 'Oldest first' },
    { value: 'name', label: 'Name A–Z' },
];

/** Seconds as somebody would say them: 4:05, or 1:04:05 past an hour. */
function readableDuration(seconds: number) {
    const minutes = Math.floor(seconds / 60);
    const pad = (value: number) => String(value).padStart(2, '0');

    return minutes >= 60
        ? `${Math.floor(minutes / 60)}:${pad(minutes % 60)}:${pad(seconds % 60)}`
        : `${minutes}:${pad(seconds % 60)}`;
}

/** "4:05", "1:04:05" or a plain number of seconds, back into seconds; blank is no duration. */
function parseDuration(value: string): number | null {
    const parts = value.trim().split(':').filter(Boolean).map(Number);

    if (parts.length === 0 || parts.some((part) => !Number.isFinite(part) || part < 0)) {
        return null;
    }

    return parts.reduce((total, part) => total * 60 + part, 0);
}

export default function Videos({ videos, folders, current, filters, owner, remaining, base, abilities }: Props) {
    const isAdmin = base === '/app-splash';
    const listUrl = owner ? `/app-splash/members/${owner.id}/videos` : `${base}/videos`;
    const currentFolder = folders.find((folder) => folder.id === current) ?? null;
    const [selected, setSelected] = useState<number[]>([]);
    const [panel, setPanel] = useState<Panel | null>(null);
    const [search, setSearch] = useState(filters.search ?? '');

    const pageIds = videos.data.map((video) => video.id);
    const allOnPage = pageIds.length > 0 && pageIds.every((id) => selected.includes(id));
    const single = selected.length === 1 ? videos.data.find((video) => video.id === selected[0]) : undefined;

    function browse(changes: Partial<Record<'search' | 'folder' | 'sort', string | number | null>>) {
        const query = { search: filters.search, folder: current, sort: filters.sort, ...changes };
        const data = Object.fromEntries(Object.entries(query).filter(([, value]) => value !== null && value !== ''));

        router.get(listUrl, data, { preserveState: true, preserveScroll: true, replace: true });
    }

    function toggle(id: number) {
        setSelected((ids) => (ids.includes(id) ? ids.filter((other) => other !== id) : [...ids, id]));
    }

    function toggleAll() {
        setSelected((ids) =>
            allOnPage ? ids.filter((id) => !pageIds.includes(id)) : [...new Set([...ids, ...pageIds])],
        );
    }

    const title = owner ? `${owner.name}'s videos` : 'Video library';

    return (
        <WorkspaceLayout title={title}>
            {owner && (
                <Link
                    href={`/app-splash/members/${owner.id}`}
                    className="flex w-fit items-center gap-1 text-sm text-muted-foreground hover:text-foreground"
                >
                    <ArrowLeft className="size-4" /> {owner.name}
                </Link>
            )}

            <PageHeader
                title={title}
                description={
                    owner
                        ? 'Their videos are private to them and stay out of the site library, so this page is the only way in.'
                        : `Links to YouTube and Vimeo, kept as references: nothing is uploaded here.${
                              remaining !== null ? ` You can add ${remaining} more.` : ''
                          }`
                }
                actions={
                    abilities.create && (
                        <Button onClick={() => setPanel({ kind: 'add' })} disabled={remaining === 0}>
                            <Plus /> Add video
                        </Button>
                    )
                }
            />

            <div className="grid gap-6 lg:grid-cols-[14rem_1fr]">
                <FolderList
                    folders={folders}
                    current={current}
                    allLabel="All videos"
                    onBrowse={(folder) => browse({ folder })}
                    onNewFolder={abilities.create ? () => setPanel({ kind: 'folder', folder: null }) : undefined}
                />

                <div className="grid content-start gap-4">
                    <div className="flex flex-wrap items-center gap-2">
                        <form
                            className="relative min-w-48 flex-1"
                            onSubmit={(event) => {
                                event.preventDefault();
                                browse({ search });
                            }}
                        >
                            <Search className="absolute top-2.5 left-2.5 size-4 text-muted-foreground" />
                            <Input
                                value={search}
                                onChange={(event) => setSearch(event.target.value)}
                                placeholder="Search by name"
                                className="pl-8"
                                aria-label="Search videos"
                            />
                        </form>
                        <select
                            value={filters.sort ?? 'newest'}
                            onChange={(event) => browse({ sort: event.target.value })}
                            className={cn(selectClass, 'w-auto')}
                            aria-label="Sort"
                        >
                            {sorts.map((sort) => (
                                <option key={sort.value} value={sort.value}>
                                    {sort.label}
                                </option>
                            ))}
                        </select>
                        {currentFolder && !owner && abilities.modify && (
                            <Button
                                variant="outline"
                                size="sm"
                                onClick={() => setPanel({ kind: 'folder', folder: currentFolder })}
                            >
                                <Pencil /> Folder
                            </Button>
                        )}
                        {currentFolder && !owner && abilities.delete && (
                            <ConfirmDialog
                                trigger={
                                    <Button variant="outline" size="sm">
                                        <Trash2 /> Folder
                                    </Button>
                                }
                                title={`Delete the folder “${currentFolder.name}”?`}
                                consequence="Nothing inside is deleted: its videos move to the library root and its subfolders move up a level."
                                href={`${base}/video-folders/${currentFolder.id}`}
                            />
                        )}
                    </div>

                    <div className="flex min-h-9 flex-wrap items-center gap-2 rounded-md border bg-muted/40 px-3 py-1.5 text-sm">
                        <Label className="font-normal">
                            <Checkbox checked={allOnPage} onCheckedChange={toggleAll} disabled={pageIds.length === 0} />
                            {selected.length > 0 ? `${selected.length} selected` : 'Select all on this page'}
                        </Label>
                        {selected.length > 0 && (
                            <div className="ml-auto flex flex-wrap gap-1">
                                <Button
                                    size="sm"
                                    variant="ghost"
                                    disabled={!single}
                                    onClick={() => single && setPanel({ kind: 'watch', video: single })}
                                >
                                    <Play /> Watch
                                </Button>
                                {abilities.modify && (
                                    <>
                                        <Button
                                            size="sm"
                                            variant="ghost"
                                            disabled={!single}
                                            onClick={() => single && setPanel({ kind: 'edit', video: single })}
                                        >
                                            <Pencil /> Edit
                                        </Button>
                                        <Button size="sm" variant="ghost" onClick={() => setPanel({ kind: 'move' })}>
                                            <FolderInput /> Move
                                        </Button>
                                    </>
                                )}
                                {abilities.delete && (
                                    <ConfirmDialog
                                        trigger={
                                            <Button size="sm" variant="ghost" className="text-destructive">
                                                <Trash2 /> Remove
                                            </Button>
                                        }
                                        title={`Remove ${selected.length} video(s) from the library?`}
                                        consequence="Nothing is deleted at YouTube or Vimeo. A video still used on a page is kept, and you'll be told which."
                                        confirmLabel="Remove"
                                        href={`${base}/videos`}
                                        data={{ ids: selected }}
                                        onSuccess={() => setSelected([])}
                                    />
                                )}
                                <Button size="sm" variant="ghost" onClick={() => setSelected([])}>
                                    Clear
                                </Button>
                            </div>
                        )}
                    </div>

                    {videos.data.length === 0 ? (
                        <div className="rounded-lg border border-dashed p-10 text-center text-sm text-muted-foreground">
                            {filters.search ? 'No videos match that search.' : 'No videos here yet.'}
                        </div>
                    ) : (
                        <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3 xl:grid-cols-4">
                            {videos.data.map((video) => (
                                <VideoTile
                                    key={video.id}
                                    video={video}
                                    selected={selected.includes(video.id)}
                                    onToggle={() => toggle(video.id)}
                                    showVisibility={isAdmin && !owner}
                                />
                            ))}
                        </ul>
                    )}

                    <Pagination page={videos} />
                </div>
            </div>

            {panel?.kind === 'add' && (
                <AddVideoDialog
                    base={base}
                    folders={folders}
                    current={current}
                    isAdmin={isAdmin}
                    onAdded={(id) => setSelected([id])}
                    onClose={() => setPanel(null)}
                />
            )}
            {panel?.kind === 'edit' && (
                <EditVideoDialog
                    video={panel.video}
                    base={base}
                    folders={folders}
                    canChooseVisibility={isAdmin && !owner}
                    onClose={() => setPanel(null)}
                />
            )}
            {panel?.kind === 'watch' && <WatchDialog video={panel.video} onClose={() => setPanel(null)} />}
            {panel?.kind === 'move' && (
                <MoveDialog
                    ids={selected}
                    url={`${base}/video-moves`}
                    noun="video"
                    folders={folders}
                    current={current}
                    onClose={() => setPanel(null)}
                    onMoved={() => setSelected([])}
                />
            )}
            {panel?.kind === 'folder' && (
                <FolderDialog
                    folder={panel.folder}
                    url={`${base}/video-folders`}
                    folders={folders}
                    current={current}
                    isAdmin={isAdmin}
                    onClose={() => setPanel(null)}
                />
            )}
        </WorkspaceLayout>
    );
}

function VideoTile({
    video,
    selected,
    onToggle,
    showVisibility,
}: {
    video: LibraryVideo;
    selected: boolean;
    onToggle: () => void;
    showVisibility: boolean;
}) {
    return (
        <li>
            <button
                type="button"
                onClick={onToggle}
                aria-pressed={selected}
                className={cn(
                    'group grid w-full gap-2 rounded-lg border p-2 text-left text-sm transition-colors hover:border-primary/50',
                    selected && 'border-primary ring-2 ring-primary/30',
                )}
            >
                <div className="relative aspect-video overflow-hidden rounded-md bg-muted">
                    {video.thumbnail_url ? (
                        <img src={video.thumbnail_url} alt="" loading="lazy" className="size-full object-cover" />
                    ) : (
                        <div className="flex size-full flex-col items-center justify-center gap-1 text-muted-foreground">
                            <Video className="size-6" />
                            <span className="text-xs">{video.provider_label}</span>
                        </div>
                    )}
                    <span
                        className={cn(
                            'absolute top-2 left-2 flex size-5 items-center justify-center rounded border bg-background/90 transition-opacity',
                            selected
                                ? 'border-primary bg-primary text-primary-foreground'
                                : 'opacity-0 group-hover:opacity-100',
                        )}
                    >
                        {selected && <Check className="size-3.5" />}
                    </span>
                    {video.duration && (
                        <span className="absolute right-2 bottom-2 rounded bg-black/75 px-1.5 py-0.5 text-xs text-white">
                            {readableDuration(video.duration)}
                        </span>
                    )}
                </div>
                <div className="grid gap-0.5 px-0.5">
                    <span className="truncate font-medium" title={video.title}>
                        {video.title}
                    </span>
                    <span className="flex items-center gap-2 text-xs text-muted-foreground">
                        {video.provider_label}
                        {showVisibility && video.visibility !== 'private' && (
                            <Badge variant="secondary" className="ml-auto px-1 text-[10px]">
                                {mediaVisibilityLabels[video.visibility]}
                            </Badge>
                        )}
                    </span>
                </div>
            </button>
        </li>
    );
}

function AddVideoDialog({
    base,
    folders,
    current,
    isAdmin,
    onAdded,
    onClose,
}: {
    base: string;
    folders: LibraryFolder[];
    current: number | null;
    isAdmin: boolean;
    onAdded: (id: number) => void;
    onClose: () => void;
}) {
    const form = useForm({
        url: '',
        title: '',
        folder_id: current ? String(current) : '',
        visibility: 'private' as MediaVisibility,
        visible_to_type: '' as Audience,
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(`${base}/videos`, {
            preserveScroll: true,
            onSuccess: (page) => {
                const added = (page.flash as Record<string, unknown> | undefined)?.added;

                if (typeof added === 'number') {
                    onAdded(added);
                }

                onClose();
            },
        });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>Add a video</DialogTitle>
                        <DialogDescription>
                            Paste the link from the share button. Only YouTube and Vimeo are accepted, and the player is
                            always built from the video's own id.
                        </DialogDescription>
                    </DialogHeader>
                    <Field label="Link" htmlFor="url" error={form.errors.url}>
                        <Input
                            id="url"
                            type="url"
                            value={form.data.url}
                            onChange={(event) => form.setData('url', event.target.value)}
                            placeholder="https://www.youtube.com/watch?v=…"
                            required
                            autoFocus
                        />
                    </Field>
                    <Field
                        label="Title"
                        htmlFor="title"
                        error={form.errors.title}
                        hint="Optional; you can rename it later."
                    >
                        <Input
                            id="title"
                            value={form.data.title}
                            onChange={(event) => form.setData('title', event.target.value)}
                        />
                    </Field>
                    <Field label="Folder" htmlFor="add_folder" error={form.errors.folder_id}>
                        <select
                            id="add_folder"
                            value={form.data.folder_id}
                            onChange={(event) => form.setData('folder_id', event.target.value)}
                            className={selectClass}
                        >
                            <option value="">Library root</option>
                            {folders.map((folder) => (
                                <option key={folder.id} value={folder.id}>
                                    {folder.label}
                                </option>
                            ))}
                        </select>
                    </Field>
                    {isAdmin && (
                        <VisibilityFields
                            idPrefix="add"
                            noun="video"
                            visibility={form.data.visibility}
                            audience={form.data.visible_to_type}
                            onVisibility={(value) => form.setData('visibility', value)}
                            onAudience={(value) => form.setData('visible_to_type', value)}
                            errors={form.errors}
                        />
                    )}
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Add video
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}

function EditVideoDialog({
    video,
    base,
    folders,
    canChooseVisibility,
    onClose,
}: {
    video: LibraryVideo;
    base: string;
    folders: LibraryFolder[];
    canChooseVisibility: boolean;
    onClose: () => void;
}) {
    const [duration, setDuration] = useState(video.duration ? readableDuration(video.duration) : '');
    const form = useForm({
        title: video.title,
        description: video.description ?? '',
        duration: video.duration ?? '',
        video_folder_id: video.video_folder_id ? String(video.video_folder_id) : '',
        visibility: video.visibility,
        visible_to_type: (video.visible_to_type ?? '') as Audience,
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(`${base}/videos/${video.id}`, { preserveScroll: true, onSuccess: onClose });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>Edit video</DialogTitle>
                        <DialogDescription>
                            The link can't be changed: pages already showing this video would start showing another. Add
                            the new video instead.
                        </DialogDescription>
                    </DialogHeader>
                    <Field label="Title" htmlFor="title" error={form.errors.title}>
                        <Input
                            id="title"
                            value={form.data.title}
                            onChange={(event) => form.setData('title', event.target.value)}
                            required
                        />
                    </Field>
                    <Field label="Description" htmlFor="description" error={form.errors.description}>
                        <Textarea
                            id="description"
                            rows={3}
                            value={form.data.description}
                            onChange={(event) => form.setData('description', event.target.value)}
                        />
                    </Field>
                    <div className="grid gap-4 sm:grid-cols-2">
                        <Field
                            label="Duration"
                            htmlFor="duration"
                            error={form.errors.duration}
                            hint="Minutes and seconds, such as 4:05."
                        >
                            <Input
                                id="duration"
                                value={duration}
                                placeholder="4:05"
                                onChange={(event) => {
                                    setDuration(event.target.value);
                                    form.setData('duration', parseDuration(event.target.value) ?? '');
                                }}
                            />
                        </Field>
                        <Field label="Folder" htmlFor="video_folder_id" error={form.errors.video_folder_id}>
                            <select
                                id="video_folder_id"
                                value={form.data.video_folder_id}
                                onChange={(event) => form.setData('video_folder_id', event.target.value)}
                                className={selectClass}
                            >
                                <option value="">Library root</option>
                                {folders.map((folder) => (
                                    <option key={folder.id} value={folder.id}>
                                        {folder.label}
                                    </option>
                                ))}
                            </select>
                        </Field>
                    </div>
                    {canChooseVisibility && (
                        <VisibilityFields
                            idPrefix="video"
                            noun="video"
                            visibility={form.data.visibility}
                            audience={form.data.visible_to_type}
                            onVisibility={(value) => form.setData('visibility', value)}
                            onAudience={(value) => form.setData('visible_to_type', value)}
                            errors={form.errors}
                        />
                    )}
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Save
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}

function WatchDialog({ video, onClose }: { video: LibraryVideo; onClose: () => void }) {
    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent className="sm:max-w-3xl">
                <DialogHeader>
                    <DialogTitle>{video.title}</DialogTitle>
                    {video.description && <DialogDescription>{video.description}</DialogDescription>}
                </DialogHeader>
                <iframe
                    src={video.embed_url}
                    title={video.title}
                    className="aspect-video w-full rounded-md border-0"
                    loading="lazy"
                    allowFullScreen
                    referrerPolicy="strict-origin-when-cross-origin"
                    allow="accelerometer; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
                />
                <a
                    href={video.watch_url}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="flex w-fit items-center gap-1 text-sm text-muted-foreground underline underline-offset-4"
                >
                    Open on {video.provider_label} <ExternalLink className="size-3.5" />
                </a>
            </DialogContent>
        </Dialog>
    );
}
