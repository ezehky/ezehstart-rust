import { Link } from '@inertiajs/react';
import { Briefcase, MapPin } from 'lucide-react';

import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import SiteLayout from '@/layouts/site-layout';
import { cn } from '@/lib/utils';

interface Opening {
    id: number;
    slug: string;
    title: string;
    department: string;
    team: string | null;
    location: string;
    employment_type: string;
    summary: string;
}

export default function Careers({
    openings,
    departments,
    department,
}: {
    openings: Opening[];
    departments: { value: string; label: string }[];
    department: string | null;
}) {
    const filters = [{ value: null, label: 'All roles' }, ...departments];

    return (
        <SiteLayout>
            <section className="mx-auto w-full max-w-6xl px-4 pt-16 md:px-8">
                <div className="max-w-2xl">
                    <p className="font-semibold text-primary">Careers</p>
                    <h1 className="mt-3 text-4xl font-semibold tracking-tight md:text-5xl">Work with us</h1>
                    <p className="mt-5 text-lg text-muted-foreground">
                        The roles we are hiring for now. Applying takes a minute: pick a role and send us a note with
                        your CV.
                    </p>
                </div>
            </section>

            <section className="mx-auto grid w-full max-w-4xl gap-6 px-4 py-12 md:px-8">
                {departments.length > 1 && (
                    <nav className="flex flex-wrap gap-2" aria-label="Departments">
                        {filters.map((filter) => (
                            <Button
                                key={filter.value ?? 'all'}
                                asChild
                                size="sm"
                                variant={filter.value === department ? 'default' : 'outline'}
                            >
                                <Link
                                    href={filter.value ? `/careers?department=${filter.value}` : '/careers'}
                                    preserveScroll
                                >
                                    {filter.label}
                                </Link>
                            </Button>
                        ))}
                    </nav>
                )}

                {openings.length === 0 ? (
                    <div className="rounded-xl border p-8 text-center">
                        <p className="font-medium">No open roles right now.</p>
                        <p className="mt-1 text-sm text-muted-foreground">
                            You can still{' '}
                            <Link href="/contact?type=job_application" className="text-primary hover:underline">
                                send us an open application
                            </Link>
                            .
                        </p>
                    </div>
                ) : (
                    <ul className="grid gap-4">
                        {openings.map((opening) => (
                            <li
                                key={opening.id}
                                className={cn('grid gap-3 rounded-xl border bg-card p-6 sm:grid-cols-[1fr_auto]')}
                            >
                                <div className="grid gap-2">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <h2 className="text-lg font-semibold">{opening.title}</h2>
                                        <Badge variant="secondary">{opening.department}</Badge>
                                    </div>
                                    <p className="flex flex-wrap gap-x-4 gap-y-1 text-sm text-muted-foreground">
                                        <span className="flex items-center gap-1.5">
                                            <MapPin className="size-4" /> {opening.location}
                                        </span>
                                        <span className="flex items-center gap-1.5">
                                            <Briefcase className="size-4" /> {opening.employment_type}
                                            {opening.team && ` · ${opening.team}`}
                                        </span>
                                    </p>
                                    <p className="text-sm whitespace-pre-line">{opening.summary}</p>
                                </div>
                                <Button asChild className="self-start">
                                    <Link href={`/contact?role=${opening.slug}#contact-form`}>Apply</Link>
                                </Button>
                            </li>
                        ))}
                    </ul>
                )}

                {openings.length > 0 && (
                    <p className="text-center text-sm text-muted-foreground">
                        Don&apos;t see your role?{' '}
                        <Link href="/contact?type=job_application" className="text-primary hover:underline">
                            Send an open application
                        </Link>
                    </p>
                )}
            </section>
        </SiteLayout>
    );
}
