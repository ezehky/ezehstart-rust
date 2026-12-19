import { useForm, usePage } from '@inertiajs/react';
import { ImageIcon, Plus, Trash2, X } from 'lucide-react';
import { useState } from 'react';

import { InputError } from '@/components/field';
import { ImagePicker } from '@/components/library/media-picker';
import { selectClass } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

type Mark = 'logo' | 'logo_dark' | 'favicon';

interface Handle {
    platform: string;
    handle: string;
}

const marks: { key: Mark; label: string; hint: string; dark?: boolean }[] = [
    { key: 'logo', label: 'Logo', hint: 'For light backgrounds.' },
    { key: 'logo_dark', label: 'Logo for dark backgrounds', hint: 'Usually a white version.', dark: true },
    { key: 'favicon', label: 'Icon', hint: 'A small square mark.' },
];

export default function Branding({
    branding,
    images,
    platforms,
}: {
    branding: { logo: number | null; logo_dark: number | null; favicon: number | null; socials: Handle[] };
    images: Record<string, { title: string; url: string }>;
    platforms: { value: string; label: string }[];
}) {
    const canModify = covers(usePage<SharedProps>().props.auth.gates['config.site'], 'modify');
    const [urls, setUrls] = useState(images);
    const [picking, setPicking] = useState<Mark | null>(null);
    const form = useForm({
        logo: branding.logo,
        logo_dark: branding.logo_dark,
        favicon: branding.favicon,
        socials: branding.socials,
    });
    const setHandle = (index: number, patch: Partial<Handle>) =>
        form.setData(
            'socials',
            form.data.socials.map((handle, at) => (at === index ? { ...handle, ...patch } : handle)),
        );

    return (
        <WorkspaceLayout title="Branding">
            <PageHeader
                title="Branding"
                description="The site's marks and where it is found. Email blocks read these when an email goes out, so a change here reaches every email."
            />

            <form
                className="grid gap-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put('/app-splash/branding', { preserveScroll: true });
                }}
            >
                <Card>
                    <CardHeader>
                        <CardTitle>Logos</CardTitle>
                        <CardDescription>From the image library. Upload new ones there first.</CardDescription>
                    </CardHeader>
                    <CardContent className="grid gap-6 sm:grid-cols-3">
                        {marks.map((mark) => {
                            const id = form.data[mark.key];
                            const image = id ? urls[id] : null;
                            return (
                                <div key={mark.key} className="grid content-start gap-2">
                                    <Label>{mark.label}</Label>
                                    <div
                                        className={
                                            'flex h-28 items-center justify-center rounded-md border p-3 ' +
                                            (mark.dark ? 'bg-slate-900' : 'bg-muted/40')
                                        }
                                    >
                                        {image ? (
                                            <img
                                                src={image.url}
                                                alt=""
                                                className="max-h-full max-w-full object-contain"
                                            />
                                        ) : (
                                            <span className="text-xs text-muted-foreground">Not set</span>
                                        )}
                                    </div>
                                    <p className="text-xs text-muted-foreground">{mark.hint}</p>
                                    {canModify && (
                                        <div className="flex gap-2">
                                            <Button
                                                type="button"
                                                size="sm"
                                                variant="outline"
                                                onClick={() => setPicking(mark.key)}
                                            >
                                                <ImageIcon /> {id ? 'Change' : 'Choose'}
                                            </Button>
                                            {id && (
                                                <Button
                                                    type="button"
                                                    size="sm"
                                                    variant="ghost"
                                                    onClick={() => form.setData(mark.key, null)}
                                                >
                                                    <X /> Remove
                                                </Button>
                                            )}
                                        </div>
                                    )}
                                    <InputError message={form.errors[mark.key]} />
                                </div>
                            );
                        })}
                        <ImagePicker
                            open={picking !== null}
                            onOpenChange={(open) => !open && setPicking(null)}
                            onPick={(picked) => {
                                if (!picking) return;
                                setUrls((current) => ({
                                    ...current,
                                    [picked.id]: { title: picked.title, url: picked.url },
                                }));
                                form.setData(picking, picked.id);
                            }}
                        />
                    </CardContent>
                </Card>

                <Card>
                    <CardHeader>
                        <CardTitle>Social handles</CardTitle>
                        <CardDescription>
                            Type a handle like @someone, or paste the full address. The Social links email block shows
                            these.
                        </CardDescription>
                    </CardHeader>
                    <CardContent className="grid gap-3">
                        {form.data.socials.map((handle, index) => (
                            <div key={index} className="flex flex-wrap items-center gap-2">
                                <select
                                    aria-label="Platform"
                                    className={selectClass + ' w-48'}
                                    value={handle.platform}
                                    disabled={!canModify}
                                    onChange={(e) => setHandle(index, { platform: e.target.value })}
                                >
                                    {platforms.map((platform) => (
                                        <option key={platform.value} value={platform.value}>
                                            {platform.label}
                                        </option>
                                    ))}
                                </select>
                                <Input
                                    aria-label="Handle"
                                    className="w-72"
                                    placeholder="@someone or https://"
                                    value={handle.handle}
                                    disabled={!canModify}
                                    onChange={(e) => setHandle(index, { handle: e.target.value })}
                                />
                                {canModify && (
                                    <Button
                                        type="button"
                                        size="icon"
                                        variant="ghost"
                                        aria-label="Remove the handle"
                                        onClick={() =>
                                            form.setData(
                                                'socials',
                                                form.data.socials.filter((_, at) => at !== index),
                                            )
                                        }
                                    >
                                        <Trash2 />
                                    </Button>
                                )}
                            </div>
                        ))}
                        <InputError message={form.errors.socials} />
                        {canModify && (
                            <div>
                                <Button
                                    type="button"
                                    size="sm"
                                    variant="outline"
                                    disabled={form.data.socials.length >= 20}
                                    onClick={() =>
                                        form.setData('socials', [
                                            ...form.data.socials,
                                            { platform: platforms[0]?.value ?? 'facebook', handle: '' },
                                        ])
                                    }
                                >
                                    <Plus /> Add a handle
                                </Button>
                            </div>
                        )}
                    </CardContent>
                </Card>

                {canModify && (
                    <div>
                        <Button type="submit" disabled={form.processing}>
                            Save
                        </Button>
                    </div>
                )}
            </form>
        </WorkspaceLayout>
    );
}
