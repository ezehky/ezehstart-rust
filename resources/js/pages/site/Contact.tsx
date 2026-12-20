import { Form } from '@inertiajs/react';
import { CheckCircle2 } from 'lucide-react';
import { useState } from 'react';

import { Field } from '@/components/field';
import { ContactLocations, FaqSection } from '@/components/site-sections';
import { Turnstile } from '@/components/turnstile';
import { Button } from '@/components/ui/button';
import { Card, CardContent } from '@/components/ui/card';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import SiteLayout from '@/layouts/site-layout';
import type { ContactLocation, Faq } from '@/types';

interface EnquiryTypeOption {
    value: string;
    description: string;
    asksForRole: boolean;
}

const selectClass =
    'flex h-9 w-full rounded-md border border-input bg-transparent px-3 text-sm shadow-xs outline-none focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/50';

export default function Contact({
    types,
    openings,
    selected,
    locations,
    faqs,
}: {
    types: EnquiryTypeOption[];
    openings: { id: number; title: string }[];
    selected: { type: string | null; role: number | null };
    locations: ContactLocation[];
    faqs: Faq[];
}) {
    const [kind, setKind] = useState(selected.type ?? '');
    const [sent, setSent] = useState(false);
    const asksForRole = types.find((type) => type.value === kind)?.asksForRole ?? false;

    return (
        <SiteLayout>
            <section className="mx-auto w-full max-w-6xl px-4 pt-16 md:px-8">
                <div className="max-w-2xl">
                    <p className="font-semibold text-primary">Contact</p>
                    <h1 className="mt-3 text-4xl font-semibold tracking-tight md:text-5xl">Get in touch</h1>
                    <p className="mt-5 text-lg text-muted-foreground">
                        A question, a partnership, or a job application: write to us and a person will answer.
                    </p>
                </div>
            </section>

            <section id="contact-form" className="mx-auto w-full max-w-3xl scroll-mt-24 px-4 py-12 md:px-8">
                <Card>
                    <CardContent className="p-6 sm:p-8">
                        {sent ? (
                            <div className="flex flex-col items-start gap-4 py-6" role="status">
                                <CheckCircle2 className="size-10 text-primary" />
                                <h2 className="text-xl font-semibold">Thank you. Your enquiry has been sent.</h2>
                                <p className="text-muted-foreground">
                                    We have received your details and will get back to you by email.
                                </p>
                                <Button type="button" variant="outline" onClick={() => setSent(false)}>
                                    Send another enquiry
                                </Button>
                            </div>
                        ) : (
                            <div className="grid gap-6">
                                <div>
                                    <h2 className="text-xl font-semibold">Send us a message</h2>
                                    <p className="mt-1 text-sm text-muted-foreground">
                                        Share a few details and we&apos;ll get back to you.
                                    </p>
                                </div>

                                <Form
                                    action="/contact"
                                    method="post"
                                    options={{ preserveScroll: true }}
                                    onSuccess={() => setSent(true)}
                                    resetOnSuccess
                                    className="grid gap-5"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <div className="grid gap-5 sm:grid-cols-2">
                                                <Field label="Name" htmlFor="name" error={errors.name}>
                                                    <Input
                                                        id="name"
                                                        name="name"
                                                        placeholder="e.g. Ada Obi"
                                                        autoComplete="name"
                                                        required
                                                    />
                                                </Field>
                                                <Field label="Email" htmlFor="email" error={errors.email}>
                                                    <Input
                                                        id="email"
                                                        name="email"
                                                        type="email"
                                                        placeholder="e.g. ada@example.com"
                                                        autoComplete="email"
                                                        required
                                                    />
                                                </Field>
                                            </div>

                                            <Field
                                                label="What is it about?"
                                                htmlFor="enquiry_type"
                                                error={errors.enquiry_type}
                                            >
                                                <select
                                                    id="enquiry_type"
                                                    name="enquiry_type"
                                                    value={kind}
                                                    onChange={(event) => setKind(event.target.value)}
                                                    className={selectClass}
                                                    required
                                                >
                                                    <option value="" disabled>
                                                        Select an option
                                                    </option>
                                                    {types.map((type) => (
                                                        <option key={type.value} value={type.value}>
                                                            {type.description}
                                                        </option>
                                                    ))}
                                                </select>
                                            </Field>

                                            {/* An application swaps the company for the role and a CV. The role
                                                is optional, so an open application has somewhere to go. */}
                                            {asksForRole ? (
                                                <>
                                                    <div className="grid gap-5 sm:grid-cols-2">
                                                        {openings.length > 0 && (
                                                            <Field
                                                                label="Which role?"
                                                                htmlFor="career_opening_id"
                                                                error={errors.career_opening_id}
                                                            >
                                                                <select
                                                                    id="career_opening_id"
                                                                    name="career_opening_id"
                                                                    defaultValue={selected.role ?? ''}
                                                                    className={selectClass}
                                                                >
                                                                    <option value="">Open application</option>
                                                                    {openings.map((opening) => (
                                                                        <option key={opening.id} value={opening.id}>
                                                                            {opening.title}
                                                                        </option>
                                                                    ))}
                                                                </select>
                                                            </Field>
                                                        )}
                                                        <Field
                                                            label="Link to your CV"
                                                            htmlFor="cv_url"
                                                            error={errors.cv_url}
                                                            hint="LinkedIn, a portfolio, or a shared document."
                                                        >
                                                            <Input
                                                                id="cv_url"
                                                                name="cv_url"
                                                                type="url"
                                                                placeholder="e.g. https://linkedin.com/in/ada-obi"
                                                            />
                                                        </Field>
                                                    </div>
                                                    <Field
                                                        label="Or attach your CV"
                                                        htmlFor="cv_file"
                                                        error={errors.cv_file}
                                                        hint="PDF or Word, up to 5 MB."
                                                    >
                                                        <Input
                                                            id="cv_file"
                                                            name="cv_file"
                                                            type="file"
                                                            accept=".pdf,.doc,.docx"
                                                        />
                                                    </Field>
                                                </>
                                            ) : (
                                                <Field label="Company" htmlFor="company" error={errors.company}>
                                                    <Input
                                                        id="company"
                                                        name="company"
                                                        placeholder="e.g. Bright Future Ltd"
                                                        autoComplete="organization"
                                                    />
                                                </Field>
                                            )}

                                            <Field label="Message" htmlFor="description" error={errors.description}>
                                                <Textarea id="description" name="description" rows={6} required />
                                            </Field>

                                            <Turnstile action="contact" errors={errors} />

                                            <Button type="submit" disabled={processing} className="justify-self-start">
                                                Send enquiry
                                            </Button>
                                        </>
                                    )}
                                </Form>
                            </div>
                        )}
                    </CardContent>
                </Card>
            </section>

            <ContactLocations locations={locations} />

            <FaqSection faqs={faqs} />
        </SiteLayout>
    );
}
