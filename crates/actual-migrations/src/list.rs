use crate::migration::{Change, Code, Migration};

/// Ids above this are additive only, so a file carrying unknown ones from a newer release still
/// opens. An unknown id at or below it means a file this release cannot read.
pub const ADDITIVE_ONLY_CUTOFF: i64 = 1780606215001;

/// An id an early release shipped by mistake, and the id every client rewrites it to.
pub const RENAMED_MIGRATION: (i64, i64) = (1685375406832, 1688749527273);

macro_rules! sql {
    ($id:literal, $name:literal) => {
        Migration {
            id: $id,
            file: concat!($id, "_", $name, ".sql"),
            change: Change::Sql(include_str!(concat!("../sql/", $id, "_", $name, ".sql"))),
        }
    };
}

macro_rules! code {
    ($id:literal, $name:literal, $code:ident) => {
        Migration {
            id: $id,
            file: concat!($id, "_", $name, ".js"),
            change: Change::Code(Code::$code),
        }
    };
}

/// Upstream's client migrations at v26.10.0, in the order a client applies them.
pub const MIGRATIONS: [Migration; 60] = [
    sql!(1548957970627, "remove-db-version"),
    sql!(1550601598648, "payees"),
    sql!(1555786194328, "remove_category_group_unique"),
    sql!(1561751833510, "indexes"),
    sql!(1567699552727, "budget"),
    sql!(1582384163573, "cleared"),
    sql!(1597756566448, "rules"),
    sql!(1608652596043, "parent_field"),
    sql!(1608652596044, "trans_views"),
    sql!(1612625548236, "optimize"),
    sql!(1614782639336, "trans_views2"),
    sql!(1615745967948, "meta"),
    sql!(1616167010796, "accounts_order"),
    sql!(1618975177358, "schedules"),
    code!(1632571489012, "remove_cache", RemoveCache),
    sql!(1679728867040, "rules_conditions"),
    sql!(1681115033845, "add_schedule_name"),
    sql!(1682974838138, "remove_payee_rules"),
    sql!(1685007876842, "add_category_hidden"),
    sql!(1686139660866, "remove_account_type"),
    sql!(1688749527273, "transaction_filters"),
    sql!(1688841238000, "add_account_type"),
    sql!(1691233396000, "add_schedule_next_date_tombstone"),
    sql!(1694438752000, "add_goal_targets"),
    sql!(1697046240000, "add_reconciled"),
    sql!(1704572023730, "add_account_sync_source"),
    sql!(1704572023731, "add_missing_goCardless_sync_source"),
    sql!(1707267033000, "reports"),
    sql!(1712784523000, "unhide_input_group"),
    sql!(1716359441000, "include_current"),
    sql!(1720310586000, "link_transfer_schedules"),
    sql!(1720664867241, "add_payee_favorite"),
    sql!(1720665000000, "goal_context"),
    code!(
        1722717601000,
        "reports_move_selected_categories",
        ReportsMoveSelectedCategories
    ),
    code!(
        1722804019000,
        "create_dashboard_table",
        CreateDashboardTable
    ),
    code!(1723665565000, "prefs", Prefs),
    sql!(1730744182000, "fix_dashboard_table"),
    sql!(1736640000000, "custom_report_sorting"),
    sql!(1737158400000, "add_learn_categories_to_payees"),
    sql!(1738491452000, "sorting_rename"),
    sql!(1739139550000, "bank_sync_page"),
    sql!(1740506588539, "add_last_reconciled_at"),
    sql!(1745425408000, "update_budgetType_pref"),
    sql!(1749799110000, "add_tags"),
    sql!(1749799110001, "tags_tombstone"),
    sql!(1754611200000, "add_category_template_settings"),
    sql!(1759260219000, "add_trim_interval_report_setting"),
    sql!(1759842823172, "add_isGlobal_to_preferences"),
    sql!(1762178745667, "rename_csv_skip_lines_pref"),
    code!(1765518577215, "multiple_dashboards", MultipleDashboards),
    sql!(1768872504000, "add_payee_locations"),
    sql!(1769000000000, "add_custom_upcoming_length"),
    sql!(1778510362740, "add_cleanup_groups_and_def"),
    sql!(1780099200000, "add_show_trend_lines_report_setting"),
    sql!(1780327681000, "add_tags_hidden"),
    sql!(1780606215000, "add_bank_sync_status"),
    sql!(1780606215001, "add_performance_indexes"),
    sql!(1783004650757, "schedule_sort_order"),
    sql!(1787013118115, "add_account_groups"),
    code!(1788468782000, "add_messages_pending", AddMessagesPending),
];
