import { Form, usePage } from '@inertiajs/react';

import { Field } from '@/components/field';
import { PageHeader } from '@/components/page-header';
import { Button } from '@/components/ui/button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card';
import { Checkbox } from '@/components/ui/checkbox';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Textarea } from '@/components/ui/textarea';
import WorkspaceLayout from '@/layouts/workspace-layout';
import { covers, type SharedProps } from '@/types';

interface SiteConfig {
    general: { name: string; email: string; phone: string; address: string; timezone: string };
    security: {
        registration: boolean;
        login_max_attempts: number;
        login_decay_seconds: number;
        password_history: number;
        activity_log_retention_days: number;
        two_factor: boolean;
        passkeys: boolean;
        captcha: boolean;
        email_code_sign_in: boolean;
        social_sign_in: boolean;
        social_providers_off: string[];
    };
    email: {
        verification: boolean;
        verification_strict: boolean;
        unverified_auto_delete: boolean;
        unverified_notice_days: number;
        unverified_delete_days: number;
    };
    accounts: {
        deletion: boolean;
        deletion_days: number;
        anonymize_after_deletion: boolean;
        inactivity_reminder: boolean;
        inactivity_reminder_days: number;
        data_export: boolean;
    };
    site: { cookie_banner: boolean; measurement_id: string };
    uploads: {
        user_image_limit: number;
        user_video_limit: number;
        max_image_size: number;
        convert_to_webp: boolean;
    };
    newsletter: { enabled: boolean; footer: boolean; popup: boolean; popup_delay: number };
}

function DaysField({
    name,
    label,
    error,
    hint,
    min,
    max,
    defaultValue,
}: {
    name: string;
    label: string;
    error?: string;
    hint?: string;
    min: number;
    max: number;
    defaultValue: number;
}) {
    return (
        <Field label={label} htmlFor={name} error={error} hint={hint}>
            <Input id={name} name={name} type="number" min={min} max={max} defaultValue={defaultValue} />
        </Field>
    );
}

function Switch({
    name,
    label,
    defaultChecked,
    disabled,
}: {
    name: string;
    label: string;
    defaultChecked: boolean;
    disabled: boolean;
}) {
    return (
        <Label htmlFor={name} className="font-normal">
            <Checkbox id={name} name={name} value="1" defaultChecked={defaultChecked} disabled={disabled} />
            {label}
        </Label>
    );
}

export default function SiteSettings({
    config,
    captchaConfigured,
    socialProviders,
}: {
    config: SiteConfig;
    captchaConfigured: boolean;
    socialProviders: { slug: string; label: string; configured: boolean }[];
}) {
    const { gates } = usePage<SharedProps>().props.auth;
    const readOnly = !covers(gates['config.site'], 'modify');

    return (
        <WorkspaceLayout title="Site settings">
            <PageHeader title="Site settings" description="Changes here take effect immediately, without a deploy." />

            <Form
                action="/app-splash/settings"
                method="put"
                options={{ preserveScroll: true }}
                className="grid max-w-3xl gap-6"
            >
                {({ errors, processing }) => (
                    <fieldset disabled={readOnly} className="grid gap-6">
                        <Card>
                            <CardHeader>
                                <CardTitle>Site</CardTitle>
                                <CardDescription>
                                    The name and contact details shown to visitors and in emails.
                                </CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-5 sm:grid-cols-2">
                                <Field label="Site name" htmlFor="name" error={errors.name}>
                                    <Input id="name" name="name" defaultValue={config.general.name} required />
                                </Field>
                                <Field label="Timezone" htmlFor="timezone" error={errors.timezone}>
                                    <Input
                                        id="timezone"
                                        name="timezone"
                                        defaultValue={config.general.timezone}
                                        required
                                    />
                                </Field>
                                <Field label="Contact email" htmlFor="email" error={errors.email}>
                                    <Input id="email" name="email" type="email" defaultValue={config.general.email} />
                                </Field>
                                <Field label="Phone" htmlFor="phone" error={errors.phone}>
                                    <Input id="phone" name="phone" defaultValue={config.general.phone} />
                                </Field>
                                <div className="sm:col-span-2">
                                    <Field label="Address" htmlFor="address" error={errors.address}>
                                        <Textarea
                                            id="address"
                                            name="address"
                                            rows={2}
                                            defaultValue={config.general.address}
                                        />
                                    </Field>
                                </div>
                            </CardContent>
                        </Card>

                        <Card>
                            <CardHeader>
                                <CardTitle>Security</CardTitle>
                                <CardDescription>
                                    Switching registration off closes the route, not just the link.
                                </CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-5">
                                <Switch
                                    name="registration"
                                    label="Allow new accounts to register"
                                    defaultChecked={config.security.registration}
                                    disabled={readOnly}
                                />
                                <Switch
                                    name="two_factor"
                                    label="Offer two-factor authentication with an authenticator app"
                                    defaultChecked={config.security.two_factor}
                                    disabled={readOnly}
                                />
                                <Switch
                                    name="passkeys"
                                    label="Offer passkeys for signing in with a fingerprint, face or device PIN"
                                    defaultChecked={config.security.passkeys}
                                    disabled={readOnly}
                                />
                                <div className="grid gap-1.5">
                                    <Switch
                                        name="captcha"
                                        label="Ask for a captcha on registration, password reset and the newsletter form"
                                        defaultChecked={config.security.captcha}
                                        disabled={readOnly}
                                    />
                                    <p className="text-xs text-muted-foreground">
                                        Cloudflare Turnstile. Sign-in only asks once an address has failed twice.
                                        {!captchaConfigured &&
                                            ' TURNSTILE_SITE_KEY and TURNSTILE_SECRET_KEY are not set, so it stays off until they are.'}
                                    </p>
                                </div>
                                <Switch
                                    name="email_code_sign_in"
                                    label="Offer signing in or signing up with an emailed code instead of a password"
                                    defaultChecked={config.security.email_code_sign_in}
                                    disabled={readOnly}
                                />
                                <div className="grid gap-2">
                                    <Switch
                                        name="social_sign_in"
                                        label="Offer sign-in with Google, GitHub or Facebook to members"
                                        defaultChecked={config.security.social_sign_in}
                                        disabled={readOnly}
                                    />
                                    <div className="ml-6 grid gap-2">
                                        {socialProviders.map((provider) => (
                                            <Label key={provider.slug} className="font-normal">
                                                <Checkbox
                                                    name="social_providers[]"
                                                    value={provider.slug}
                                                    defaultChecked={
                                                        !config.security.social_providers_off.includes(provider.slug)
                                                    }
                                                    disabled={readOnly}
                                                />
                                                {provider.label}
                                                {!provider.configured && (
                                                    <span className="text-xs text-muted-foreground">
                                                        (no keys in .env, so not offered)
                                                    </span>
                                                )}
                                            </Label>
                                        ))}
                                    </div>
                                </div>
                                <div className="grid gap-5 sm:grid-cols-3">
                                    <Field
                                        label="Sign-in attempts"
                                        htmlFor="login_max_attempts"
                                        error={errors.login_max_attempts}
                                        hint="Per address and client."
                                    >
                                        <Input
                                            id="login_max_attempts"
                                            name="login_max_attempts"
                                            type="number"
                                            min={1}
                                            max={50}
                                            defaultValue={config.security.login_max_attempts}
                                        />
                                    </Field>
                                    <Field
                                        label="Lockout (seconds)"
                                        htmlFor="login_decay_seconds"
                                        error={errors.login_decay_seconds}
                                    >
                                        <Input
                                            id="login_decay_seconds"
                                            name="login_decay_seconds"
                                            type="number"
                                            min={10}
                                            max={3600}
                                            defaultValue={config.security.login_decay_seconds}
                                        />
                                    </Field>
                                    <Field
                                        label="Password history"
                                        htmlFor="password_history"
                                        error={errors.password_history}
                                        hint="Earlier passwords refused. 0 is off."
                                    >
                                        <Input
                                            id="password_history"
                                            name="password_history"
                                            type="number"
                                            min={0}
                                            max={24}
                                            defaultValue={config.security.password_history}
                                        />
                                    </Field>
                                    <Field
                                        label="Keep activity for (days)"
                                        htmlFor="activity_log_retention_days"
                                        error={errors.activity_log_retention_days}
                                        hint="Older activity log entries are deleted nightly. 0 keeps everything; otherwise 30 to 3650."
                                    >
                                        <Input
                                            id="activity_log_retention_days"
                                            name="activity_log_retention_days"
                                            type="number"
                                            min={0}
                                            max={3650}
                                            defaultValue={config.security.activity_log_retention_days}
                                        />
                                    </Field>
                                </div>
                            </CardContent>
                        </Card>

                        <Card>
                            <CardHeader>
                                <CardTitle>Email verification</CardTitle>
                                <CardDescription>
                                    New accounts confirm their address with a six-digit code.
                                </CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                <Switch
                                    name="verification"
                                    label="Send a verification code on registration"
                                    defaultChecked={config.email.verification}
                                    disabled={readOnly}
                                />
                                <Switch
                                    name="verification_strict"
                                    label="Keep unverified members out of their workspace until they verify"
                                    defaultChecked={config.email.verification_strict}
                                    disabled={readOnly}
                                />
                                <Switch
                                    name="unverified_auto_delete"
                                    label="Warn members who never verify, then remove their accounts"
                                    defaultChecked={config.email.unverified_auto_delete}
                                    disabled={readOnly}
                                />
                                <div className="grid gap-5 sm:grid-cols-2">
                                    <DaysField
                                        name="unverified_notice_days"
                                        label="Warn after (days)"
                                        hint="Counted from sign-up."
                                        error={errors.unverified_notice_days}
                                        min={1}
                                        max={30}
                                        defaultValue={config.email.unverified_notice_days}
                                    />
                                    <DaysField
                                        name="unverified_delete_days"
                                        label="Remove after (days)"
                                        hint="Counted from sign-up; always after the warning."
                                        error={errors.unverified_delete_days}
                                        min={2}
                                        max={60}
                                        defaultValue={config.email.unverified_delete_days}
                                    />
                                </div>
                            </CardContent>
                        </Card>

                        <Card>
                            <CardHeader>
                                <CardTitle>Accounts</CardTitle>
                                <CardDescription>
                                    Deletion is a window, not an event: nothing is removed until it runs out.
                                </CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                <Switch
                                    name="account_deletion"
                                    label="Let members delete their own account"
                                    defaultChecked={config.accounts.deletion}
                                    disabled={readOnly}
                                />
                                <Switch
                                    name="anonymize_after_deletion"
                                    label="Keep an anonymized record when an account has history"
                                    defaultChecked={config.accounts.anonymize_after_deletion}
                                    disabled={readOnly}
                                />
                                <Switch
                                    name="data_export"
                                    label="Let members download a copy of their data"
                                    defaultChecked={config.accounts.data_export}
                                    disabled={readOnly}
                                />
                                <Switch
                                    name="inactivity_reminder"
                                    label="Send one reminder to members who have gone quiet"
                                    defaultChecked={config.accounts.inactivity_reminder}
                                    disabled={readOnly}
                                />
                                <div className="grid gap-5 sm:grid-cols-2">
                                    <DaysField
                                        name="account_deletion_days"
                                        label="Deletion window (days)"
                                        error={errors.account_deletion_days}
                                        min={1}
                                        max={365}
                                        defaultValue={config.accounts.deletion_days}
                                    />
                                    <DaysField
                                        name="inactivity_reminder_days"
                                        label="Quiet for (days)"
                                        error={errors.inactivity_reminder_days}
                                        min={1}
                                        max={365}
                                        defaultValue={config.accounts.inactivity_reminder_days}
                                    />
                                </div>
                            </CardContent>
                        </Card>

                        <Card>
                            <CardHeader>
                                <CardTitle>Analytics and cookies</CardTitle>
                                <CardDescription>
                                    The tag runs on public pages only, never in a workspace, and only after a visitor
                                    allows it.
                                </CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                <Field
                                    label="Google Analytics 4 measurement ID"
                                    htmlFor="measurement_id"
                                    error={errors.measurement_id}
                                    hint="Leave empty to switch analytics off. With an ID set, the cookie banner asks before anything optional loads."
                                >
                                    <Input
                                        id="measurement_id"
                                        name="measurement_id"
                                        placeholder="G-XXXXXXXXXX"
                                        defaultValue={config.site.measurement_id}
                                    />
                                </Field>
                                <Switch
                                    name="cookie_banner"
                                    label="Show the cookie banner"
                                    defaultChecked={config.site.cookie_banner}
                                    disabled={readOnly}
                                />
                            </CardContent>
                        </Card>

                        <Card>
                            <CardHeader>
                                <CardTitle>Uploads</CardTitle>
                                <CardDescription>
                                    The media libraries. Administrators have no quota: their library is the site's
                                    media.
                                </CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                <div className="grid gap-5 sm:grid-cols-3">
                                    <Field
                                        label="Videos per member"
                                        htmlFor="user_video_limit"
                                        error={errors.user_video_limit}
                                        hint="0 is no limit."
                                    >
                                        <Input
                                            id="user_video_limit"
                                            name="user_video_limit"
                                            type="number"
                                            min={0}
                                            max={10000}
                                            defaultValue={config.uploads.user_video_limit}
                                        />
                                    </Field>
                                    <Field
                                        label="Images per member"
                                        htmlFor="user_image_limit"
                                        error={errors.user_image_limit}
                                        hint="0 is no limit."
                                    >
                                        <Input
                                            id="user_image_limit"
                                            name="user_image_limit"
                                            type="number"
                                            min={0}
                                            max={100000}
                                            defaultValue={config.uploads.user_image_limit}
                                        />
                                    </Field>
                                    <Field
                                        label="Largest image (KB)"
                                        htmlFor="max_image_size"
                                        error={errors.max_image_size}
                                        hint="Between 64 and 20,480."
                                    >
                                        <Input
                                            id="max_image_size"
                                            name="max_image_size"
                                            type="number"
                                            min={64}
                                            max={20480}
                                            defaultValue={config.uploads.max_image_size}
                                        />
                                    </Field>
                                </div>
                                <Switch
                                    name="convert_to_webp"
                                    label="Save photos as WebP, scaled to 2560px on the longest side"
                                    defaultChecked={config.uploads.convert_to_webp}
                                    disabled={readOnly}
                                />
                            </CardContent>
                        </Card>

                        <Card>
                            <CardHeader>
                                <CardTitle>Newsletter</CardTitle>
                                <CardDescription>
                                    The sign-up form on the public pages. Turned off, the form disappears everywhere and
                                    stops accepting addresses.
                                </CardDescription>
                            </CardHeader>
                            <CardContent className="grid gap-4">
                                <Switch
                                    name="newsletter"
                                    label="Take newsletter sign-ups"
                                    defaultChecked={config.newsletter.enabled}
                                    disabled={readOnly}
                                />
                                <Switch
                                    name="newsletter_footer"
                                    label="Show the form in the footer"
                                    defaultChecked={config.newsletter.footer}
                                    disabled={readOnly}
                                />
                                <Switch
                                    name="newsletter_popup"
                                    label="Open a sign-up popup when no announcement is running"
                                    defaultChecked={config.newsletter.popup}
                                    disabled={readOnly}
                                />
                                <div className="sm:max-w-xs">
                                    <DaysField
                                        name="newsletter_popup_delay"
                                        label="Popup delay (seconds)"
                                        error={errors.newsletter_popup_delay}
                                        hint="How long a visitor is on a page before the popup opens."
                                        min={1}
                                        max={120}
                                        defaultValue={config.newsletter.popup_delay}
                                    />
                                </div>
                            </CardContent>
                        </Card>

                        {!readOnly && (
                            <div>
                                <Button type="submit" disabled={processing}>
                                    Save settings
                                </Button>
                            </div>
                        )}
                    </fieldset>
                )}
            </Form>
        </WorkspaceLayout>
    );
}
