import { useForm, usePage } from '@inertiajs/react';
import { Plus, Trash2 } from 'lucide-react';

import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type ContactLocation, type SharedProps } from '@/types';

/** One entry per line in the form; the server receives clean arrays. */
const lines = (value: string) =>
    value
        .split('\n')
        .map((line) => line.trim())
        .filter(Boolean);

interface Row {
    label: string;
    address: string;
    phones: string;
    emails: string;
    map: string;
}

export default function ContactLocations({ locations }: { locations: ContactLocation[] }) {
    const { gates } = usePage<SharedProps>().props.auth;
    const readOnly = !covers(gates['config.site'], 'modify');

    const form = useForm<{ locations: Row[] }>({
        locations: locations.map((location) => ({
            ...location,
            phones: location.phones.join('\n'),
            emails: location.emails.join('\n'),
        })),
    });

    const errors = form.errors as Record<string, string | undefined>;

    function set(index: number, key: keyof Row, value: string) {
        form.setData(
            'locations',
            form.data.locations.map((row, i) => (i === index ? { ...row, [key]: value } : row)),
        );
    }

    function submit(event: React.FormEvent) {
        event.preventDefault();
        form.transform((data) => ({
            locations: data.locations.map((row) => ({ ...row, phones: lines(row.phones), emails: lines(row.emails) })),
        }));
        form.put('/app-splash/contact-locations', { preserveScroll: true });
    }

    return (
        <WorkspaceLayout title="Contact locations">
            <PageHeader
                title="Contact locations"
                description="Offices, branches or desks listed in the landing page's contact section. Remove them all to leave the section out."
            />

            <form onSubmit={submit} className="grid max-w-3xl gap-6">
                <fieldset disabled={readOnly} className="grid gap-6">
                    {form.data.locations.map((row, index) => (
                        <Card key={index}>
                            <CardHeader className="flex flex-row items-center justify-between">
                                <CardTitle>{row.label || 'New location'}</CardTitle>
                                <Button
                                    type="button"
                                    size="icon"
                                    variant="ghost"
                                    aria-label="Remove location"
                                    onClick={() =>
                                        form.setData(
                                            'locations',
                                            form.data.locations.filter((_, i) => i !== index),
                                        )
                                    }
                                >
                                    <Trash2 />
                                </Button>
                            </CardHeader>
                            <CardContent className="grid gap-5 sm:grid-cols-2">
                                <Field
                                    label="Name"
                                    htmlFor={`label-${index}`}
                                    error={errors[`locations.${index}.label`]}
                                >
                                    <Input
                                        id={`label-${index}`}
                                        value={row.label}
                                        onChange={(event) => set(index, 'label', event.target.value)}
                                        required
                                    />
                                </Field>
                                <Field
                                    label="Address"
                                    htmlFor={`address-${index}`}
                                    error={errors[`locations.${index}.address`]}
                                >
                                    <Textarea
                                        id={`address-${index}`}
                                        rows={2}
                                        value={row.address}
                                        onChange={(event) => set(index, 'address', event.target.value)}
                                    />
                                </Field>
                                <Field
                                    label="Phones"
                                    htmlFor={`phones-${index}`}
                                    hint="One per line."
                                    error={errors[`locations.${index}.phones`]}
                                >
                                    <Textarea
                                        id={`phones-${index}`}
                                        rows={2}
                                        value={row.phones}
                                        onChange={(event) => set(index, 'phones', event.target.value)}
                                    />
                                </Field>
                                <Field
                                    label="Emails"
                                    htmlFor={`emails-${index}`}
                                    hint="One per line."
                                    error={errors[`locations.${index}.emails`]}
                                >
                                    <Textarea
                                        id={`emails-${index}`}
                                        rows={2}
                                        value={row.emails}
                                        onChange={(event) => set(index, 'emails', event.target.value)}
                                    />
                                </Field>
                                <div className="sm:col-span-2">
                                    <Field
                                        label="Map"
                                        htmlFor={`map-${index}`}
                                        hint="A Google Maps or OpenStreetMap embed link, or the iframe they give you. Optional."
                                        error={errors[`locations.${index}.map`]}
                                    >
                                        <Input
                                            id={`map-${index}`}
                                            value={row.map}
                                            onChange={(event) => set(index, 'map', event.target.value)}
                                        />
                                    </Field>
                                </div>
                            </CardContent>
                        </Card>
                    ))}

                    {!readOnly && (
                        <div className="flex gap-2">
                            <Button
                                type="button"
                                variant="outline"
                                onClick={() =>
                                    form.setData('locations', [
                                        ...form.data.locations,
                                        { label: '', address: '', phones: '', emails: '', map: '' },
                                    ])
                                }
                            >
                                <Plus /> Add location
                            </Button>
                            <Button type="submit" disabled={form.processing}>
                                Save locations
                            </Button>
                        </div>
                    )}
                </fieldset>
            </form>
        </WorkspaceLayout>
    );
}
