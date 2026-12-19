import { router, useForm, usePage } from '@inertiajs/react';
import { Check, Pipette } from 'lucide-react';
import { useEffect, useRef } from 'react';

import { InputError } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { cn } from '@/lib/utils';
import { covers, type SharedProps } from '@/types';

interface Palette {
    value: string;
    label: string;
    primary: string | null;
}

interface Preview {
    primary: string;
    scale: { shade: number; hex: string }[];
    foreground: string;
    contrast: number;
    dark: { background: string; foreground: string };
}

export default function BrandColour({
    brand,
    palettes,
    preview,
}: {
    brand: { palette: string; primary: string };
    palettes: Palette[];
    preview: Preview;
}) {
    const canModify = covers(usePage<SharedProps>().props.auth.gates['config.brand-colour'], 'modify');
    const form = useForm({ palette: brand.palette, primary: brand.primary });
    const custom = form.data.palette === 'custom';

    // The ramp is worked out on the server, the same code that prints it, so the preview can't
    // drift from what a save produces.
    const first = useRef(true);
    useEffect(() => {
        if (first.current) {
            first.current = false;
            return;
        }
        const timer = setTimeout(
            () =>
                router.reload({
                    only: ['preview'],
                    data: { palette: form.data.palette, primary: form.data.primary },
                }),
            custom ? 400 : 0,
        );
        return () => clearTimeout(timer);
    }, [form.data.palette, form.data.primary, custom]);

    const pick = (palette: Palette) => {
        form.clearErrors();
        // A preset copies its hex into the custom field, so switching to Custom starts from the
        // colour on screen rather than whatever was typed last time.
        form.setData({ palette: palette.value, primary: palette.primary ?? form.data.primary });
    };

    const shade = (number: number) => preview.scale.find((step) => step.shade === number)?.hex ?? preview.primary;

    return (
        <WorkspaceLayout title="Brand colour">
            <PageHeader
                title="Brand colour"
                description="Buttons, links, focus rings and new email designs take this colour. Saving repaints the site with no rebuild."
            />

            <form
                className="grid gap-6"
                onSubmit={(event) => {
                    event.preventDefault();
                    form.put('/app-splash/brand-colour');
                }}
            >
                <div className="grid gap-6 lg:grid-cols-3">
                    <Card className="lg:col-span-2">
                        <CardHeader>
                            <CardTitle>Palette</CardTitle>
                            <CardDescription>Pick a preset, or Custom for any hex.</CardDescription>
                        </CardHeader>
                        <CardContent className="grid gap-6">
                            <div className="grid gap-3 sm:grid-cols-2">
                                {palettes.map((palette) => {
                                    const selected = form.data.palette === palette.value;
                                    return (
                                        <button
                                            key={palette.value}
                                            type="button"
                                            disabled={!canModify}
                                            aria-pressed={selected}
                                            onClick={() => pick(palette)}
                                            className={cn(
                                                'flex items-center gap-3 rounded-lg border p-3 text-left transition-colors disabled:cursor-default',
                                                selected
                                                    ? 'border-primary ring-2 ring-primary/30'
                                                    : 'hover:border-foreground/20',
                                            )}
                                        >
                                            {palette.primary ? (
                                                <span
                                                    className="size-9 shrink-0 rounded-md ring-1 ring-black/10 ring-inset"
                                                    style={{ backgroundColor: palette.primary }}
                                                />
                                            ) : (
                                                <span className="flex size-9 shrink-0 items-center justify-center rounded-md bg-muted">
                                                    <Pipette className="size-4 text-muted-foreground" />
                                                </span>
                                            )}
                                            <span className="text-sm font-medium">{palette.label}</span>
                                            {selected && <Check className="ms-auto size-4 text-primary" />}
                                        </button>
                                    );
                                })}
                            </div>

                            {custom && (
                                <div className="grid max-w-xs gap-2">
                                    <Label htmlFor="primary">Brand colour</Label>
                                    <div className="flex items-center gap-2">
                                        <input
                                            type="color"
                                            aria-label="Pick a colour"
                                            value={
                                                /^#[0-9a-f]{6}$/i.test(form.data.primary)
                                                    ? form.data.primary
                                                    : preview.primary
                                            }
                                            onChange={(event) => form.setData('primary', event.target.value)}
                                            disabled={!canModify}
                                            className="h-9 w-11 cursor-pointer rounded border bg-transparent"
                                        />
                                        <Input
                                            id="primary"
                                            value={form.data.primary}
                                            onChange={(event) => form.setData('primary', event.target.value)}
                                            placeholder="#0d9488"
                                            maxLength={20}
                                            disabled={!canModify}
                                        />
                                    </div>
                                    <p className="text-xs text-muted-foreground">
                                        Used as is for buttons; the lighter and darker shades are worked out from it.
                                    </p>
                                    <InputError message={form.errors.primary} />
                                </div>
                            )}
                        </CardContent>
                    </Card>

                    <Card>
                        <CardHeader>
                            <CardTitle>Preview</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-5">
                            <div className="flex overflow-hidden rounded-md ring-1 ring-black/10 ring-inset">
                                {preview.scale.map((step) => (
                                    <span
                                        key={step.shade}
                                        className="h-8 flex-1"
                                        style={{ backgroundColor: step.hex }}
                                        title={`${step.shade} · ${step.hex}`}
                                    />
                                ))}
                            </div>

                            <div className="grid gap-3 rounded-lg border bg-white p-4">
                                <p className="font-semibold" style={{ color: shade(700) }}>
                                    A heading in the brand
                                </p>
                                <span
                                    className="inline-flex w-fit rounded-md px-4 py-1.5 text-sm font-medium"
                                    style={{ backgroundColor: preview.primary, color: preview.foreground }}
                                >
                                    Primary button
                                </span>
                            </div>

                            <div className="grid gap-3 rounded-lg border border-white/10 bg-neutral-900 p-4">
                                <p className="font-semibold" style={{ color: shade(300) }}>
                                    In the dark theme
                                </p>
                                <span
                                    className="inline-flex w-fit rounded-md px-4 py-1.5 text-sm font-medium"
                                    style={{ backgroundColor: preview.dark.background, color: preview.dark.foreground }}
                                >
                                    Primary button
                                </span>
                            </div>

                            {preview.contrast < 4.5 && (
                                <p className="text-xs text-muted-foreground">
                                    Button text reads at {preview.contrast}:1. Fine for a bold label; a deeper colour
                                    reads better for small text.
                                </p>
                            )}
                        </CardContent>
                    </Card>
                </div>

                {canModify && (
                    <div>
                        <Button type="submit" disabled={form.processing}>
                            Save colour
                        </Button>
                    </div>
                )}
            </form>
        </WorkspaceLayout>
    );
}
