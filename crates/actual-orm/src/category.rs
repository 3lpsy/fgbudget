use sea_orm::entity::prelude::*;

/// A budget category. `template_settings` is JSON text.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel)]
#[sea_orm(table_name = "categories")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: String,
    pub name: Option<String>,
    pub is_income: Option<i64>,
    pub cat_group: Option<String>,
    pub sort_order: Option<f64>,
    pub tombstone: Option<i64>,
    pub hidden: bool,
    pub goal_def: Option<String>,
    pub template_settings: Option<String>,
    pub cleanup_def: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
