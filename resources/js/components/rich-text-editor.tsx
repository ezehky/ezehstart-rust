import { EditorContent, mergeAttributes, Node, useEditor, useEditorState } from '@tiptap/react';
import StarterKit from '@tiptap/starter-kit';
import {
    Bold,
    Heading2,
    Heading3,
    ImageIcon,
    Italic,
    Link2,
    List,
    ListOrdered,
    Quote,
    Redo,
    Undo,
    Video,
    type LucideIcon,
} from 'lucide-react';
import { useState } from 'react';

import { ImagePicker, VideoPicker } from '@/components/library/media-picker';

import { cn } from '@/lib/utils';

/** A library image. The id travels with it, so the server can record which images a page uses. */
const LibraryImage = Node.create({
    name: 'libraryImage',
    group: 'block',
    atom: true,
    draggable: true,
    addAttributes() {
        return {
            src: { default: null },
            alt: { default: null },
            width: { default: null },
            imageId: {
                default: null,
                parseHTML: (element) => element.getAttribute('data-image-id'),
                renderHTML: (attributes) => (attributes.imageId ? { 'data-image-id': attributes.imageId } : {}),
            },
        };
    },
    parseHTML: () => [{ tag: 'img[src]' }],
    renderHTML: ({ HTMLAttributes }) => ['img', mergeAttributes(HTMLAttributes)],
});

/** A player from the video library. The server rebuilds every frame from its provider and id. */
const VideoEmbed = Node.create({
    name: 'videoEmbed',
    group: 'block',
    atom: true,
    draggable: true,
    addAttributes: () => ({ src: { default: null } }),
    parseHTML: () => [{ tag: 'iframe[src]' }],
    renderHTML: ({ HTMLAttributes }) => ['iframe', mergeAttributes(HTMLAttributes, { allowfullscreen: 'true' })],
});

/**
 * Tiptap with the formatting the server's sanitiser keeps. The HTML it produces is still
 * untrusted: actions::rich_text cleans it again before it is stored.
 */
export function RichTextEditor({
    value,
    onChange,
    id,
    media = false,
}: {
    value: string;
    onChange: (html: string) => void;
    id?: string;
    /** Offer images and videos from the libraries. Only for screens whose author can reach them. */
    media?: boolean;
}) {
    const [picking, setPicking] = useState<'image' | 'video' | null>(null);
    const editor = useEditor({
        extensions: [
            StarterKit.configure({ heading: { levels: [2, 3, 4] }, link: { openOnClick: false } }),
            ...(media ? [LibraryImage, VideoEmbed] : []),
        ],
        content: value,
        immediatelyRender: false,
        editorProps: {
            attributes: {
                id: id ?? '',
                class: 'rich-text min-h-72 px-4 py-3 focus:outline-none',
            },
        },
        onUpdate: ({ editor }) => onChange(editor.getHTML()),
    });

    const state = useEditorState({
        editor,
        selector: ({ editor }) => ({
            bold: editor?.isActive('bold') ?? false,
            italic: editor?.isActive('italic') ?? false,
            h2: editor?.isActive('heading', { level: 2 }) ?? false,
            h3: editor?.isActive('heading', { level: 3 }) ?? false,
            bullet: editor?.isActive('bulletList') ?? false,
            ordered: editor?.isActive('orderedList') ?? false,
            quote: editor?.isActive('blockquote') ?? false,
            link: editor?.isActive('link') ?? false,
        }),
    });

    if (!editor) {
        return <div className="min-h-80 rounded-md border" />;
    }

    function setLink() {
        const previous = editor?.getAttributes('link').href as string | undefined;
        const href = window.prompt('Link address', previous ?? 'https://');

        if (href === null) {
            return;
        }

        if (href === '') {
            editor?.chain().focus().extendMarkRange('link').unsetLink().run();
        } else {
            editor?.chain().focus().extendMarkRange('link').setLink({ href }).run();
        }
    }

    const tools: { label: string; icon: LucideIcon; active?: boolean; run: () => void }[] = [
        { label: 'Bold', icon: Bold, active: state?.bold, run: () => editor.chain().focus().toggleBold().run() },
        {
            label: 'Italic',
            icon: Italic,
            active: state?.italic,
            run: () => editor.chain().focus().toggleItalic().run(),
        },
        {
            label: 'Section heading',
            icon: Heading2,
            active: state?.h2,
            run: () => editor.chain().focus().toggleHeading({ level: 2 }).run(),
        },
        {
            label: 'Subheading',
            icon: Heading3,
            active: state?.h3,
            run: () => editor.chain().focus().toggleHeading({ level: 3 }).run(),
        },
        {
            label: 'Bulleted list',
            icon: List,
            active: state?.bullet,
            run: () => editor.chain().focus().toggleBulletList().run(),
        },
        {
            label: 'Numbered list',
            icon: ListOrdered,
            active: state?.ordered,
            run: () => editor.chain().focus().toggleOrderedList().run(),
        },
        {
            label: 'Quote',
            icon: Quote,
            active: state?.quote,
            run: () => editor.chain().focus().toggleBlockquote().run(),
        },
        { label: 'Link', icon: Link2, active: state?.link, run: setLink },
        ...(media
            ? [
                  { label: 'Image', icon: ImageIcon, run: () => setPicking('image') },
                  { label: 'Video', icon: Video, run: () => setPicking('video') },
              ]
            : []),
        { label: 'Undo', icon: Undo, run: () => editor.chain().focus().undo().run() },
        { label: 'Redo', icon: Redo, run: () => editor.chain().focus().redo().run() },
    ];

    return (
        <div className="rounded-md border focus-within:ring-2 focus-within:ring-ring/40">
            <div className="flex flex-wrap gap-0.5 border-b p-1" role="toolbar" aria-label="Formatting">
                {tools.map((tool) => (
                    <button
                        key={tool.label}
                        type="button"
                        title={tool.label}
                        aria-label={tool.label}
                        aria-pressed={tool.active}
                        onClick={tool.run}
                        className={cn(
                            'rounded p-1.5 text-muted-foreground hover:bg-muted hover:text-foreground',
                            tool.active && 'bg-muted text-foreground',
                        )}
                    >
                        <tool.icon className="size-4" />
                    </button>
                ))}
            </div>
            <EditorContent editor={editor} />
            {media && (
                <>
                    <ImagePicker
                        open={picking === 'image'}
                        onOpenChange={(open) => setPicking(open ? 'image' : null)}
                        onPick={(image) =>
                            editor
                                .chain()
                                .focus()
                                .insertContent({
                                    type: 'libraryImage',
                                    attrs: { src: image.url, alt: image.alt_text ?? image.title, imageId: image.id },
                                })
                                .run()
                        }
                    />
                    <VideoPicker
                        open={picking === 'video'}
                        onOpenChange={(open) => setPicking(open ? 'video' : null)}
                        onPick={(video) =>
                            editor
                                .chain()
                                .focus()
                                .insertContent({ type: 'videoEmbed', attrs: { src: video.embed_url } })
                                .run()
                        }
                    />
                </>
            )}
        </div>
    );
}
