import { Link, router, useForm } from '@inertiajs/react';
import {
    ArrowLeft,
    Check,
    Crop,
    Folder,
    FolderInput,
    FolderOpen,
    FolderPlus,
    FolderUp,
    Images as ImagesIcon,
    Pencil,
    Search,
    Trash2,
    Upload,
} from 'lucide-react';
import { useState, type FormEvent } from 'react';

import { ConfirmDialog } from '@/components/confirm-dialog';
import { Field } from '@/components/field';
import type { UploadTally } from '@/components/library/batches';
import { CropDialog } from '@/components/library/crop-dialog';
import { UploadDialog } from '@/components/library/upload-dialog';
import { VisibilityFields, selectClass, type Audience } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { Pagination } from '@/components/pagination';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { cn } from '@/lib/utils';
import { mediaVisibilityLabels, type LibraryFolder, type LibraryImage, type Paginated } from '@/types';

interface Props {
    images: Paginated<LibraryImage>;
    folders: LibraryFolder[];
    current: number | null;
    filters: { search: string | null; folder: number | null; sort: string | null };
    owner: { id: number; name: string } | null;
    remaining: number | null;
    maxSize: number;
    base: string;
    abilities: { upload: boolean; import: boolean; modify: boolean; delete: boolean };
}

type Panel =
    | { kind: 'upload' | 'import' }
    | { kind: 'edit'; image: LibraryImage }
    | { kind: 'crop'; image: LibraryImage }
    | { kind: 'move' }
    | { kind: 'folder'; folder: LibraryFolder | null };

const sorts = [
    { value: 'newest', label: 'Newest first' },
    { value: 'oldest', label: 'Oldest first' },
    { value: 'name', label: 'Name A–Z' },
    { value: 'largest', label: 'Largest first' },
];

function readableSize(bytes: number) {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;

    return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export default function Images({
    images,
    folders,
    current,
    filters,
    owner,
    remaining,
    maxSize,
    base,
    abilities,
}: Props) {
    const isAdmin = base === '/app-splash';
    const listUrl = owner ? `/app-splash/members/${owner.id}/images` : `${base}/images`;
    const currentFolder = folders.find((folder) => folder.id === current) ?? null;
    const [selected, setSelected] = useState<number[]>([]);
    const [panel, setPanel] = useState<Panel | null>(null);
    const [search, setSearch] = useState(filters.search ?? '');

    const pageIds = images.data.map((image) => image.id);
    const allOnPage = pageIds.length > 0 && pageIds.every((id) => selected.includes(id));
    const chosen = images.data.filter((image) => selected.includes(image.id));
    const single = selected.length === 1 ? chosen[0] : undefined;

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

    function uploaded(tally: UploadTally) {
        setSelected(tally.stored);

        // An import that brought in one folder opens it: the images are in there, not here...
        if (tally.folders.length === 1) {
            browse({ folder: tally.folders[0] });
        }
    }

    const title = owner ? `${owner.name}'s images` : 'Image library';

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
                        ? 'Their uploads are private to them and stay out of the site library, so this page is the only way in.'
                        : `Renaming or cropping never changes an image's address, so pages using it keep working.${
                              remaining !== null ? ` You can add ${remaining} more.` : ''
                          }`
                }
                actions={
                    <>
                        {abilities.import && (
                            <Button variant="outline" onClick={() => setPanel({ kind: 'import' })}>
                                <FolderUp /> Import folders
                            </Button>
                        )}
                        {abilities.upload && (
                            <Button onClick={() => setPanel({ kind: 'upload' })} disabled={remaining === 0}>
                                <Upload /> Upload
                            </Button>
                        )}
                    </>
                }
            />

            <div className="grid gap-6 lg:grid-cols-[14rem_1fr]">
                <aside className="grid content-start gap-1 text-sm">
                    <FolderLink active={current === null} depth={0} onClick={() => browse({ folder: null })}>
                        <ImagesIcon className="size-4" /> All images
                    </FolderLink>
                    {folders.map((folder) => (
                        <FolderLink
                            key={folder.id}
                            active={folder.id === current}
                            depth={folder.label.match(/— /g)?.length ?? 0}
                            onClick={() => browse({ folder: folder.id })}
                        >
                            {folder.id === current ? <FolderOpen className="size-4" /> : <Folder className="size-4" />}
                            <span className="truncate">{folder.name}</span>
                            {folder.shared && (
                                <Badge variant="outline" className="ml-auto px-1 text-[10px]">
                                    Shared
                                </Badge>
                            )}
                        </FolderLink>
                    ))}
                    {abilities.upload && (
                        <Button
                            variant="ghost"
                            size="sm"
                            className="mt-2 justify-start"
                            onClick={() => setPanel({ kind: 'folder', folder: null })}
                        >
                            <FolderPlus /> New folder
                        </Button>
                    )}
                </aside>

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
                                aria-label="Search images"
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
                                consequence="Nothing inside is deleted: its images move to the library root and its subfolders move up a level."
                                href={`${base}/image-folders/${currentFolder.id}`}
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
                                {abilities.modify && (
                                    <>
                                        <Button
                                            size="sm"
                                            variant="ghost"
                                            disabled={!single}
                                            onClick={() => single && setPanel({ kind: 'edit', image: single })}
                                        >
                                            <Pencil /> Edit
                                        </Button>
                                        <Button
                                            size="sm"
                                            variant="ghost"
                                            disabled={!single?.can_crop}
                                            onClick={() => single && setPanel({ kind: 'crop', image: single })}
                                        >
                                            <Crop /> Crop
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
                                                <Trash2 /> Delete
                                            </Button>
                                        }
                                        title={`Delete ${selected.length} image(s)?`}
                                        consequence="The files are removed for good. An image still used on a page is kept, and you'll be told which."
                                        href={`${base}/images`}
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

                    {images.data.length === 0 ? (
                        <div className="rounded-lg border border-dashed p-10 text-center text-sm text-muted-foreground">
                            {filters.search ? 'No images match that search.' : 'No images here yet.'}
                        </div>
                    ) : (
                        <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3 xl:grid-cols-4">
                            {images.data.map((image) => (
                                <ImageTile
                                    key={image.id}
                                    image={image}
                                    selected={selected.includes(image.id)}
                                    onToggle={() => toggle(image.id)}
                                    showVisibility={isAdmin && !owner}
                                />
                            ))}
                        </ul>
                    )}

                    <Pagination page={images} />
                </div>
            </div>

            {(panel?.kind === 'upload' || panel?.kind === 'import') && (
                <UploadDialog
                    mode={panel.kind}
                    base={base}
                    folders={folders}
                    currentFolder={current}
                    maxSize={maxSize}
                    remaining={remaining}
                    isAdmin={isAdmin}
                    onDone={uploaded}
                    onClose={() => setPanel(null)}
                />
            )}
            {panel?.kind === 'edit' && (
                <EditImageDialog
                    image={panel.image}
                    base={base}
                    folders={folders}
                    canChooseVisibility={isAdmin && !owner}
                    onClose={() => setPanel(null)}
                />
            )}
            {panel?.kind === 'crop' && <CropDialog image={panel.image} base={base} onClose={() => setPanel(null)} />}
            {panel?.kind === 'move' && (
                <MoveDialog
                    ids={selected}
                    base={base}
                    folders={folders}
                    current={current}
                    onClose={() => setPanel(null)}
                    onMoved={() => setSelected([])}
                />
            )}
            {panel?.kind === 'folder' && (
                <FolderDialog
                    folder={panel.folder}
                    base={base}
                    folders={folders}
                    current={current}
                    isAdmin={isAdmin}
                    onClose={() => setPanel(null)}
                />
            )}
        </WorkspaceLayout>
    );
}

function FolderLink({
    active,
    depth,
    onClick,
    children,
}: {
    active: boolean;
    depth: number;
    onClick: () => void;
    children: React.ReactNode;
}) {
    return (
        <button
            type="button"
            onClick={onClick}
            style={{ paddingLeft: `${0.75 + depth * 0.875}rem` }}
            className={cn(
                'flex items-center gap-2 rounded-md py-1.5 pr-2 text-left hover:bg-accent',
                active && 'bg-accent font-medium',
            )}
        >
            {children}
        </button>
    );
}

function ImageTile({
    image,
    selected,
    onToggle,
    showVisibility,
}: {
    image: LibraryImage;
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
                <div className="relative aspect-[4/3] overflow-hidden rounded-md bg-muted">
                    <img
                        src={image.preview_url}
                        alt={image.alt_text ?? image.title}
                        loading="lazy"
                        className="size-full object-cover"
                    />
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
                </div>
                <div className="grid gap-0.5 px-0.5">
                    <span className="truncate font-medium" title={image.title}>
                        {image.title}
                    </span>
                    <span className="flex items-center gap-2 text-xs text-muted-foreground">
                        {image.width && image.height ? `${image.width} × ${image.height}` : image.mime_type}
                        <span>·</span>
                        {readableSize(image.size)}
                        {showVisibility && image.visibility !== 'private' && (
                            <Badge variant="secondary" className="ml-auto px-1 text-[10px]">
                                {mediaVisibilityLabels[image.visibility]}
                            </Badge>
                        )}
                    </span>
                </div>
            </button>
        </li>
    );
}

function EditImageDialog({
    image,
    base,
    folders,
    canChooseVisibility,
    onClose,
}: {
    image: LibraryImage;
    base: string;
    folders: LibraryFolder[];
    canChooseVisibility: boolean;
    onClose: () => void;
}) {
    const form = useForm({
        title: image.title,
        alt_text: image.alt_text ?? '',
        image_folder_id: image.image_folder_id ? String(image.image_folder_id) : '',
        visibility: image.visibility,
        visible_to_type: (image.visible_to_type ?? '') as Audience,
    });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.put(`${base}/images/${image.id}`, { preserveScroll: true, onSuccess: onClose });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>Edit image</DialogTitle>
                    </DialogHeader>
                    <img
                        src={image.preview_url}
                        alt=""
                        className="max-h-48 w-full rounded-md bg-muted object-contain"
                    />
                    <Field label="Title" htmlFor="title" error={form.errors.title} hint="Its address stays the same.">
                        <Input
                            id="title"
                            value={form.data.title}
                            onChange={(event) => form.setData('title', event.target.value)}
                            required
                        />
                    </Field>
                    <Field
                        label="Alt text"
                        htmlFor="alt_text"
                        error={form.errors.alt_text}
                        hint="What the picture shows, for anyone who can't see it."
                    >
                        <Input
                            id="alt_text"
                            value={form.data.alt_text}
                            onChange={(event) => form.setData('alt_text', event.target.value)}
                        />
                    </Field>
                    <Field label="Folder" htmlFor="image_folder_id" error={form.errors.image_folder_id}>
                        <select
                            id="image_folder_id"
                            value={form.data.image_folder_id}
                            onChange={(event) => form.setData('image_folder_id', event.target.value)}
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
                    {canChooseVisibility && (
                        <VisibilityFields
                            idPrefix="image"
                            noun="image"
                            visibility={form.data.visibility}
                            audience={form.data.visible_to_type}
                            onVisibility={(value) => form.setData('visibility', value)}
                            onAudience={(value) => form.setData('visible_to_type', value)}
                            errors={form.errors}
                        />
                    )}
                    <a
                        href={image.url}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="text-xs break-all text-muted-foreground underline"
                    >
                        {image.url}
                    </a>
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

function MoveDialog({
    ids,
    base,
    folders,
    current,
    onClose,
    onMoved,
}: {
    ids: number[];
    base: string;
    folders: LibraryFolder[];
    current: number | null;
    onClose: () => void;
    onMoved: () => void;
}) {
    const form = useForm({ ids, folder_id: current ? String(current) : '' });

    function submit(event: FormEvent) {
        event.preventDefault();
        form.post(`${base}/image-moves`, {
            preserveScroll: true,
            onSuccess: () => {
                onMoved();
                onClose();
            },
        });
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>Move {ids.length} image(s)</DialogTitle>
                    </DialogHeader>
                    <Field label="Move to" htmlFor="folder_id" error={form.errors.folder_id}>
                        <select
                            id="folder_id"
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
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onClose}>
                            Cancel
                        </Button>
                        <Button type="submit" disabled={form.processing}>
                            Move
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}

function FolderDialog({
    folder,
    base,
    folders,
    current,
    isAdmin,
    onClose,
}: {
    folder: LibraryFolder | null;
    base: string;
    folders: LibraryFolder[];
    current: number | null;
    isAdmin: boolean;
    onClose: () => void;
}) {
    const currentFolder = folders.find((candidate) => candidate.id === current);
    const form = useForm({
        name: folder?.name ?? '',
        parent_id: folder ? '' : current ? String(current) : '',
        shared: folder?.shared ?? currentFolder?.shared ?? false,
        visibility: folder?.visibility ?? 'private',
        visible_to_type: (folder?.visible_to_type ?? '') as Audience,
    });
    const parents = folders.filter((candidate) => candidate.shared === form.data.shared);

    function submit(event: FormEvent) {
        event.preventDefault();

        if (folder) {
            form.put(`${base}/image-folders/${folder.id}`, { preserveScroll: true, onSuccess: onClose });
        } else {
            form.post(`${base}/image-folders`, { onSuccess: onClose });
        }
    }

    return (
        <Dialog open onOpenChange={(open) => !open && onClose()}>
            <DialogContent>
                <form onSubmit={submit} className="grid gap-5">
                    <DialogHeader>
                        <DialogTitle>{folder ? 'Edit folder' : 'New folder'}</DialogTitle>
                    </DialogHeader>
                    <Field label="Name" htmlFor="folder_name" error={form.errors.name}>
                        <Input
                            id="folder_name"
                            value={form.data.name}
                            onChange={(event) => form.setData('name', event.target.value)}
                            required
                        />
                    </Field>
                    {!folder && isAdmin && (
                        <Label className="font-normal">
                            <Checkbox
                                checked={form.data.shared}
                                onCheckedChange={(checked) =>
                                    form.setData({ ...form.data, shared: checked === true, parent_id: '' })
                                }
                            />
                            Shared: owned by the site rather than by me
                        </Label>
                    )}
                    {!folder && (
                        <Field label="Inside" htmlFor="parent_id" error={form.errors.parent_id}>
                            <select
                                id="parent_id"
                                value={form.data.parent_id}
                                onChange={(event) => form.setData('parent_id', event.target.value)}
                                className={selectClass}
                            >
                                <option value="">Library root</option>
                                {parents.map((candidate) => (
                                    <option key={candidate.id} value={candidate.id}>
                                        {candidate.label}
                                    </option>
                                ))}
                            </select>
                        </Field>
                    )}
                    {isAdmin && (
                        <VisibilityFields
                            idPrefix="folder"
                            noun="folder"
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
