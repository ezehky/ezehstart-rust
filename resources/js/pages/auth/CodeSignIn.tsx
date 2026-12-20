import { Form, Link, router } from '@inertiajs/react';

import { ConsentLabel } from '@/components/consent-label';
import { Field } from '@/components/field';
import { Turnstile } from '@/components/turnstile';
import { Button } from '@/components/ui/button';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import AuthLayout from '@/layouts/auth-layout';

type Step = 'email' | 'details' | 'code';

const copy: Record<Step, { title: string; description: string }> = {
    email: {
        title: 'Sign in with an email code',
        description:
            "Enter your email address and we'll send you a six-digit code. New here? We'll set your account up too.",
    },
    details: {
        title: 'Create your account',
        description: "Tell us who you are and we'll email a code to confirm your address. No password to remember.",
    },
    code: { title: 'Check your email', description: 'Enter the six-digit code we sent you.' },
};

export default function CodeSignIn({
    step,
    email,
    newAccount,
    policies,
}: {
    step: Step;
    email: string | null;
    newAccount: boolean;
    policies: { title: string; href: string }[];
}) {
    const startOver = () => router.delete('/login/code');

    return (
        <AuthLayout title={copy[step].title} description={copy[step].description}>
            {step === 'email' && (
                <Form action="/login/code" method="post" className="grid gap-5">
                    {({ errors, processing }) => (
                        <>
                            <Field label="Email" htmlFor="email" error={errors.email}>
                                <Input id="email" name="email" type="email" autoComplete="email" autoFocus required />
                            </Field>

                            <Turnstile action="code-sign-in" errors={errors} />

                            <Button type="submit" disabled={processing} className="w-full">
                                Continue
                            </Button>
                        </>
                    )}
                </Form>
            )}

            {step === 'details' && (
                <Form action="/login/code" method="put" className="grid gap-5">
                    {({ errors, processing }) => (
                        <>
                            <Field label="Email" htmlFor="email">
                                <Input id="email" value={email ?? ''} disabled readOnly />
                            </Field>

                            <Field label="Name" htmlFor="name" error={errors.name}>
                                <Input id="name" name="name" autoComplete="name" autoFocus required />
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

                            <Button type="submit" disabled={processing} className="w-full">
                                Email me a code
                            </Button>
                        </>
                    )}
                </Form>
            )}

            {step === 'code' && (
                <div className="grid gap-5">
                    <Form action="/login/code/verify" method="post" resetOnError className="grid gap-5">
                        {({ errors, processing }) => (
                            <>
                                <p className="text-sm text-muted-foreground">
                                    {newAccount ? 'To confirm your address and create your account, ' : 'To sign in, '}
                                    enter the code sent to <span className="font-medium text-foreground">{email}</span>.
                                </p>

                                <Field label="Code" htmlFor="code" error={errors.code}>
                                    <Input
                                        id="code"
                                        name="code"
                                        inputMode="numeric"
                                        autoComplete="one-time-code"
                                        maxLength={6}
                                        autoFocus
                                        required
                                        className="tracking-[0.5em]"
                                    />
                                </Field>

                                <Button type="submit" disabled={processing} className="w-full">
                                    {newAccount ? 'Create account' : 'Sign in'}
                                </Button>
                            </>
                        )}
                    </Form>

                    <Form action="/login/code/resend" method="post" className="text-center">
                        {({ processing }) => (
                            <Button type="submit" variant="link" size="sm" disabled={processing}>
                                Send another code
                            </Button>
                        )}
                    </Form>
                </div>
            )}

            <p className="mt-5 text-center text-sm text-muted-foreground">
                {step === 'email' ? (
                    <>
                        Prefer a password?{' '}
                        <Link href="/login" className="text-primary hover:underline">
                            Sign in with it
                        </Link>
                    </>
                ) : (
                    <button type="button" onClick={startOver} className="text-primary hover:underline">
                        Use a different email address
                    </button>
                )}
            </p>
        </AuthLayout>
    );
}
