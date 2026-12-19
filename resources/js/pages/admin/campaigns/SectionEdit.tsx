import { Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';
import { useState } from 'react';

import {
    EmailBuilder,
    MergeTags,
    PreviewButton,
    serialize,
    withKeys,
    type EditorProps,
    type EmailContent,
    type EmailDesign,
} from '@/components/email-builder';
import { Field } from '@/components/field';
import { selectClass } from '@/components/library/visibility-fields';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

const url = '/app-splash/email-sections';

export default function SectionEdit({
    section,
    design,
    editor,
}: {
    section: { id: number | null; name: string; section_type: string; content: EmailContent; is_default: boolean };
    design: EmailDesign;
    editor: EditorProps;
}) {
    const canPreview = covers(usePage<SharedProps>().props.auth.gates['marketing.campaigns'], 'view');
    const [content, setContent] = useState(() => withKeys(section.content));
    const form = useForm({
        name: section.name,
        section_type: section.section_type,
        is_default: section.is_default,
    });
    const errors = form.errors as Record<string, string | undefined>;

    function save(event: React.FormEvent) {
        event.preventDefault();
        form.transform((data) => ({ ...data, content: serialize(content) }));

        if (section.id) {
            form.put(`${url}/${section.id}`, { preserveScroll: true });
        } else {
            form.post(url);
        }
    }

    return (
        <WorkspaceLayout title={section.id ? section.name : 'New section'}>
            <PageHeader
                title={section.id ? section.name : 'New section'}
                actions={
                    <Button variant="outline" asChild>
                        <Link href={url}>
                            <ArrowLeft /> Sections
                        </Link>
                    </Button>
                }
            />
            <form onSubmit={save} className="grid gap-6 lg:grid-cols-[1fr_20rem]">
                <div className="grid content-start gap-6">
                    <Card>
                        <CardContent className="grid gap-4 sm:grid-cols-2">
                            <Field label="Name" htmlFor="name" error={form.errors.name}>
                                <Input
                                    id="name"
                                    value={form.data.name}
                                    onChange={(e) => form.setData('name', e.target.value)}
                                />
                            </Field>
                            <Field label="Kind" htmlFor="section_type" error={form.errors.section_type}>
                                <select
                                    id="section_type"
                                    className={selectClass}
                                    value={form.data.section_type}
                                    onChange={(e) => form.setData('section_type', e.target.value)}
                                >
                                    {editor.sectionTypes.map((kind) => (
                                        <option key={kind.value} value={kind.value}>
                                            {kind.label}
                                        </option>
                                    ))}
                                </select>
                            </Field>
                            <Label className="font-normal sm:col-span-2">
                                <Checkbox
                                    checked={form.data.is_default}
                                    onCheckedChange={(checked) => form.setData('is_default', checked === true)}
                                />
                                The default of its kind (a default footer goes on every new campaign)
                            </Label>
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle>Content</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <EmailBuilder
                                content={content}
                                onChange={setContent}
                                editor={editor}
                                allowSections={false}
                                error={errors.content}
                            />
                        </CardContent>
                    </Card>
                </div>
                <div className="grid content-start gap-6">
                    <Card>
                        <CardContent className="grid gap-2">
                            <Button type="submit" disabled={form.processing}>
                                Save
                            </Button>
                            {canPreview && <PreviewButton content={content} design={design} />}
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle>Merge tags</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <MergeTags variables={editor.variables} />
                        </CardContent>
                    </Card>
                </div>
            </form>
        </WorkspaceLayout>
    );
}
