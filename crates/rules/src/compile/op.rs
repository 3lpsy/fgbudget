use crate::model::{Field, FieldType};

/// Every condition operator upstream knows at v26.10.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConditionOp {
    Is,
    IsNot,
    IsApprox,
    IsBetween,
    Gt,
    Gte,
    Lt,
    Lte,
    Contains,
    DoesNotContain,
    Matches,
    OneOf,
    NotOneOf,
    HasTags,
    HasAnyTag,
    OnBudget,
    OffBudget,
    /// Internal to upstream's queries. Valid on categories, never matches a transaction.
    And,
}

impl ConditionOp {
    pub fn from_name(name: &str) -> Option<Self> {
        use ConditionOp::*;
        Some(match name {
            "is" => Is,
            "isNot" => IsNot,
            "isapprox" => IsApprox,
            "isbetween" => IsBetween,
            "gt" => Gt,
            "gte" => Gte,
            "lt" => Lt,
            "lte" => Lte,
            "contains" => Contains,
            "doesNotContain" => DoesNotContain,
            "matches" => Matches,
            "oneOf" => OneOf,
            "notOneOf" => NotOneOf,
            "hasTags" => HasTags,
            "hasAnyTag" => HasAnyTag,
            "onBudget" => OnBudget,
            "offBudget" => OffBudget,
            "and" => And,
            _ => return None,
        })
    }

    /// Upstream's `isValidOp`: the type's operators, less the field's exclusions.
    pub fn is_valid_for(self, field: Field) -> bool {
        use ConditionOp::*;
        let by_type = match field.field_type() {
            FieldType::Date => matches!(self, Is | IsApprox | Gt | Gte | Lt | Lte),
            FieldType::Number => matches!(self, Is | IsApprox | IsBetween | Gt | Gte | Lt | Lte),
            FieldType::Boolean => self == Is,
            FieldType::Saved => false,
            FieldType::String => matches!(
                self,
                Is | Contains
                    | Matches
                    | OneOf
                    | IsNot
                    | DoesNotContain
                    | NotOneOf
                    | HasTags
                    | HasAnyTag
            ),
            FieldType::Id => matches!(
                self,
                Is | Contains
                    | Matches
                    | OneOf
                    | IsNot
                    | DoesNotContain
                    | NotOneOf
                    | OnBudget
                    | OffBudget
            ),
        };
        let budget = matches!(self, OnBudget | OffBudget);
        match field {
            Field::ImportedPayee => by_type && !matches!(self, HasTags | HasAnyTag),
            Field::Notes => by_type && !matches!(self, OneOf | NotOneOf),
            Field::Payee => by_type && !budget,
            Field::Category | Field::CategoryGroup => (by_type && !budget) || self == And,
            _ => by_type,
        }
    }
}
