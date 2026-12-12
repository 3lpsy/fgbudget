/// A field a condition reads or a `set` action writes, in upstream's public names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Field {
    ImportedPayee,
    Payee,
    PayeeName,
    Date,
    Notes,
    Amount,
    Category,
    CategoryGroup,
    Account,
    Cleared,
    Reconciled,
    Saved,
    Transfer,
    Parent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    String,
    Id,
    Date,
    Number,
    Boolean,
    /// Saved filters only: no condition of this type is valid in a rule.
    Saved,
}

impl Field {
    /// Reads a stored name. Rules are stored with the `transactions` column names, and upstream
    /// also accepts the public ones.
    pub fn from_stored(name: &str) -> Option<Self> {
        Some(match name {
            "imported_description" | "imported_payee" => Field::ImportedPayee,
            "description" | "payee" => Field::Payee,
            "payee_name" => Field::PayeeName,
            "date" => Field::Date,
            "notes" => Field::Notes,
            "amount" => Field::Amount,
            "category" => Field::Category,
            "category_group" => Field::CategoryGroup,
            "acct" | "account" => Field::Account,
            "cleared" => Field::Cleared,
            "reconciled" => Field::Reconciled,
            "saved" => Field::Saved,
            "transfer" => Field::Transfer,
            "parent" => Field::Parent,
            _ => return None,
        })
    }

    pub fn public_name(self) -> &'static str {
        match self {
            Field::ImportedPayee => "imported_payee",
            Field::Payee => "payee",
            Field::PayeeName => "payee_name",
            Field::Date => "date",
            Field::Notes => "notes",
            Field::Amount => "amount",
            Field::Category => "category",
            Field::CategoryGroup => "category_group",
            Field::Account => "account",
            Field::Cleared => "cleared",
            Field::Reconciled => "reconciled",
            Field::Saved => "saved",
            Field::Transfer => "transfer",
            Field::Parent => "parent",
        }
    }

    /// The name upstream writes into the `rules` table.
    pub fn stored_name(self) -> &'static str {
        match self {
            Field::ImportedPayee => "imported_description",
            Field::Payee => "description",
            Field::Account => "acct",
            other => other.public_name(),
        }
    }

    pub fn field_type(self) -> FieldType {
        match self {
            Field::ImportedPayee | Field::PayeeName | Field::Notes => FieldType::String,
            Field::Payee | Field::Category | Field::CategoryGroup | Field::Account => FieldType::Id,
            Field::Date => FieldType::Date,
            Field::Amount => FieldType::Number,
            Field::Cleared | Field::Reconciled | Field::Transfer | Field::Parent => {
                FieldType::Boolean
            }
            Field::Saved => FieldType::Saved,
        }
    }
}
