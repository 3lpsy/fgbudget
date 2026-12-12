use crate::props::AMOUNT;
use crate::schema::{DATE, ID, Prop, Value, text};
use crate::tool::{Class, Job, Need, Tool};

#[derive(Debug, Clone, Copy)]
pub(crate) enum Write {
    Create,
    SetCategory,
    SetPayee,
    SetCleared,
}

const BUDGET: Prop = Prop::required("budget", "The budget ID from list_budgets.", ID);
const ROW: Prop = Prop::required("transaction_id", "The transaction to edit.", ID);
const PAYEE: Prop = Prop::required(
    "payee_name",
    "The payee name. A new name creates a payee; empty clears it.",
    text(255),
);
const CLEARED: Prop = Prop::required(
    "cleared",
    "Whether the bank has cleared the transaction.",
    Value::Boolean,
);

const fn write(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    props: &'static [Prop],
    op: Write,
) -> Tool {
    Tool {
        name,
        title,
        description,
        props,
        class: Class::Write,
        needs: &[Need::DirectWrites],
        job: Job::Write(op),
    }
}

pub(crate) static WRITES: [Tool; 4] = [
    write(
        "create_transaction",
        "Create transaction",
        "Immediately records one ordinary income or spending transaction. Reuse its UUID on retries. A previously used UUID returns a conflict.",
        &[
            BUDGET,
            Prop::required(
                "transaction_id",
                "A new UUID for this transaction. Keep it for retries.",
                ID,
            ),
            Prop::required("account_id", "The account in the named budget.", ID),
            Prop::required("date", "The transaction date, YYYY-MM-DD.", DATE),
            Prop::required(
                "amount",
                "Amount in minor units. Spending is negative.",
                AMOUNT,
            ),
            PAYEE,
            Prop::maybe("category_id", "Omit or pass null for uncategorized.", ID),
            Prop::optional("notes", "Transaction notes.", text(10_000)),
            Prop::optional(
                "cleared",
                "Whether the bank has cleared the transaction. Defaults to false.",
                Value::Boolean,
            ),
        ],
        Write::Create,
    ),
    write(
        "set_transaction_category",
        "Set transaction category",
        "Immediately categorizes one transaction, or removes its category. Skipped rows include a reason.",
        &[
            BUDGET,
            ROW,
            Prop::nullable("category_id", "The category ID, or null to clear it.", ID),
        ],
        Write::SetCategory,
    ),
    write(
        "set_transaction_payee",
        "Set transaction payee",
        "Immediately sets the payee of one transaction. Skipped rows include a reason.",
        &[BUDGET, ROW, PAYEE],
        Write::SetPayee,
    ),
    write(
        "set_transaction_cleared",
        "Set transaction cleared",
        "Immediately marks one transaction cleared or uncleared. Skipped rows include a reason.",
        &[BUDGET, ROW, CLEARED],
        Write::SetCleared,
    ),
];
