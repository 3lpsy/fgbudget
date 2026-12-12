use sea_orm::entity::prelude::*;

/// Where a recurring item stands, as stored in `status`. Ended is the schedule's own
/// `completed` and is not stored here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    Active,
    Paused,
    Cancelled,
}

impl Status {
    pub const ALL: [Self; 3] = [Self::Active, Self::Paused, Self::Cancelled];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|status| status.as_str() == value)
    }
}

/// What fgbudget keeps about one schedule of a budget file. A schedule with no row is
/// active, with nothing set aside.
#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "recurring_items")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub file_id: String,
    #[sea_orm(primary_key, auto_increment = false)]
    pub schedule_id: String,
    pub status: String,
    /// `detected`, `manual`, or `client` for a schedule made in an Actual client.
    pub origin: String,
    /// The budget category the item is paid from. Not checked against the budget here.
    pub category_id: Option<String>,
    /// Whether its monthly equivalent counts as committed in its category.
    pub set_aside: bool,
    pub any_date: bool,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {
    #[sea_orm(
        belongs_to = "super::file::Entity",
        from = "Column::FileId",
        to = "super::file::Column::Id"
    )]
    File,
}

impl Related<super::file::Entity> for Entity {
    fn to() -> RelationDef {
        Relation::File.def()
    }
}

impl ActiveModelBehavior for ActiveModel {}
