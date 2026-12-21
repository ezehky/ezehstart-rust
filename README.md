# Ezeh Start for Rust

A starter kit on [Laravel for Rust](https://laravel.com/rust/docs) with an Inertia + React +
TypeScript + Tailwind frontend. It ports the PHP [Ezeh Start](https://github.com/ezehky/ezehstart)
kit: the features a project needs on day one, and a written house style that keeps everything
added later looking like it was there from the start.

## What ships

**Two workspaces.** Members sign in at `/app`, administrators at `/app-splash`. The account
type decides which one an account belongs to. Each workspace checks the account's status and
verification, and records when it was last seen. Account screens are routed in both.

**Authentication.** Password sign-in and registration, password reset and email verification
by six-digit code, and sign-in by an emailed code alone. Every emailed code is hashed. It is
destroyed after five wrong guesses, and a new one can't be sent within 60 seconds. Password
reset never reveals whether an address has an account. A password is optional: an account
made by a code, a passkey or a provider has none until its owner sets one.

**Sign-in hardening:**

- A login throttle.
- Password strength rules, and a history check that refuses a reused password.
- TOTP two-factor with encrypted recovery codes and remembered devices.
- Passkeys (WebAuthn, including passkey-only sign-up).
- Social sign-in with Google, GitHub and Facebook.
- Cloudflare Turnstile on guest forms.
- Impersonation of members, logged at both ends and capped at an hour.

**Roles and gates.** Roles are database rows, and each admin screen declares the lowest access
level it needs: view, modify, create or full. The route checks it; the frontend only hides
controls. Every admin write lands in the activity log, which a sweep prunes once a retention
window is set.

**Accounts over time:**

- Deletion is a window, not an event: an account is scheduled, reminded, then anonymized.
- Unverified accounts are swept.
- Inactive members get a reminder.
- Members can export their personal data.
- Consent is recorded against the exact version of each policy accepted. Policies are
  versioned and superseded, never edited.

**Admin listings.** Every listing is one table definition. It gives sortable, hideable columns
with per-account preferences, date ranges, and export to CSV, Excel or a printable PDF. It also
gives bulk delete behind a confirmation, and CSV/XLSX import where a listing takes one.

**Content:**

- A blog with categories, tags, authors held to their own posts, scheduled publishing and
  previews.
- FAQs.
- Announcements and a newsletter popup.
- Careers, and a contact form whose enquiries admins manage (CVs on a private disk).
- An image library with crops and usage tracking.
- A video library that stores provider references, never raw URLs.
- Rich text is sanitized before it is stored.

**Email:**

- A pluggable mailer: Resend, Brevo or SMTP, or the log until one is picked.
- A block-based campaign builder with saved sections and templates.
- Scheduled campaigns that never mail an address twice, and a signed one-click unsubscribe.
- Templates can stand in for the built-in system emails.

**Money:**

- A ledger where a balance is always a sum and never a stored number.
- Display currencies.
- Eight payment gateways: Paystack, Stripe, Flutterwave, PayPal, OPay, Monnify, Korapay and
  Bachs. Nothing the browser brings back is believed, and every webhook is stored, deduped and
  verified with the vendor.
- Refunds.
- Split payments through subaccounts (Paystack, Flutterwave, Monnify).
- Subscriptions with card-less trials, billed through Paystack, Stripe, Flutterwave or PayPal.
- Optional redacted tracing of every vendor call.

**The rest:**

- In-app notifications with per-account switches.
- Countries and regions as reference data.
- Branding, and a brand colour that recolours the whole UI without a rebuild.
- File storage on the local disk or Cloudflare R2.
- Site settings, with a raw JSON editor for full-access admins.

## Getting started

Requirements: Rust (stable), Node.js and the database named in `.env`.

```bash
cp .env.example .env      # then fill in APP_KEY, the database and APP_URL
npm install
laravel migrate           # or: cargo run -- migrate
laravel db:seed           # roles, notification types, countries, site settings, an admin
npm run dev               # server, queue worker and Vite together, each restarting on change
```

The seeder creates `admin@example.test` / `password`. **Change it** in
`database/seeders/mod.rs` before this becomes a real project.

### In production

A live install needs both of these running:

- **A queue worker** (`laravel queue:work`): payment webhooks and queued mail are processed on
  the queue.
- **The scheduler**, which runs ten commands:

| Command | When |
| --- | --- |
| `activity:prune-logs` | Daily. Does nothing until a retention window is set. |
| `payments:prune-traces` | Daily |
| `account:send-deletion-reminders` | Daily |
| `account:process-deletions` | Daily |
| `account:prune-unverified` | Daily |
| `account:send-inactivity-reminders` | Daily |
| `blog:publish-scheduled` | Every minute |
| `email:send-campaigns` | Every minute |
| `payments:reconcile` | Every ten minutes |
| `subscriptions:sync` | Hourly |

Each sweep takes `--dry-run`.

### Optional keys

Every secret stays in `.env`; no admin screen shows or stores one.

- `TURNSTILE_SITE_KEY` and `TURNSTILE_SECRET_KEY` turn on the captcha. The switch does nothing
  without both.
- `RESEND_API_KEY`, `BREVO_API_KEY` or the `MAIL_*` SMTP keys are for the provider picked under
  Email settings › Delivery.
- `R2_*` is for Cloudflare R2 storage.
- `GOOGLE_*`, `GITHUB_*` and `FACEBOOK_*` (`_CLIENT_ID` / `_CLIENT_SECRET`) are for social
  sign-in. Register `APP_URL/auth/{provider}/callback` with each provider.
- The payments block holds each gateway's keys. A gateway is offered once every key it needs is
  set, and its webhook URL is `/webhooks/payments/{vendor}`.
- `PAYMENTS_TRACING=true` records every vendor call, redacted, for
  `PAYMENTS_TRACING_RETENTION` days. Leave it off unless you are diagnosing an integration.

## Working on it

```bash
cargo test                    # the suite
cargo test payments           # tests whose names match
cargo clippy --all-targets    # lint
cargo fmt                     # format
npm run types:check           # typecheck the frontend
npm run check:fix             # lint and format the frontend
npm run build                 # build assets (npm run build:ssr for SSR)
laravel route:list            # every route
```

The full suite compiles the whole project and is heavy. While working on one area, run that
area's test files, for example `cargo test --test payments`.

## Layout

| Path | What lives there |
| --- | --- |
| `src/app.rs` | Application configuration, migrations, auth, routing and middleware |
| `src/routes/` | Route definitions |
| `src/http/handlers/` | Request handlers, by workspace and resource |
| `src/actions/` | The domain rules (payments, ledger, two-factor, imports and the rest), one module each |
| `src/models/` | Models, with each one's factory alongside it |
| `src/console/` | Console commands and the schedule |
| `src/tables/` | The admin listing machinery and its exports |
| `database/migrations/` | Forward-only migrations |
| `resources/js/pages/` | Inertia React pages |
| `tests/` | Feature tests |

## The house style

The rules are in **[`AGENTS.md`](AGENTS.md)**: one paragraph per subsystem on how it works and
what it must never do. Read the paragraph for a subsystem before changing it. AI agents load
the same file, and the skills under `.agents/skills/` point them at the framework docs for the
installed version.

The short version:

- Handlers stay lean and resource-shaped (`index`, `show`, `store`, `update`, `destroy`). An
  operation that doesn't fit becomes its own sub-resource module, not a custom verb.
- Domain rules live in `src/actions/`. There are no repositories and no wrapper layers.
- A gated admin screen adds its key to `ADMIN_GATES` and declares its level on the route.
- Every admin write is logged with the before and after where something changed.
- Every destructive action confirms through `<ConfirmDialog>`, never `window.confirm`.
- Site settings live in the typed `SiteConfig`, with a serde default for every field.
- UI is shadcn/ui copied into `resources/js/components/ui`.

## Still to come

These are being ported from the PHP kit:

- A `payments:health` check.
- Fee terms for payments from outside the home country.
- Evidence uploads for bank transfers.
- Subscription refunds.
- A broadcast for new posts.
- Owner notices when an upload changes.
- A currency switcher for visitors.
- A private R2 bucket.
- Languages.

## License

Open source under the [MIT License](LICENSE.md). The legal pages and policies the kit serves
are placeholders that show the shape of a policy. They are not legal advice, and shipping the
tools for consent and deletion doesn't by itself make an application compliant with any law.
