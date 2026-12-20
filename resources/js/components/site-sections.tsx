import { ChevronDown, Eye, Mail, MapPin, Phone } from 'lucide-react';

import type { ContactLocation, Faq } from '@/types';

/** The questions as an accordion. Renders nothing when there are none. */
export function FaqSection({ faqs }: { faqs: Faq[] }) {
    if (faqs.length === 0) {
        return null;
    }

    return (
        <section id="faqs" className="mx-auto w-full max-w-3xl px-4 py-20 md:px-8">
            <h2 className="mb-8 text-center text-3xl font-semibold tracking-tight">Frequently asked questions</h2>
            <div className="divide-y rounded-xl border">
                {faqs.map((faq) => (
                    <details key={faq.id} className="group px-5">
                        <summary className="flex cursor-pointer list-none items-center justify-between gap-4 py-4 font-medium">
                            {faq.question}
                            <ChevronDown className="size-4 shrink-0 text-muted-foreground transition-transform group-open:rotate-180" />
                        </summary>
                        {/* Sanitised on save by actions::rich_text... */}
                        <div
                            className="rich-text pb-5 text-muted-foreground"
                            dangerouslySetInnerHTML={{ __html: faq.answer }}
                        />
                    </details>
                ))}
            </div>
        </section>
    );
}

/** The offices or contact points set on Contact locations. Renders nothing when there are none. */
export function ContactLocations({ locations }: { locations: ContactLocation[] }) {
    if (locations.length === 0) {
        return null;
    }

    return (
        <section id="contact" className="border-t bg-muted/30">
            <div className="mx-auto w-full max-w-6xl px-4 py-20 md:px-8">
                <h2 className="mb-8 text-3xl font-semibold tracking-tight">Get in touch</h2>
                <div className="grid gap-6 md:grid-cols-2 lg:grid-cols-3">
                    {locations.map((location) => (
                        <article
                            key={location.label}
                            className="grid content-start gap-3 rounded-xl border bg-card p-5"
                        >
                            <h3 className="font-semibold">{location.label}</h3>
                            {location.address && (
                                <p className="flex gap-2 text-sm whitespace-pre-line text-muted-foreground">
                                    <MapPin className="mt-0.5 size-4 shrink-0" />
                                    {location.address}
                                </p>
                            )}
                            {location.phones.map((phone) => (
                                <a
                                    key={phone}
                                    href={`tel:${phone.replace(/\s/g, '')}`}
                                    className="flex items-center gap-2 text-sm hover:underline"
                                >
                                    <Phone className="size-4 text-muted-foreground" />
                                    {phone}
                                </a>
                            ))}
                            {location.emails.map((email) => (
                                <a
                                    key={email}
                                    href={`mailto:${email}`}
                                    className="flex items-center gap-2 text-sm hover:underline"
                                >
                                    <Mail className="size-4 text-muted-foreground" />
                                    {email}
                                </a>
                            ))}
                            {location.map && (
                                <iframe
                                    src={location.map}
                                    title={`Map of ${location.label}`}
                                    loading="lazy"
                                    referrerPolicy="no-referrer-when-downgrade"
                                    className="mt-2 h-48 w-full rounded-md border"
                                />
                            )}
                        </article>
                    ))}
                </div>
            </div>
        </section>
    );
}

/** Shown over a page rendered for an editor: what readers will see, before they can see it. */
export function PreviewBanner({ what }: { what: string }) {
    return (
        <div
            role="status"
            className="sticky top-0 z-40 border-b bg-amber-100 text-amber-950 dark:bg-amber-950 dark:text-amber-100"
        >
            <div className="mx-auto flex w-full max-w-6xl items-center gap-2 px-4 py-2 text-sm md:px-8">
                <Eye className="size-4" />
                Preview of {what}. Readers can&apos;t see this yet, and nothing here is counted.
                <button type="button" onClick={() => window.history.back()} className="ml-auto font-medium underline">
                    Back
                </button>
            </div>
        </div>
    );
}
