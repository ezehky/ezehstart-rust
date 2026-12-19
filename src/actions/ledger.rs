//! The ledger: every movement of money is a row, and a balance is only ever the sum of rows.

use laravel::db::{self, Json};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str;
use laravel::validation::invalid;
use serde_json::Value;

use crate::models::{
    ActivityAction, ActivityLog, ChargeType, Transaction, TransactionBalance, TransactionCharge, TransactionGroup,
    TransactionMeta, TransactionStatus, TransactionType, TransactionVia, TransactionWallet, User,
};

const ATTEMPTS: u32 = 3;

pub struct NewTransaction {
    pub user_id: u64,
    pub transaction_type: TransactionType,
    pub group: TransactionGroup,
    pub wallet: TransactionWallet,
    pub amount: u64,
    pub description: String,
    pub via: TransactionVia,
    pub status: TransactionStatus,
    pub transactionable: Option<(String, u64)>,
    pub charges: Vec<(ChargeType, u64)>,
    pub meta: Option<Value>,
}

impl NewTransaction {
    pub fn credit(user_id: u64, group: TransactionGroup, amount: u64, description: impl Into<String>) -> Self {
        Self::new(user_id, TransactionType::Credit, group, amount, description)
    }

    pub fn debit(user_id: u64, group: TransactionGroup, amount: u64, description: impl Into<String>) -> Self {
        Self::new(user_id, TransactionType::Debit, group, amount, description)
    }

    fn new(
        user_id: u64,
        transaction_type: TransactionType,
        group: TransactionGroup,
        amount: u64,
        description: impl Into<String>,
    ) -> Self {
        Self {
            user_id,
            transaction_type,
            group,
            wallet: TransactionWallet::Balance,
            amount,
            description: description.into(),
            via: TransactionVia::Platform,
            status: TransactionStatus::Confirmed,
            transactionable: None,
            charges: Vec::new(),
            meta: None,
        }
    }
}

/// Confirmed rows on the balance wallet, credits less debits, in minor units. Pending rows
/// don't count until they settle, so a deposit awaiting review can't be spent.
pub async fn balance_for(user_id: u64) -> laravel::Result<i64> {
    Ok(total(user_id, TransactionType::Credit).await? - total(user_id, TransactionType::Debit).await?)
}

async fn total(user_id: u64, transaction_type: TransactionType) -> laravel::Result<i64> {
    let sum: Option<i64> = Transaction::query()
        .filter(Transaction::user_id.eq(user_id))
        .filter(Transaction::transaction_wallet.eq(TransactionWallet::Balance))
        .filter(Transaction::status.eq(TransactionStatus::Confirmed))
        .filter(Transaction::transaction_type.eq(transaction_type))
        .sum(Transaction::amount)
        .await?;

    Ok(sum.unwrap_or(0))
}

/// Write a row with its charges and gateway payload. A confirmed balance row also gets its
/// before-and-after snapshot, taken inside the same write lock, so two concurrent credits
/// can't both start from the same balance.
pub async fn record(entry: &NewTransaction) -> laravel::Result<Transaction> {
    db::transaction_with_attempts(ATTEMPTS, async |_| {
        let transaction = create!(Transaction {
            user_id: entry.user_id,
            reference: unique_reference().await?,
            transaction_type: entry.transaction_type,
            transaction_group: entry.group,
            transaction_wallet: entry.wallet,
            amount: entry.amount,
            description: &entry.description,
            via: entry.via,
            transactionable_type: entry.transactionable.as_ref().map(|(kind, _)| kind.clone()),
            transactionable_id: entry.transactionable.as_ref().map(|(_, id)| *id),
            status: entry.status,
        })
        .await?;

        if moves_balance(&transaction) {
            snapshot(&transaction).await?;
        }

        for (charge_type, amount) in &entry.charges {
            create!(TransactionCharge {
                transaction_id: transaction.id,
                charge_type: *charge_type,
                amount: *amount,
            })
            .await?;
        }

        if let Some(meta) = &entry.meta {
            create!(TransactionMeta {
                transaction_id: transaction.id,
                content: Json(meta.clone()),
            })
            .await?;
        }

        Ok(transaction)
    })
    .await
}

/// Move a pending row to its final state. The claim is a conditional update on the pending
/// statuses, so a second click or a webhook arriving twice finds nothing to claim.
pub async fn settle(
    admin: &User,
    transaction: &Transaction,
    status: TransactionStatus,
    note: Option<&str>,
    request: &Request,
) -> laravel::Result<Transaction> {
    let action = match status {
        TransactionStatus::Confirmed => ActivityAction::TransactionConfirm,
        TransactionStatus::Rejected => ActivityAction::TransactionReject,
        _ => invalid!(status => "Choose confirm or reject."),
    };

    let Some(settled) = claim(transaction.id, status).await? else {
        invalid!(status => "This transaction has already been settled.");
    };

    let verb = if status == TransactionStatus::Confirmed {
        "Confirmed"
    } else {
        "Rejected"
    };
    let note = note.map(|note| note.trim()).filter(|note| !note.is_empty());
    let description = match note {
        Some(note) => format!("{verb} transaction {}: {note}", settled.reference),
        None => format!("{verb} transaction {}.", settled.reference),
    };

    ActivityLog::entry(action, description)
        .by(admin)
        .from(request)
        .on("transaction", settled.id)
        .save()
        .await?;

    Ok(settled)
}

/// Move a pending row to a final state, as the system: a gateway's answer, a refund settling.
/// The claim is a conditional update on the pending statuses, so of two answers arriving at
/// once only one moves the row. None when the row was no longer pending.
pub async fn claim(transaction_id: u64, status: TransactionStatus) -> laravel::Result<Option<Transaction>> {
    db::transaction_with_attempts(ATTEMPTS, async |_| {
        let claimed = update!(Transaction::query()
            .filter(Transaction::id.eq(transaction_id))
            .filter(Transaction::status.is_in([TransactionStatus::Queued, TransactionStatus::Processing])) {
            status,
        })
        .await?;

        if claimed == 0 {
            return Ok(None);
        }

        let settled = Transaction::find_or_fail(transaction_id).await?;

        if moves_balance(&settled) {
            snapshot(&settled).await?;
        }

        Ok(Some(settled))
    })
    .await
}

/// A correction by an administrator. A debit never takes the balance below zero: an
/// adjustment fixes a mistake, it doesn't lend money.
pub async fn adjust(
    admin: &User,
    member: &User,
    transaction_type: TransactionType,
    amount: u64,
    reason: &str,
    request: &Request,
) -> laravel::Result<Transaction> {
    let entry = match transaction_type {
        TransactionType::Credit => NewTransaction::credit(member.id, TransactionGroup::Adjustment, amount, reason),
        TransactionType::Debit => NewTransaction::debit(member.id, TransactionGroup::Adjustment, amount, reason),
        TransactionType::Direct => invalid!(transaction_type => "Choose credit or debit."),
    };

    let transaction = db::transaction_with_attempts(ATTEMPTS, async |_| {
        if transaction_type == TransactionType::Debit && balance_for(member.id).await? < amount as i64 {
            invalid!(amount => "The debit is larger than the member's balance.");
        }

        record(&entry).await
    })
    .await?;

    ActivityLog::entry(
        ActivityAction::TransactionCreate,
        format!(
            "Recorded a {} adjustment {} for {}: {reason}",
            if transaction_type == TransactionType::Credit {
                "credit"
            } else {
                "debit"
            },
            transaction.reference,
            member.email,
        ),
    )
    .by(admin)
    .from(request)
    .on("transaction", transaction.id)
    .save()
    .await?;

    Ok(transaction)
}

/// Parse an amount typed in major units ("12.50") into minor units, refusing fractions of
/// a minor unit rather than rounding them away.
pub fn parse_amount(input: &str) -> Option<u64> {
    let input = input.trim().replace(',', "");
    let (whole, fraction) = input.split_once('.').unwrap_or((&input, ""));

    if whole.is_empty() || fraction.len() > 2 || !whole.chars().chain(fraction.chars()).all(|c| c.is_ascii_digit()) {
        return None;
    }

    let minor = whole
        .parse::<u64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(format!("{fraction:0<2}").parse().ok()?)?;

    (minor > 0).then_some(minor)
}

/// Exported in major units, signed, so a spreadsheet can add the column straight up.
pub fn money(minor: i64) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let minor = minor.unsigned_abs();

    format!("{sign}{}.{:02}", minor / 100, minor % 100)
}

fn moves_balance(transaction: &Transaction) -> bool {
    transaction.status == TransactionStatus::Confirmed
        && transaction.transaction_wallet == TransactionWallet::Balance
        && transaction.transaction_type != TransactionType::Direct
}

/// Taken once the row is confirmed, so the balance already includes it.
async fn snapshot(transaction: &Transaction) -> laravel::Result<()> {
    let balance_after = balance_for(transaction.user_id).await?;
    let balance_before = balance_after - transaction.signed_amount();

    create!(TransactionBalance {
        transaction_id: transaction.id,
        balance_before,
        balance_after,
    })
    .await?;

    Ok(())
}

async fn unique_reference() -> laravel::Result<String> {
    loop {
        let reference = format!("TXN-{}", str::random(16).to_uppercase());

        if !Transaction::query()
            .filter(Transaction::reference.eq(&reference))
            .exists()
            .await?
        {
            return Ok(reference);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_parse_into_minor_units() {
        assert_eq!(parse_amount("12.5"), Some(1250));
        assert_eq!(parse_amount("1,000"), Some(100_000));
        assert_eq!(parse_amount("0.01"), Some(1));
        assert_eq!(parse_amount("0.001"), None);
        assert_eq!(parse_amount("0"), None);
        assert_eq!(parse_amount("-5"), None);
    }
}
