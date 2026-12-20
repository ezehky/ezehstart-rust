import { Form, router, usePage } from '@inertiajs/react';
import { useState } from 'react';

import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout, { useWorkspacePrefix } from '@/layouts/workspace-layout';
import type { SharedProps } from '@/types';

interface Profile {
    gender: string | null;
    city: string | null;
    country_id: number | null;
    region_id: number | null;
    work: string | null;
    bio: string | null;
}

const selectClass =
    'flex h-9 w-full rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50';

export default function ProfilePage({
    profile,
    countries,
    regions,
}: {
    profile: Profile | null;
    countries: { id: number; label: string }[];
    regions: { id: number; name: string }[];
}) {
    const { auth } = usePage<SharedProps>().props;
    const prefix = useWorkspacePrefix();
    const user = auth.user!;
    const [country, setCountry] = useState(profile?.country_id ? String(profile.country_id) : '');

    // The regions follow the country; only that prop is fetched again...
    const pickCountry = (value: string) => {
        setCountry(value);
        router.reload({ only: ['regions'], data: { country: value || undefined } });
    };

    return (
        <WorkspaceLayout title="Profile">
            <PageHeader title="Profile" description="How you appear across the site." />

            <Card className="max-w-2xl">
                <CardContent>
                    <Form
                        action={`${prefix}/profile`}
                        method="put"
                        options={{ preserveScroll: true }}
                        className="grid gap-5"
                    >
                        {({ errors, processing }) => (
                            <>
                                <div className="grid gap-5 sm:grid-cols-2">
                                    <Field label="Name" htmlFor="name" error={errors.name}>
                                        <Input id="name" name="name" defaultValue={user.name} required />
                                    </Field>

                                    <Field label="Email" htmlFor="email" hint="Contact support to change your address.">
                                        <Input id="email" value={user.email} disabled readOnly />
                                    </Field>

                                    <Field label="Phone" htmlFor="phone_number" error={errors.phone_number}>
                                        <Input
                                            id="phone_number"
                                            name="phone_number"
                                            type="tel"
                                            defaultValue={user.phone_number ?? ''}
                                        />
                                    </Field>

                                    <Field label="Gender" htmlFor="gender" error={errors.gender}>
                                        <select
                                            id="gender"
                                            name="gender"
                                            defaultValue={profile?.gender ?? ''}
                                            className={selectClass}
                                        >
                                            <option value="">Prefer not to say</option>
                                            <option value="female">Female</option>
                                            <option value="male">Male</option>
                                            <option value="other">Other</option>
                                        </select>
                                    </Field>

                                    <Field label="Country" htmlFor="country_id" error={errors.country_id}>
                                        <select
                                            id="country_id"
                                            name="country_id"
                                            value={country}
                                            onChange={(event) => pickCountry(event.target.value)}
                                            className={selectClass}
                                        >
                                            <option value="">Not set</option>
                                            {countries.map((option) => (
                                                <option key={option.id} value={option.id}>
                                                    {option.label}
                                                </option>
                                            ))}
                                        </select>
                                    </Field>

                                    <Field label="State or region" htmlFor="region_id" error={errors.region_id}>
                                        <select
                                            key={country}
                                            id="region_id"
                                            name="region_id"
                                            defaultValue={
                                                String(profile?.country_id ?? '') === country
                                                    ? (profile?.region_id ?? '')
                                                    : ''
                                            }
                                            disabled={!country || regions.length === 0}
                                            className={selectClass}
                                        >
                                            <option value="">Not set</option>
                                            {regions.map((option) => (
                                                <option key={option.id} value={option.id}>
                                                    {option.name}
                                                </option>
                                            ))}
                                        </select>
                                    </Field>

                                    <Field label="City" htmlFor="city" error={errors.city}>
                                        <Input id="city" name="city" defaultValue={profile?.city ?? ''} />
                                    </Field>

                                    <Field
                                        label="Work"
                                        htmlFor="work"
                                        error={errors.work}
                                        hint='One line, like "Staff writer".'
                                    >
                                        <Input id="work" name="work" defaultValue={profile?.work ?? ''} />
                                    </Field>
                                </div>

                                <Field label="Bio" htmlFor="bio" error={errors.bio}>
                                    <Textarea id="bio" name="bio" rows={4} defaultValue={profile?.bio ?? ''} />
                                </Field>

                                <div>
                                    <Button type="submit" disabled={processing}>
                                        Save profile
                                    </Button>
                                </div>
                            </>
                        )}
                    </Form>
                </CardContent>
            </Card>
        </WorkspaceLayout>
    );
}
