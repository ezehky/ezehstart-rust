# Laravel for Rust Application

This is a full-stack Laravel for Rust application with an Inertia + React + TypeScript + Tailwind frontend.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — Database migrations.
- `resources/js/pages/` — Inertia React page components.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## House Style (Ezeh Start)

This kit ports the PHP Ezeh Start starter kit. These rules carry its conventions over; extend them as features land.

- **Two workspaces, fixed in code.** `UserType` decides where an account signs in: members at `/app`, admins at `/app-splash`. Each group runs `workspace(UserType::…)` (status, type, strict verification, last seen). Account screens (`handlers/account/`) are routed in both groups.
- **Roles are rows; gates are a ladder.** An admin screen declares the lowest `GateAccess` it needs with `gate("key", Level)` on its route. A new gated screen adds its key to `ADMIN_GATES` first. The frontend hides controls with `covers()`, but the route middleware is the actual check.
- **Every admin write is logged** with `ActivityLog::entry(..).by(&admin).from(&request).save()`, including `changes(original, new)` where something was edited.
- **Every destructive action confirms through `<ConfirmDialog>`**, never `window.confirm`.
- **Emailed codes go through `actions::OneTimeCode`**: hashed, destroyed after 5 wrong guesses, no resend inside 60 seconds. Password reset never reveals whether an address has an account.
- **Site settings live in `SiteConfig`** (`models/site_setting.rs`). Every field has a serde default, so add a key there first, then its form field.
- **Password changes go through `actions::passwords`**, so the history check and pruning always run.
- **Deletion is a window, not an event.** Member deletion goes through `actions::account_deletion` (schedule, cancel, finalize). An anonymized account keeps its row with `deleted_at` set, so every listing filters `User::is_live()`; only the deleted-accounts screen shows the rest.
- **Impersonation goes through `actions::impersonation`.** Members only, the real identity kept in the session, both ends logged, one hour at most. A route that changes the account sits behind `not_impersonating`.
- **Sweeps read their switches on every run** (`src/console/accounts.rs`) and claim each account with a conditional update or a unique insert, so overlapping runs never mail twice. Each takes `--dry-run`.
- **Two-factor goes through `actions::two_factor`.** Sign-in parks the account in the session and signs nothing in until the second factor passes. Each time step is accepted once, recovery codes are encrypted and shown only in the flash that creates them, and a remembered device keeps only a hash of its token.
- **Admin listings are `tables::Table`s.** A listing declares its columns once (`Column::new(..).sortable().locked()`), reads `Query<TableState>` for sort and date range, and renders `<DataTable>`. Its export handler reuses the same `listing()` query plus `Selection` and goes through `tables::export`, which logs it. Hidden columns live in each account's `preferences`. Filters and sort stay in the URL, so pagination uses `.with_query_string()`.
- **Passkeys go through `actions::passkeys`** (`webauthn-rs`, pure-Rust crypto). Every challenge demands user verification and a discoverable key, so passkey sign-in skips the TOTP prompt; ceremony state sits in the session under its own key and is pulled, so an answer is checked once. A key is found by its credential id *and* the account's random `user_handle`. Sign-in runs the same throttle, status check and audit entry as a password; the `security.passkeys` switch closes the routes, not just the buttons. The relying party is `APP_URL`'s host.
- **Rich text is cleaned with `actions::rich_text::sanitize` before it is stored**, from every screen that has an editor, and rendered inside `.rich-text`. The Tiptap editor is a convenience, not a guard.
- **Policies are versioned, never edited.** Published text is superseded through `actions::policies::publish`; a consent row points at the exact version accepted. Registration records consent inside the same transaction as the account, and a member owes consent again whenever a new version goes into force.
- **Library images go through `actions::image_library`.** The stored path is written once: a rename changes the title and a crop rewrites the same file, so pages using an image never break. Anything that embeds an image records it with `sync_usages`, which is what stops a delete. A member's media is always private and stays out of the admin library; admins reach it only from the member's page.
- **A video is a reference, never a URL.** `actions::video_library` stores a `VideoProvider` and the provider's id, and the player address is rebuilt from the pair (`embed_url`). A host with no `VideoProvider` case can't be framed: `rich_text::sanitize` rebuilds every iframe from its resolved id and drops the rest. Image and video folders share `actions::media_folders`.
- **Posts go through `actions::blog`.** It sanitizes the body, syncs categories and tags, and records the cover and every library image (`data-image-id`) and video in the body as usages. Readers only reach `blog::published()` / `Post::live()`: published *and* past its date. An account holding the `author` role is held to its own posts unless it also has full `content.blogs`; listings, counts and exports go through `blog::scoped`. Categories are grouped by `CategoryGroup`, so a later products feature reuses the table.
- **Uploads go through `actions::file_storage`.** It writes each new file to the active disk (`public` or `r2`) and the row records where the file landed, so flipping the File storage switch moves nothing; the batched sync does. R2 keys stay in `.env` (`config::services::R2`) and are never saved or shown. Read and delete through the row's `disk`, and build URLs with `file_storage::url`, never by hand.
- **Money goes through `actions::ledger`.** A balance is never stored: it is the sum of confirmed `balance`-wallet rows (`ledger::balance_for`), in minor units of the default currency. `ledger::record` writes the row, its charges, meta and before/after snapshot inside `db::transaction_with_attempts`; `ledger::settle` claims a pending row with a conditional update, so a settled row is never settled twice. Other currencies are display rates in hundred-millionths (`RATE_SCALE`), converted only on screen (`lib/money.ts`); a member's pick of the default is stored as `None`. An account with ledger rows is history: it is anonymized, never deleted, and never pruned as unverified.
- **Gateway payments go through `actions::payments`.** Nothing the browser brings back is believed: the callback, the signed webhook (stored, deduped by `(vendor, event_key)`, worked by the queued `ProcessPaymentWebhook`) and the `payments:reconcile` sweep all call `payments::verify`, which asks the vendor and settles through `ledger::claim`. A short or wrong-currency payment is held with `failure_reason`, never credited. Vendor drivers in `actions::gateways` (Paystack, Stripe, Flutterwave, PayPal, OPay, Monnify, Korapay, Bachs) only translate and make no ledger decisions; each converts the ledger's minor units to what its vendor takes at the boundary, and token-based vendors cache their token through `cached_token`. Only `PaymentVendor::bills_subscriptions` vendors are offered for a plan; keys stay in `config::services::PaymentKeys`, and every vendor payload is `payments::redact`ed before it is stored. A processing fee goes on purchases only, as its own charge row. Refunds go through `actions::refunds`, which counts in-flight refunds against what is left.
- **Subscriptions go through `actions::subscriptions`.** Code asks `allows` / `limit_for` about a `SubscriptionFeature`, never about a plan's name; a plan that includes another grants everything in it, and an account with no subscription is on the free plan. A trial is card-less (no vendor) and offered once. The first payment is a normal checkout (Direct, wallet None, no processing fee) whose confirmation in `payments::verify` activates the row; renewals come by webhook, are verified with the vendor, and are written once per vendor payment id. Status changes are claimed with conditional updates, and `subscriptions:sync` (hourly, `--dry-run`) ends lapsed trials and finished cancellations. Prices are switched off, never deleted, and a changed amount empties the vendor copies (`SubscriptionPlanVendor`).
- **Mail goes through the `site` mailer (`actions::mail_delivery`).** It reads the provider picked on Email settings > Delivery (`SiteConfig.mail`) on every send; a provider missing its `.env` keys (`config::services::MailKeys`) is never used and mail goes to the log instead. An email left on MAIL_FROM_ADDRESS takes the Sender tab's address and reply-to; a mailable that names its own sender keeps it. Resend, Brevo and SMTP are thin transports that make no decisions. Switching providers needs full access; a test email goes through the provider on screen and reports the provider's own answer.
- **The newsletter is a list of addresses, not accounts.** `actions::newsletter` subscribes (linking a member with the same address), unsubscribes by setting `unsubscribed_at`, and builds the signed unsubscribe link, which also takes a one-click POST. Erasing an account forgets its address. The public popup is the newest live `Announcement` (`Announcement::current`), else the plain sign-up while its switch is on; an announcement only carries the form while sign-ups are open. Announcements go through `actions::announcements`, which records the picture as an image usage.
- **Campaigns go through `actions::email_campaigns`.** Content is `EmailContent` blocks sent from the builder as JSON text and cleaned by `email_content::parse_content` (hex colours, safe links, sanitized markup) before it is stored; `email_render` turns blocks into table HTML and fills `{{merge.tags}}`, escaping every value. Saved sections are read at render time, templates are copied. Sending is scheduling: `email:send-campaigns` (every minute, `--dry-run`) claims a due campaign with a conditional update, writes one recipient row per address (unique per campaign), and claims each row before queueing it, so overlapping runs never mail twice. Every audience leaves out addresses that unsubscribed (`newsletter::opted_out`), and the unsubscribe link is signed per address, so anyone can opt out without being on the list. A sender must be one of the site's own addresses or at the custom domain. A sent campaign is a record; a repeat is a new row (`recurs_from_id`). Blocks that read the site (posts by `PostQuery`, related posts, logos and socials from `SiteConfig.branding`) are read at render time, so they always show what is live. A template can stand in for a `SystemEmail`: the send site asks `email_templates::system_mail` with the email's own tokens and falls back to the built-in mailable when nothing is assigned or the design has no blocks, so a slot is never left broken. A new slot is a `SystemEmail` case plus that fallback at its send site.
- **Branding lives in `SiteConfig.branding`**: logos are library image ids (recorded as usages under `Branding::USAGE_TYPE`), and social handles are kept as typed and turned into links by `SocialPlatform::url_for`.
- **The brand colour is data, not a build.** `SiteConfig.brand` holds a `BrandPalette` (a preset's hex is read from the enum; only Custom reads the stored one), and `actions::brand_colour` derives the eleven-shade scale in OKLCH with the chosen hex on brand-600. The root view prints those `--color-brand-*` variables over app.css (nothing for the compiled teal), and `--primary`/`--ring` read from the scale, so style with `primary` or `brand-*`, never a fixed teal. A save answers with `inertia::location` because the colour lives in `<head>`. New email designs start from `EmailDesign::on_brand`.
- **The public site uses `SiteLayout`** (or `AuthLayout`), which mounts the cookie banner and the analytics tag. Workspaces never do, and send `X-Robots-Tag: noindex`; robots.txt never names a workspace. Set titles, descriptions and JSON-LD on the server with `head::merge`, not with Inertia's `<Head>`.
- **UI is shadcn/ui** copied into `resources/js/components/ui`. Pages use `WorkspaceLayout` or `AuthLayout`.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
- `upgrading-laravel-rust` — Upgrading `laravel-rust` to the latest release and applying applicable changes from the bundled `docs/upgrade.md`.
