import { Link, useForm, usePage } from '@inertiajs/react';
import { ArrowLeft } from 'lucide-react';
import { useState } from 'react';

import {
    DesignPanel,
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
import { Input } from '@/components/ui/input';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

const url = '/app-splash/email-templates';

export default function TemplateEdit({
    template,
    editor,
}: {
    template: {
        id: number | null;
        name: string;
        description: string;
        content: EmailContent;
        design: EmailDesign;
        footer_section_id: number | null;
    };
    editor: EditorProps;
}) {
    const canPreview = covers(usePage<SharedProps>().props.auth.gates['marketing.campaigns'], 'view');
    const [content, setContent] = useState(() => withKeys(template.content));
    const [design, setDesign] = useState(template.design);
    const form = useForm({
        name: template.name,
        description: template.description,
        footer_section_id: template.footer_section_id,
    });
    const footers = editor.sections.filter((section) => section.section_type === 'footer');
    const errors = form.errors as Record<string, string | undefined>;

    function save(event: React.FormEvent) {
        event.preventDefault();
        form.transform((data) => ({ ...data, content: serialize(content), design: serialize(design) }));

        if (template.id) {
            form.put(`${url}/${template.id}`, { preserveScroll: true });
        } else {
            form.post(url);
        }
    }

    return (
        <WorkspaceLayout title={template.id ? template.name : 'New template'}>
            <PageHeader
                title={template.id ? template.name : 'New template'}
                actions={
                    <Button variant="outline" asChild>
                        <Link href={url}>
                            <ArrowLeft /> Templates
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
                            <Field
                                label="Description"
                                htmlFor="description"
                                error={form.errors.description}
                                hint="Optional."
                            >
                                <Input
                                    id="description"
                                    value={form.data.description}
                                    onChange={(e) => form.setData('description', e.target.value)}
                                />
                            </Field>
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle>Content</CardTitle>
                        </CardHeader>
                        <CardContent className="grid gap-4">
                            <EmailBuilder
                                content={content}
                                onChange={setContent}
                                editor={editor}
                                error={errors.content ?? errors.design}
                            />
                            <Field label="Footer" htmlFor="footer_section_id" error={form.errors.footer_section_id}>
                                <select
                                    id="footer_section_id"
                                    className={selectClass}
                                    value={form.data.footer_section_id ?? ''}
                                    onChange={(e) =>
                                        form.setData(
                                            'footer_section_id',
                                            e.target.value ? Number(e.target.value) : null,
                                        )
                                    }
                                >
                                    <option value="">No footer section</option>
                                    {footers.map((section) => (
                                        <option key={section.id} value={section.id}>
                                            {section.name}
                                        </option>
                                    ))}
                                </select>
                            </Field>
                        </CardContent>
                    </Card>
                </div>
                <div className="grid content-start gap-6">
                    <Card>
                        <CardContent className="grid gap-2">
                            <Button type="submit" disabled={form.processing}>
                                Save
                            </Button>
                            {canPreview && (
                                <PreviewButton
                                    content={content}
                                    design={design}
                                    footerSectionId={form.data.footer_section_id}
                                />
                            )}
                        </CardContent>
                    </Card>
                    <Card>
                        <CardHeader>
                            <CardTitle>Design</CardTitle>
                        </CardHeader>
                        <CardContent>
                            <DesignPanel design={design} onChange={setDesign} />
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
