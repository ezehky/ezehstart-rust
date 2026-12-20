import { router } from '@inertiajs/react';
import { useState } from 'react';

import { Field } from '@/components/field';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';

type Purpose = 'set-password' | 'disable-two-factor' | 'delete-account';

/**
 * The password on an account that has one; otherwise a code emailed for this one change, since
 * an account made by an email code, a passkey or a provider has no password to type.
 */
export function ConfirmIdentity({
    hasPassword,
    purpose,
    prefix,
    errors,
    id,
    passwordName = 'password',
    passwordLabel = 'Password',
}: {
    hasPassword: boolean;
    purpose: Purpose;
    prefix: string;
    errors: Record<string, string | undefined>;
    id: string;
    passwordName?: string;
    passwordLabel?: string;
}) {
    const [sending, setSending] = useState(false);
    const [sent, setSent] = useState(false);

    if (hasPassword) {
        return (
            <Field label={passwordLabel} htmlFor={id} error={errors[passwordName]}>
                <Input id={id} name={passwordName} type="password" autoComplete="current-password" required />
            </Field>
        );
    }

    const sendCode = () => {
        setSending(true);
        router.post(
            `${prefix}/security/confirmation-codes`,
            { purpose },
            {
                preserveScroll: true,
                preserveState: true,
                onSuccess: () => setSent(true),
                onFinish: () => setSending(false),
            },
        );
    };

    return (
        <div className="grid gap-2">
            <Field
                label="Code from your email"
                htmlFor={id}
                error={errors.email_code}
                hint="Your account has no password, so we confirm it's you with a code instead."
            >
                <div className="flex gap-2">
                    <Input
                        id={id}
                        name="email_code"
                        inputMode="numeric"
                        autoComplete="one-time-code"
                        maxLength={6}
                        required
                        className="tracking-[0.4em]"
                    />
                    <Button type="button" variant="outline" disabled={sending} onClick={sendCode}>
                        {sent ? 'Send again' : 'Email me a code'}
                    </Button>
                </div>
            </Field>
        </div>
    );
}
