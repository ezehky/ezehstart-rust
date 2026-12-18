import { Link, useForm } from '@inertiajs/react';

import { Field, InputError } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { RichTextEditor } from '@/components/rich-text-editor';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import type { Policy, PolicyType } from '@/types';

type Draft = Pick<Policy, 'policy_type' | 'version' | 'title' | 'intro' | 'content' | 'requires_consent'> & {
    id: number | null;
};

export default function PolicyForm({
    policy,
    types,
}: {
    policy: Draft;
    types: { value: PolicyType; title: string }[];
}) {
    const form = useForm({
        policy_type: policy.policy_type,
        version: policy.version,
        title: policy.title,
        intro: policy.intro ?? '',
        content: policy.content,
        requires_consent: policy.requires_consent,
    });

    const typeTitle = types.find((type) => type.value === policy.policy_type)?.title ?? policy.title;
    const heading = policy.id ? `Edit draft: ${typeTitle} v${policy.version}` : `New version of the ${typeTitle}`;

    function submit(event: React.FormEvent) {
        event.preventDefault();

        if (policy.id) {
            form.put(`/app-splash/policies/${policy.id}`);
        } else {
            form.post('/app-splash/policies');
        }
    }

    return (
        <WorkspaceLayout title={heading}>
            <PageHeader
                title={heading}
                description="Saved as a draft. Nothing changes on the public page until you publish it."
            />

            <form onSubmit={submit} className="grid max-w-4xl gap-6">
                <Card>
                    <CardContent className="grid gap-5">
                        <div className="grid gap-5 sm:grid-cols-[8rem_1fr]">
                            <Field label="Version" htmlFor="version" error={form.errors.version}>
                                <Input
                                    id="version"
                                    value={form.data.version}
                                    onChange={(event) => form.setData('version', event.target.value)}
                                    required
                                />
                            </Field>
                            <Field label="Title" htmlFor="title" error={form.errors.title}>
                                <Input
                                    id="title"
                                    value={form.data.title}
                                    onChange={(event) => form.setData('title', event.target.value)}
                                    required
                                />
                            </Field>
                        </div>

                        <Field
                            label="Summary"
                            htmlFor="intro"
                            error={form.errors.intro}
                            hint="Shown under the title, in search results, and in the email to members."
                        >
                            <Textarea
                                id="intro"
                                value={form.data.intro}
                                maxLength={500}
                                onChange={(event) => form.setData('intro', event.target.value)}
                            />
                        </Field>

                        <div className="grid gap-2">
                            <Label htmlFor="content">Body</Label>
                            <RichTextEditor
                                id="content"
                                value={form.data.content}
                                onChange={(html) => form.setData('content', html)}
                            />
                            <p className="text-xs text-muted-foreground">
                                Each section heading becomes an entry in the contents list with its own link. End a
                                heading with {'{#refunds}'} to fix its link, so rewording it later doesn't break links
                                in emails and contracts.
                            </p>
                            <InputError message={form.errors.content} />
                        </div>

                        <Label className="items-start font-normal">
                            <Checkbox
                                checked={form.data.requires_consent}
                                onCheckedChange={(checked) => form.setData('requires_consent', checked === true)}
                                className="mt-0.5"
                            />
                            <span className="grid gap-0.5">
                                <span className="font-medium">Ask for consent</span>
                                <span className="text-muted-foreground">
                                    New accounts accept it when they register, and every member is asked again when a
                                    new version goes into force.
                                </span>
                            </span>
                        </Label>
                    </CardContent>
                </Card>

                <div className="flex gap-2">
                    <Button type="submit" disabled={form.processing}>
                        Save draft
                    </Button>
                    <Button asChild variant="outline">
                        <Link href="/app-splash/policies">Cancel</Link>
                    </Button>
                </div>
            </form>
        </WorkspaceLayout>
    );
}
