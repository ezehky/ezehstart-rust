import { router } from '@inertiajs/react';
import {
    ArrowDown,
    ArrowUp,
    Code,
    Columns2,
    Eye,
    Heading,
    ImageIcon,
    Layers,
    Minus,
    MousePointerClick,
    Newspaper,
    Share2,
    Sparkles,
    BadgeCheck,
    Pilcrow,
    Plus,
    Space,
    Trash2,
} from 'lucide-react';
import { useState, type ReactNode } from 'react';

import { ImagePicker } from '@/components/library/media-picker';
import { selectClass } from '@/components/library/visibility-fields';
import { RichTextEditor } from '@/components/rich-text-editor';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';

export type Align = 'left' | 'center' | 'right';

type Keyed = { id?: string };

export type Block = Keyed &
    (
        | { type: 'heading'; data: { text: string; level: 'h1' | 'h2' | 'h3'; align: Align; color: string | null } }
        | { type: 'paragraph'; data: { html: string; align: Align; color: string | null } }
        | {
              type: 'button';
              data: {
                  text: string;
                  url: string;
                  align: Align;
                  background: string | null;
                  color: string | null;
                  radius: number;
              };
          }
        | { type: 'divider'; data: { color: string | null; thickness: number } }
        | { type: 'spacer'; data: { height: number } }
        | {
              type: 'image';
              data: { image_id: number | null; alt: string; link_url: string; width: number; align: Align };
          }
        | { type: 'html'; data: { html: string } }
        | {
              type: 'posts';
              data: CardOptions & {
                  mode: 'latest' | 'specific' | 'category' | 'tag';
                  post_id: number | null;
                  category_id: number | null;
                  tag_id: number | null;
              };
          }
        | { type: 'related'; data: CardOptions & { post_id: number | null; heading: string } }
        | {
              type: 'logo';
              data: { variant: 'logo' | 'logo_dark' | 'favicon'; width: number; align: Align; link_url: string };
          }
        | {
              type: 'socials';
              data: {
                  source: 'site' | 'custom';
                  links: SocialLink[];
                  style: 'icons' | 'text';
                  variant: 'colour' | 'white' | 'black';
                  size: number;
                  align: Align;
              };
          }
        | { type: 'columns'; data: { columns: EmailContent[] } }
        | { type: 'section'; data: { email_section_id: number | null } }
    );

export interface EmailContent {
    blocks: Block[];
}

export interface EmailDesign {
    background: string;
    content_background: string;
    text_color: string;
    brand: string;
    width: number;
    font: 'sans' | 'serif' | 'mono';
    accent_bar: boolean;
}

type CardLayout = 'list' | 'featured' | 'grid2' | 'grid3';

interface CardOptions {
    limit: number;
    layout: CardLayout;
    show_image: boolean;
    show_excerpt: boolean;
    show_date: boolean;
    button_text: string;
}

interface SocialLink {
    platform: string | null;
    label: string;
    url: string;
}

type Choice = { id: number; name: string };

export interface EditorProps {
    posts: { id: number; title: string }[];
    categories: Choice[];
    tags: Choice[];
    platforms: { value: string; label: string }[];
    branding: { logo: boolean; logo_dark: boolean; favicon: boolean; socials: number };
    sections: { id: number; name: string; section_type: string; type_label: string; is_default: boolean }[];
    sectionTypes: { value: string; label: string }[];
    images: Record<string, { title: string; url: string }>;
    variables: { token: string; label: string }[];
    defaultDesign: EmailDesign;
}

type BlockType = Block['type'];

const kinds: { type: BlockType; label: string; icon: typeof Heading }[] = [
    { type: 'heading', label: 'Heading', icon: Heading },
    { type: 'paragraph', label: 'Text', icon: Pilcrow },
    { type: 'button', label: 'Button', icon: MousePointerClick },
    { type: 'image', label: 'Image', icon: ImageIcon },
    { type: 'divider', label: 'Divider', icon: Minus },
    { type: 'spacer', label: 'Spacer', icon: Space },
    { type: 'posts', label: 'Posts', icon: Newspaper },
    { type: 'related', label: 'Related posts', icon: Sparkles },
    { type: 'logo', label: 'Logo', icon: BadgeCheck },
    { type: 'socials', label: 'Social links', icon: Share2 },
    { type: 'columns', label: 'Columns', icon: Columns2 },
    { type: 'section', label: 'Saved section', icon: Layers },
    { type: 'html', label: 'HTML', icon: Code },
];

const key = () => Math.random().toString(36).slice(2);

/** Gives every block a key for React, so a moved text block keeps its own editor. */
export function withKeys(content: EmailContent): EmailContent {
    return {
        blocks: content.blocks.map((block) =>
            block.type === 'columns'
                ? { ...block, id: block.id ?? key(), data: { columns: block.data.columns.map(withKeys) } }
                : { ...block, id: block.id ?? key() },
        ),
    };
}

function blank(type: BlockType): Block {
    return { ...emptyBlock(type), id: key() };
}

function emptyBlock(type: BlockType): Block {
    switch (type) {
        case 'heading':
            return { type, data: { text: 'A heading', level: 'h2', align: 'left', color: null } };
        case 'paragraph':
            return { type, data: { html: '<p></p>', align: 'left', color: null } };
        case 'button':
            return {
                type,
                data: { text: 'Read more', url: 'https://', align: 'center', background: null, color: null, radius: 6 },
            };
        case 'image':
            return { type, data: { image_id: null, alt: '', link_url: '', width: 100, align: 'center' } };
        case 'divider':
            return { type, data: { color: null, thickness: 1 } };
        case 'spacer':
            return { type, data: { height: 24 } };
        case 'posts':
            return {
                type,
                data: {
                    mode: 'latest',
                    post_id: null,
                    category_id: null,
                    tag_id: null,
                    limit: 3,
                    layout: 'list',
                    show_image: true,
                    show_excerpt: true,
                    show_date: false,
                    button_text: '',
                },
            };
        case 'related':
            return {
                type,
                data: {
                    post_id: null,
                    heading: 'You may also like',
                    limit: 3,
                    layout: 'grid3',
                    show_image: true,
                    show_excerpt: false,
                    show_date: false,
                    button_text: '',
                },
            };
        case 'logo':
            return { type, data: { variant: 'logo', width: 160, align: 'center', link_url: '' } };
        case 'socials':
            return {
                type,
                data: { source: 'site', links: [], style: 'icons', variant: 'colour', size: 28, align: 'center' },
            };
        case 'columns':
            return { type, data: { columns: [{ blocks: [] }, { blocks: [] }] } };
        case 'section':
            return { type, data: { email_section_id: null } };
        case 'html':
            return { type, data: { html: '' } };
    }
}

/** The content as the server reads it: JSON text, sent with the form. */
export function serialize(value: EmailContent | EmailDesign) {
    return JSON.stringify(value, (name, field: unknown) => (name === 'id' ? undefined : field));
}

/**
 * The block editor shared by campaigns, templates and sections. It keeps the content in the
 * shape the server stores, so what is saved is exactly what is edited; the server cleans it
 * again before storing.
 */
export function EmailBuilder({
    content,
    onChange,
    editor,
    allowSections = true,
    error,
}: {
    content: EmailContent;
    onChange: (content: EmailContent) => void;
    editor: EditorProps;
    allowSections?: boolean;
    error?: string;
}) {
    const [images, setImages] = useState(editor.images);

    return (
        <div className="grid gap-3">
            <BlockList
                content={content}
                onChange={onChange}
                editor={editor}
                images={images}
                onImage={(id, image) => setImages((current) => ({ ...current, [id]: image }))}
                allowColumns
                allowSections={allowSections}
            />
            {error && <p className="text-sm text-destructive">{error}</p>}
        </div>
    );
}

function BlockList({
    content,
    onChange,
    editor,
    images,
    onImage,
    allowColumns,
    allowSections,
}: {
    content: EmailContent;
    onChange: (content: EmailContent) => void;
    editor: EditorProps;
    images: EditorProps['images'];
    onImage: (id: number, image: { title: string; url: string }) => void;
    allowColumns: boolean;
    allowSections: boolean;
}) {
    const blocks = content.blocks;
    const set = (next: Block[]) => onChange({ blocks: next });
    const move = (index: number, by: number) => {
        const next = [...blocks];
        const [block] = next.splice(index, 1);
        next.splice(index + by, 0, block);
        set(next);
    };
    const offered = kinds.filter(
        (kind) => (allowColumns || kind.type !== 'columns') && (allowSections || kind.type !== 'section'),
    );

    return (
        <div className="grid gap-3">
            {blocks.length === 0 && (
                <p className="rounded-md border border-dashed p-6 text-center text-sm text-muted-foreground">
                    Nothing here yet. Add a block below.
                </p>
            )}
            {blocks.map((block, index) => {
                const kind = kinds.find((kind) => kind.type === block.type)!;

                return (
                    <div key={block.id ?? index} className="rounded-lg border bg-card">
                        <div className="flex items-center justify-between gap-2 border-b px-3 py-1.5">
                            <span className="flex items-center gap-2 text-sm font-medium">
                                <kind.icon className="size-4 text-muted-foreground" /> {kind.label}
                            </span>
                            <div className="flex gap-1">
                                <Button
                                    type="button"
                                    size="icon"
                                    variant="ghost"
                                    aria-label="Move up"
                                    disabled={index === 0}
                                    onClick={() => move(index, -1)}
                                >
                                    <ArrowUp />
                                </Button>
                                <Button
                                    type="button"
                                    size="icon"
                                    variant="ghost"
                                    aria-label="Move down"
                                    disabled={index === blocks.length - 1}
                                    onClick={() => move(index, 1)}
                                >
                                    <ArrowDown />
                                </Button>
                                <Button
                                    type="button"
                                    size="icon"
                                    variant="ghost"
                                    aria-label="Remove the block"
                                    onClick={() => set(blocks.filter((_, other) => other !== index))}
                                >
                                    <Trash2 />
                                </Button>
                            </div>
                        </div>
                        <div className="p-3">
                            <BlockFields
                                block={block}
                                onChange={(next) => set(blocks.map((other, at) => (at === index ? next : other)))}
                                editor={editor}
                                images={images}
                                onImage={onImage}
                                allowSections={allowSections}
                            />
                        </div>
                    </div>
                );
            })}
            <div className="flex flex-wrap gap-2">
                {offered.map((kind) => (
                    <Button
                        key={kind.type}
                        type="button"
                        size="sm"
                        variant="outline"
                        onClick={() => set([...blocks, blank(kind.type)])}
                    >
                        <Plus /> {kind.label}
                    </Button>
                ))}
            </div>
        </div>
    );
}

function AlignPicker({ value, onChange }: { value: Align; onChange: (align: Align) => void }) {
    return (
        <div className="flex gap-1">
            {(['left', 'center', 'right'] as const).map((align) => (
                <Button
                    key={align}
                    type="button"
                    size="sm"
                    variant={value === align ? 'default' : 'outline'}
                    onClick={() => onChange(align)}
                >
                    {align[0].toUpperCase() + align.slice(1)}
                </Button>
            ))}
        </div>
    );
}

/** An optional colour: empty means the design's own. */
function ColorField({
    label,
    value,
    onChange,
    fallback,
}: {
    label: string;
    value: string | null;
    onChange: (color: string | null) => void;
    fallback: string;
}) {
    return (
        <div className="grid gap-1.5">
            <Label className="text-xs">{label}</Label>
            <div className="flex items-center gap-2">
                <input
                    type="color"
                    aria-label={label}
                    value={value ?? fallback}
                    onChange={(event) => onChange(event.target.value)}
                    className="h-8 w-10 cursor-pointer rounded border bg-transparent"
                />
                {value ? (
                    <Button type="button" size="sm" variant="ghost" onClick={() => onChange(null)}>
                        Use the design's
                    </Button>
                ) : (
                    <span className="text-xs text-muted-foreground">The design's</span>
                )}
            </div>
        </div>
    );
}

function Row({ children }: { children: ReactNode }) {
    return <div className="flex flex-wrap items-end gap-4">{children}</div>;
}

function NumberField({
    label,
    value,
    min,
    max,
    onChange,
}: {
    label: string;
    value: number;
    min: number;
    max: number;
    onChange: (value: number) => void;
}) {
    return (
        <div className="grid gap-1.5">
            <Label className="text-xs">{label}</Label>
            <Input
                type="number"
                className="w-24"
                min={min}
                max={max}
                value={value}
                onChange={(event) => onChange(Math.min(max, Math.max(min, Number(event.target.value) || min)))}
            />
        </div>
    );
}

function BlockFields({
    block,
    onChange,
    editor,
    images,
    onImage,
    allowSections,
}: {
    block: Block;
    onChange: (block: Block) => void;
    editor: EditorProps;
    images: EditorProps['images'];
    onImage: (id: number, image: { title: string; url: string }) => void;
    allowSections: boolean;
}) {
    const [picking, setPicking] = useState(false);

    switch (block.type) {
        case 'heading': {
            const data = block.data;
            const set = (patch: Partial<typeof data>) => onChange({ ...block, data: { ...data, ...patch } });
            return (
                <div className="grid gap-3">
                    <Input value={data.text} aria-label="Heading" onChange={(e) => set({ text: e.target.value })} />
                    <Row>
                        <select
                            aria-label="Size"
                            className={selectClass + ' w-auto'}
                            value={data.level}
                            onChange={(e) => set({ level: e.target.value as typeof data.level })}
                        >
                            <option value="h1">Large</option>
                            <option value="h2">Medium</option>
                            <option value="h3">Small</option>
                        </select>
                        <AlignPicker value={data.align} onChange={(align) => set({ align })} />
                        <ColorField
                            label="Colour"
                            value={data.color}
                            fallback="#0f172a"
                            onChange={(color) => set({ color })}
                        />
                    </Row>
                </div>
            );
        }
        case 'paragraph': {
            const data = block.data;
            const set = (patch: Partial<typeof data>) => onChange({ ...block, data: { ...data, ...patch } });
            return (
                <div className="grid gap-3">
                    <div className="rounded-md border">
                        <RichTextEditor value={data.html} onChange={(html) => set({ html })} />
                    </div>
                    <Row>
                        <AlignPicker value={data.align} onChange={(align) => set({ align })} />
                        <ColorField
                            label="Colour"
                            value={data.color}
                            fallback="#334155"
                            onChange={(color) => set({ color })}
                        />
                    </Row>
                </div>
            );
        }
        case 'button': {
            const data = block.data;
            const set = (patch: Partial<typeof data>) => onChange({ ...block, data: { ...data, ...patch } });
            return (
                <div className="grid gap-3">
                    <div className="grid gap-3 sm:grid-cols-2">
                        <Input
                            value={data.text}
                            aria-label="Button text"
                            onChange={(e) => set({ text: e.target.value })}
                        />
                        <Input
                            value={data.url}
                            aria-label="Link"
                            placeholder="https:// or {{unsubscribe_url}}"
                            onChange={(e) => set({ url: e.target.value })}
                        />
                    </div>
                    <Row>
                        <AlignPicker value={data.align} onChange={(align) => set({ align })} />
                        <ColorField
                            label="Background"
                            value={data.background}
                            fallback="#0f766e"
                            onChange={(background) => set({ background })}
                        />
                        <ColorField
                            label="Text"
                            value={data.color}
                            fallback="#ffffff"
                            onChange={(color) => set({ color })}
                        />
                        <NumberField
                            label="Rounding"
                            value={data.radius}
                            min={0}
                            max={40}
                            onChange={(radius) => set({ radius })}
                        />
                    </Row>
                </div>
            );
        }
        case 'image': {
            const data = block.data;
            const set = (patch: Partial<typeof data>) => onChange({ ...block, data: { ...data, ...patch } });
            const image = data.image_id ? images[data.image_id] : null;
            return (
                <div className="grid gap-3">
                    {image ? (
                        <img src={image.url} alt="" className="max-h-48 w-auto rounded border object-contain" />
                    ) : (
                        data.image_id && (
                            <p className="text-sm text-muted-foreground">The picture is no longer in the library.</p>
                        )
                    )}
                    <div>
                        <Button type="button" size="sm" variant="outline" onClick={() => setPicking(true)}>
                            <ImageIcon /> {data.image_id ? 'Change the picture' : 'Choose a picture'}
                        </Button>
                    </div>
                    <ImagePicker
                        open={picking}
                        onOpenChange={setPicking}
                        onPick={(picked) => {
                            onImage(picked.id, { title: picked.title, url: picked.url });
                            set({ image_id: picked.id, alt: data.alt || picked.alt_text || picked.title });
                        }}
                    />
                    <div className="grid gap-3 sm:grid-cols-2">
                        <Input
                            value={data.alt}
                            aria-label="Alt text"
                            placeholder="Describe the picture"
                            onChange={(e) => set({ alt: e.target.value })}
                        />
                        <Input
                            value={data.link_url}
                            aria-label="Link"
                            placeholder="Optional link, https://"
                            onChange={(e) => set({ link_url: e.target.value })}
                        />
                    </div>
                    <Row>
                        <NumberField
                            label="Width %"
                            value={data.width}
                            min={10}
                            max={100}
                            onChange={(width) => set({ width })}
                        />
                        <AlignPicker value={data.align} onChange={(align) => set({ align })} />
                    </Row>
                </div>
            );
        }
        case 'divider': {
            const data = block.data;
            const set = (patch: Partial<typeof data>) => onChange({ ...block, data: { ...data, ...patch } });
            return (
                <Row>
                    <ColorField
                        label="Colour"
                        value={data.color}
                        fallback="#e2e8f0"
                        onChange={(color) => set({ color })}
                    />
                    <NumberField
                        label="Thickness"
                        value={data.thickness}
                        min={1}
                        max={8}
                        onChange={(thickness) => set({ thickness })}
                    />
                </Row>
            );
        }
        case 'spacer':
            return (
                <NumberField
                    label="Height (px)"
                    value={block.data.height}
                    min={4}
                    max={120}
                    onChange={(height) => onChange({ ...block, data: { height } })}
                />
            );
        case 'posts': {
            const data = block.data;
            const set = (patch: Partial<typeof data>) => onChange({ ...block, data: { ...data, ...patch } });
            return (
                <div className="grid gap-3">
                    <Row>
                        <select
                            aria-label="Which posts"
                            className={selectClass + ' w-auto'}
                            value={data.mode}
                            onChange={(e) => set({ mode: e.target.value as typeof data.mode })}
                        >
                            <option value="latest">The newest</option>
                            <option value="specific">One post</option>
                            <option value="category">Newest in a category</option>
                            <option value="tag">Newest with a tag</option>
                        </select>
                        {data.mode === 'specific' && (
                            <ChoiceSelect
                                label="Post"
                                value={data.post_id}
                                choices={editor.posts.map((post) => ({ id: post.id, name: post.title }))}
                                onChange={(post_id) => set({ post_id })}
                            />
                        )}
                        {data.mode === 'category' && (
                            <ChoiceSelect
                                label="Category"
                                value={data.category_id}
                                choices={editor.categories}
                                onChange={(category_id) => set({ category_id })}
                            />
                        )}
                        {data.mode === 'tag' && (
                            <ChoiceSelect
                                label="Tag"
                                value={data.tag_id}
                                choices={editor.tags}
                                onChange={(tag_id) => set({ tag_id })}
                            />
                        )}
                    </Row>
                    <CardFields data={data} onChange={set} single={data.mode === 'specific'} />
                    <p className="text-xs text-muted-foreground">Published posts, read when the email goes out.</p>
                </div>
            );
        }
        case 'related': {
            const data = block.data;
            const set = (patch: Partial<typeof data>) => onChange({ ...block, data: { ...data, ...patch } });
            return (
                <div className="grid gap-3">
                    <Row>
                        <ChoiceSelect
                            label="Related to"
                            value={data.post_id}
                            choices={editor.posts.map((post) => ({ id: post.id, name: post.title }))}
                            onChange={(post_id) => set({ post_id })}
                        />
                        <Input
                            aria-label="Heading"
                            className="w-56"
                            placeholder="You may also like"
                            value={data.heading}
                            onChange={(e) => set({ heading: e.target.value })}
                        />
                    </Row>
                    <CardFields data={data} onChange={set} />
                    <p className="text-xs text-muted-foreground">
                        Posts sharing a category with the one picked, topped up with the newest.
                    </p>
                </div>
            );
        }
        case 'logo': {
            const data = block.data;
            const set = (patch: Partial<typeof data>) => onChange({ ...block, data: { ...data, ...patch } });
            const missing = !editor.branding[data.variant];
            return (
                <div className="grid gap-3">
                    <Row>
                        <select
                            aria-label="Which mark"
                            className={selectClass + ' w-auto'}
                            value={data.variant}
                            onChange={(e) => set({ variant: e.target.value as typeof data.variant })}
                        >
                            <option value="logo">Logo</option>
                            <option value="logo_dark">Logo for dark backgrounds</option>
                            <option value="favicon">Icon</option>
                        </select>
                        <NumberField
                            label="Width (px)"
                            value={data.width}
                            min={16}
                            max={600}
                            onChange={(width) => set({ width })}
                        />
                        <AlignPicker value={data.align} onChange={(align) => set({ align })} />
                    </Row>
                    <Input
                        aria-label="Link"
                        placeholder="Optional link, https:// or {{site.url}}"
                        value={data.link_url}
                        onChange={(e) => set({ link_url: e.target.value })}
                    />
                    <p className={missing ? 'text-xs text-amber-600' : 'text-xs text-muted-foreground'}>
                        {missing
                            ? 'Not set yet: pick it on Site settings > Branding, or this block shows nothing.'
                            : 'The one on Site settings > Branding, so a new logo reaches every email.'}
                    </p>
                </div>
            );
        }
        case 'socials': {
            const data = block.data;
            const set = (patch: Partial<typeof data>) => onChange({ ...block, data: { ...data, ...patch } });
            const setLink = (index: number, patch: Partial<SocialLink>) =>
                set({ links: data.links.map((link, at) => (at === index ? { ...link, ...patch } : link)) });
            return (
                <div className="grid gap-3">
                    <Row>
                        <select
                            aria-label="Links from"
                            className={selectClass + ' w-auto'}
                            value={data.source}
                            onChange={(e) => set({ source: e.target.value as typeof data.source })}
                        >
                            <option value="site">The site's handles</option>
                            <option value="custom">Links of this block's own</option>
                        </select>
                        <select
                            aria-label="Style"
                            className={selectClass + ' w-auto'}
                            value={data.style}
                            onChange={(e) => set({ style: e.target.value as typeof data.style })}
                        >
                            <option value="icons">Icons</option>
                            <option value="text">Text</option>
                        </select>
                        {data.style === 'icons' && (
                            <select
                                aria-label="Icon colour"
                                className={selectClass + ' w-auto'}
                                value={data.variant}
                                onChange={(e) => set({ variant: e.target.value as typeof data.variant })}
                            >
                                <option value="colour">Brand colours</option>
                                <option value="white">White</option>
                                <option value="black">Black</option>
                            </select>
                        )}
                        {data.style === 'icons' && (
                            <NumberField
                                label="Size (px)"
                                value={data.size}
                                min={16}
                                max={48}
                                onChange={(size) => set({ size })}
                            />
                        )}
                        <AlignPicker value={data.align} onChange={(align) => set({ align })} />
                    </Row>
                    {data.source === 'site' ? (
                        <p
                            className={
                                editor.branding.socials ? 'text-xs text-muted-foreground' : 'text-xs text-amber-600'
                            }
                        >
                            {editor.branding.socials
                                ? `The ${editor.branding.socials} handle(s) on Site settings > Branding.`
                                : 'No handles yet: add them on Site settings > Branding.'}
                        </p>
                    ) : (
                        <div className="grid gap-2">
                            {data.links.map((link, index) => (
                                <div key={index} className="flex flex-wrap items-center gap-2">
                                    <select
                                        aria-label="Platform"
                                        className={selectClass + ' w-auto'}
                                        value={link.platform ?? ''}
                                        onChange={(e) => setLink(index, { platform: e.target.value || null })}
                                    >
                                        <option value="">Other (text)</option>
                                        {editor.platforms.map((platform) => (
                                            <option key={platform.value} value={platform.value}>
                                                {platform.label}
                                            </option>
                                        ))}
                                    </select>
                                    <Input
                                        aria-label="Label"
                                        className="w-32"
                                        placeholder="Label"
                                        value={link.label}
                                        onChange={(e) => setLink(index, { label: e.target.value })}
                                    />
                                    <Input
                                        aria-label="Address"
                                        className="w-64"
                                        placeholder="https://"
                                        value={link.url}
                                        onChange={(e) => setLink(index, { url: e.target.value })}
                                    />
                                    <Button
                                        type="button"
                                        size="icon"
                                        variant="ghost"
                                        aria-label="Remove the link"
                                        onClick={() => set({ links: data.links.filter((_, at) => at !== index) })}
                                    >
                                        <Trash2 />
                                    </Button>
                                </div>
                            ))}
                            <div>
                                <Button
                                    type="button"
                                    size="sm"
                                    variant="outline"
                                    disabled={data.links.length >= 12}
                                    onClick={() =>
                                        set({ links: [...data.links, { platform: null, label: '', url: 'https://' }] })
                                    }
                                >
                                    <Plus /> Add a link
                                </Button>
                            </div>
                        </div>
                    )}
                </div>
            );
        }
        case 'columns': {
            const columns = block.data.columns;
            const setColumns = (next: EmailContent[]) => onChange({ ...block, data: { columns: next } });
            return (
                <div className="grid gap-3">
                    <div className="flex gap-2">
                        {[2, 3].map((count) => (
                            <Button
                                key={count}
                                type="button"
                                size="sm"
                                variant={columns.length === count ? 'default' : 'outline'}
                                onClick={() =>
                                    setColumns(
                                        Array.from({ length: count }, (_, index) => columns[index] ?? { blocks: [] }),
                                    )
                                }
                            >
                                {count} columns
                            </Button>
                        ))}
                    </div>
                    <div className="grid gap-3 lg:grid-cols-2">
                        {columns.map((column, index) => (
                            <div key={index} className="grid gap-2 rounded-md bg-muted/40 p-2">
                                <p className="text-xs font-medium text-muted-foreground">Column {index + 1}</p>
                                <BlockList
                                    content={column}
                                    onChange={(next) =>
                                        setColumns(columns.map((other, at) => (at === index ? next : other)))
                                    }
                                    editor={editor}
                                    images={images}
                                    onImage={onImage}
                                    allowColumns={false}
                                    allowSections={allowSections}
                                />
                            </div>
                        ))}
                    </div>
                    <p className="text-xs text-muted-foreground">Side by side on a wide screen, stacked on a phone.</p>
                </div>
            );
        }
        case 'section':
            return (
                <div className="grid gap-2">
                    <select
                        aria-label="Section"
                        className={selectClass}
                        value={block.data.email_section_id ?? ''}
                        onChange={(e) =>
                            onChange({
                                ...block,
                                data: { email_section_id: e.target.value ? Number(e.target.value) : null },
                            })
                        }
                    >
                        <option value="">Choose a saved section</option>
                        {editor.sections.map((section) => (
                            <option key={section.id} value={section.id}>
                                {section.type_label}: {section.name}
                            </option>
                        ))}
                    </select>
                    <p className="text-xs text-muted-foreground">
                        Read when the email goes out, so an edit to the section reaches this email too.
                    </p>
                </div>
            );
        case 'html':
            return (
                <div className="grid gap-2">
                    <Textarea
                        rows={6}
                        className="font-mono text-xs"
                        aria-label="HTML"
                        value={block.data.html}
                        onChange={(e) => onChange({ ...block, data: { html: e.target.value } })}
                    />
                    <p className="text-xs text-muted-foreground">
                        Cleaned like any rich text: scripts, forms and styles from outside are removed.
                    </p>
                </div>
            );
    }
}

function ChoiceSelect({
    label,
    value,
    choices,
    onChange,
}: {
    label: string;
    value: number | null;
    choices: Choice[];
    onChange: (id: number | null) => void;
}) {
    return (
        <select
            aria-label={label}
            className={selectClass + ' w-auto max-w-72'}
            value={value ?? ''}
            onChange={(e) => onChange(e.target.value ? Number(e.target.value) : null)}
        >
            <option value="">Choose a {label.toLowerCase()}</option>
            {choices.map((choice) => (
                <option key={choice.id} value={choice.id}>
                    {choice.name}
                </option>
            ))}
        </select>
    );
}

function CardFields({
    data,
    onChange,
    single = false,
}: {
    data: CardOptions;
    onChange: (patch: Partial<CardOptions>) => void;
    single?: boolean;
}) {
    return (
        <Row>
            {!single && (
                <NumberField
                    label="How many"
                    value={data.limit}
                    min={1}
                    max={6}
                    onChange={(limit) => onChange({ limit })}
                />
            )}
            <select
                aria-label="Layout"
                className={selectClass + ' w-auto'}
                value={data.layout}
                onChange={(e) => onChange({ layout: e.target.value as CardLayout })}
            >
                <option value="list">List, picture beside</option>
                <option value="featured">One large card</option>
                <option value="grid2">Grid of two</option>
                <option value="grid3">Grid of three</option>
            </select>
            <Input
                aria-label="Button text"
                className="w-32"
                placeholder="Read more"
                value={data.button_text}
                onChange={(e) => onChange({ button_text: e.target.value })}
            />
            <Label className="font-normal">
                <Checkbox
                    checked={data.show_image}
                    onCheckedChange={(checked) => onChange({ show_image: checked === true })}
                />
                Pictures
            </Label>
            <Label className="font-normal">
                <Checkbox
                    checked={data.show_excerpt}
                    onCheckedChange={(checked) => onChange({ show_excerpt: checked === true })}
                />
                Excerpts
            </Label>
            <Label className="font-normal">
                <Checkbox
                    checked={data.show_date}
                    onCheckedChange={(checked) => onChange({ show_date: checked === true })}
                />
                Dates
            </Label>
        </Row>
    );
}

export function DesignPanel({ design, onChange }: { design: EmailDesign; onChange: (design: EmailDesign) => void }) {
    const set = (patch: Partial<EmailDesign>) => onChange({ ...design, ...patch });
    const colours: [keyof EmailDesign, string][] = [
        ['background', 'Page'],
        ['content_background', 'Card'],
        ['text_color', 'Text'],
        ['brand', 'Brand'],
    ];

    return (
        <div className="grid gap-4">
            <div className="grid grid-cols-2 gap-3">
                {colours.map(([key, label]) => (
                    <div key={key} className="grid gap-1.5">
                        <Label className="text-xs">{label}</Label>
                        <input
                            type="color"
                            aria-label={label}
                            value={design[key] as string}
                            onChange={(event) => set({ [key]: event.target.value })}
                            className="h-8 w-full cursor-pointer rounded border bg-transparent"
                        />
                    </div>
                ))}
            </div>
            <Row>
                <NumberField
                    label="Width (px)"
                    value={design.width}
                    min={480}
                    max={800}
                    onChange={(width) => set({ width })}
                />
                <div className="grid gap-1.5">
                    <Label className="text-xs">Typeface</Label>
                    <select
                        aria-label="Typeface"
                        className={selectClass + ' w-auto'}
                        value={design.font}
                        onChange={(event) => set({ font: event.target.value as EmailDesign['font'] })}
                    >
                        <option value="sans">Sans serif</option>
                        <option value="serif">Serif</option>
                        <option value="mono">Monospace</option>
                    </select>
                </div>
            </Row>
            <Label className="font-normal">
                <Checkbox
                    checked={design.accent_bar}
                    onCheckedChange={(checked) => set({ accent_bar: checked === true })}
                />
                Brand-coloured bar along the top
            </Label>
        </div>
    );
}

export function MergeTags({ variables }: { variables: EditorProps['variables'] }) {
    const [copied, setCopied] = useState<string | null>(null);

    return (
        <div className="grid gap-1.5">
            {variables.map((variable) => (
                <button
                    key={variable.token}
                    type="button"
                    className="flex items-center justify-between gap-2 rounded px-2 py-1 text-left text-xs hover:bg-muted"
                    onClick={() => {
                        void navigator.clipboard?.writeText(variable.token);
                        setCopied(variable.token);
                    }}
                >
                    <span>{variable.label}</span>
                    <code className="truncate text-muted-foreground">
                        {copied === variable.token ? 'Copied' : variable.token}
                    </code>
                </button>
            ))}
        </div>
    );
}

/** Renders the unsaved content on the server, exactly as a reader would get it. */
export function PreviewButton({
    content,
    design,
    subject = '',
    previewText = '',
    footerSectionId = null,
}: {
    content: EmailContent;
    design: EmailDesign;
    subject?: string;
    previewText?: string;
    footerSectionId?: number | null;
}) {
    const [html, setHtml] = useState<string | null>(null);
    const [loading, setLoading] = useState(false);
    const [error, setError] = useState<string | null>(null);

    function preview() {
        router.post(
            '/app-splash/email-previews',
            {
                subject,
                preview_text: previewText,
                content: serialize(content),
                design: serialize(design),
                footer_section_id: footerSectionId,
            },
            {
                preserveScroll: true,
                preserveState: true,
                onStart: () => setLoading(true),
                onSuccess: (page) => {
                    const flash = (page.flash as Record<string, unknown> | undefined)?.preview as
                        | { html: string }
                        | undefined;
                    setError(null);
                    setHtml(flash?.html ?? null);
                },
                onError: (errors) => setError(Object.values(errors)[0] ?? 'The preview could not be made.'),
                onFinish: () => setLoading(false),
            },
        );
    }

    return (
        <>
            <Button type="button" variant="outline" onClick={preview} disabled={loading}>
                <Eye /> Preview
            </Button>
            {error && <p className="text-sm text-destructive">{error}</p>}
            <Dialog open={html !== null} onOpenChange={(open) => !open && setHtml(null)}>
                <DialogContent className="max-h-[92svh] sm:max-w-4xl">
                    <DialogHeader>
                        <DialogTitle>Preview</DialogTitle>
                        <DialogDescription>
                            Merge tags are filled in for you. Images and links work as sent.
                        </DialogDescription>
                    </DialogHeader>
                    <iframe
                        title="Email preview"
                        sandbox=""
                        srcDoc={html ?? ''}
                        className="h-[70svh] w-full rounded border bg-white"
                    />
                </DialogContent>
            </Dialog>
        </>
    );
}
