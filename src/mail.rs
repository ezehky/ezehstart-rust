use laravel::mail::Mailable;

/// Sent on registration, carrying the first verification code when verification is on.
#[derive(Mailable)]
#[mail(subject = "Welcome to {app_name}")]
pub struct Welcome {
    pub app_name: String,
    pub name: String,
    pub code: Option<String>,
    pub minutes: i64,
}

#[derive(Mailable)]
#[mail(subject = "Your verification code")]
pub struct VerificationCode {
    pub name: String,
    pub code: String,
    pub minutes: i64,
}

#[derive(Mailable)]
#[mail(subject = "Your password reset code")]
pub struct PasswordResetCode {
    pub name: String,
    pub code: String,
    pub minutes: i64,
}

#[derive(Mailable)]
#[mail(subject = "Your account is scheduled for deletion")]
pub struct AccountDeletionScheduled {
    pub app_name: String,
    pub name: String,
    pub date: String,
    pub cancel_url: String,
}

#[derive(Mailable)]
#[mail(subject = "Your account will be deleted {lead}")]
pub struct AccountDeletionReminder {
    pub app_name: String,
    pub name: String,
    pub lead: String,
    pub date: String,
    pub cancel_url: String,
}

#[derive(Mailable)]
#[mail(subject = "Your account is no longer scheduled for deletion")]
pub struct AccountDeletionCancelled {
    pub app_name: String,
    pub name: String,
}

#[derive(Mailable)]
#[mail(subject = "Please verify your email address")]
pub struct UnverifiedAccountWarning {
    pub app_name: String,
    pub name: String,
    pub days: i64,
    pub url: String,
}

#[derive(Mailable)]
#[mail(subject = "We missed you at {app_name}")]
pub struct InactivityReminder {
    pub app_name: String,
    pub name: String,
    pub days_away: i64,
    pub url: String,
}

/// A service notice, not marketing: it links to the version now in force.
#[derive(Mailable)]
#[mail(subject = "We have updated our {title}")]
pub struct PolicyUpdated {
    pub app_name: String,
    pub name: String,
    pub title: String,
    pub intro: Option<String>,
    pub date: String,
    pub url: String,
}

/// One campaign, rendered for one reader. Built by hand rather than derived: the body is the
/// finished HTML from `actions::email_render`, and the unsubscribe headers let mail clients
/// offer one-click unsubscribe (RFC 8058).
pub struct CampaignMail {
    pub from: laravel::mail::Address,
    pub reply_to: Option<String>,
    pub subject: String,
    pub html: String,
    pub text: String,
    pub unsubscribe_url: String,
}

impl Mailable for CampaignMail {
    fn build(&self) -> laravel::Result<laravel::mail::Message> {
        let mut message = laravel::mail::Message::new()
            .from(self.from.clone())
            .subject(&self.subject)
            .html(self.html.clone())
            .text(self.text.clone())
            .header("List-Unsubscribe", format!("<{}>", self.unsubscribe_url))
            .header("List-Unsubscribe-Post", "List-Unsubscribe=One-Click");

        if let Some(reply_to) = &self.reply_to {
            message = message.reply_to(reply_to.as_str());
        }

        Ok(message)
    }
}

/// A system email redesigned in the builder, standing in for its built-in mailable. Its
/// sender is the site's, like the email it replaces.
pub struct SystemMail {
    pub slot: crate::models::SystemEmail,
    pub subject: String,
    pub html: String,
    pub text: String,
}

impl Mailable for SystemMail {
    fn build(&self) -> laravel::Result<laravel::mail::Message> {
        Ok(laravel::mail::Message::new()
            .subject(&self.subject)
            .html(&self.html)
            .text(&self.text))
    }
}

/// Signs an account in, or creates one, from the sign-in-by-email page.
#[derive(Mailable)]
#[mail(subject = "Your sign-in code")]
pub struct SignInCode {
    pub name: String,
    pub code: String,
    pub minutes: i64,
    pub new_account: bool,
}

/// Stands in for the password on an account that has none, before something that changes it.
#[derive(Mailable)]
#[mail(subject = "Your confirmation code")]
pub struct ConfirmationCode {
    pub name: String,
    pub code: String,
    pub minutes: i64,
    pub purpose: String,
}

/// The contact form's notice to the site's own address. Replying answers the sender.
#[derive(Mailable)]
#[mail(subject = "New {kind} enquiry from {name}")]
pub struct EnquiryReceived {
    pub app_name: String,
    pub name: String,
    #[mail(reply_to)]
    pub email: String,
    pub kind: String,
    pub company: Option<String>,
    pub role: Option<String>,
    pub cv_url: Option<String>,
    pub has_cv_file: bool,
    pub description: String,
    pub url: String,
}
