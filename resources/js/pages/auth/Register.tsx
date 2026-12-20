import { Form, Link } from '@inertiajs/react';

import { Field } from '@/components/field';
import { Turnstile } from '@/components/turnstile';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { type SocialProvider, SocialSignIn } from '@/components/social-sign-in';
import AuthLayout from '@/layouts/auth-layout';

export default function Register({
    policies,
    socialProviders,
}: {
    policies: { title: string; href: string }[];
    socialProviders: SocialProvider[];
}) {
    return (
        <AuthLayout title="Create an account" description="It takes less than a minute.">
            <SocialSignIn providers={socialProviders} />
            <Form
                action="/register"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="grid gap-5"
            >
                {({ errors, processing }) => (
                    <>
                        <Field label="Name" htmlFor="name" error={errors.name}>
                            <Input id="name" name="name" autoComplete="name" autoFocus required />
                        </Field>

                        <Field label="Email" htmlFor="email" error={errors.email}>
                            <Input id="email" name="email" type="email" autoComplete="email" required />
                        </Field>

                        <Field
                            label="Password"
                            htmlFor="password"
                            error={errors.password}
                            hint="At least 8 characters, with letters and numbers."
                        >
                            <Input id="password" name="password" type="password" autoComplete="new-password" required />
                        </Field>

                        <Field
                            label="Confirm password"
                            htmlFor="password_confirmation"
                            error={errors.password_confirmation}
                        >
                            <Input
                                id="password_confirmation"
                                name="password_confirmation"
                                type="password"
                                autoComplete="new-password"
                                required
                            />
                        </Field>

                        <div className="grid gap-1.5">
                            <Label className="items-start font-normal leading-snug">
                                <Checkbox name="agreed_to_terms" value="1" className="mt-0.5" />
                                <span>
                                    <ConsentLabel policies={policies} />
                                </span>
                            </Label>
                            {errors.agreed_to_terms && (
                                <p className="text-sm text-destructive">{errors.agreed_to_terms}</p>
                            )}
                        </div>

                        <Turnstile action="register" errors={errors} />

                        <Button type="submit" disabled={processing} className="w-full">
                            Create account
                        </Button>

                        <p className="text-center text-sm text-muted-foreground">
                            Already registered?{' '}
                            <Link href="/login" className="text-primary hover:underline">
                                Sign in
                            </Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}

/** Every policy is one click away from its checkbox: agreeing to terms you can't reach isn't consent. */
function ConsentLabel({ policies }: { policies: { title: string; href: string }[] }) {
    if (policies.length === 0) {
        return <>I agree to the terms of service and privacy policy.</>;
    }

    return (
        <>
            I agree to the{' '}
            {policies.map((policy, index) => (
                <span key={policy.href}>
                    <a
                        href={policy.href}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="text-primary hover:underline"
                    >
                        {policy.title}
                    </a>
                    {index < policies.length - 2 ? ', ' : index === policies.length - 2 ? ' and ' : ''}
                </span>
            ))}
            .
        </>
    );
}
