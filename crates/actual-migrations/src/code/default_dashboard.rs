/// One widget of the dashboard a new budget starts with. `meta` is the JSON text the client stores.
pub(super) struct Widget {
    pub kind: &'static str,
    pub width: i64,
    pub height: i64,
    pub x: i64,
    pub y: i64,
    pub meta: Option<&'static str>,
}

const fn widget(
    kind: &'static str,
    size: (i64, i64),
    at: (i64, i64),
    meta: Option<&'static str>,
) -> Widget {
    Widget {
        kind,
        width: size.0,
        height: size.1,
        x: at.0,
        y: at.1,
        meta,
    }
}

/// The client's default dashboard, in insertion order.
pub(super) const DEFAULT_WIDGETS: [Widget; 12] = [
    widget(
        "summary-card",
        (3, 2),
        (0, 0),
        Some(
            r###"{"name":"Total Income (YTD)","content":"{\"type\":\"sum\",\"fontSize\":20}","timeFrame":{"start":"2024-01-01","end":"2024-12-31","mode":"yearToDate"},"conditions":[{"field":"amount","op":"gt","value":0},{"field":"account","op":"onBudget","value":""},{"field":"transfer","op":"is","value":false}],"conditionsOp":"and"}"###,
        ),
    ),
    widget(
        "summary-card",
        (3, 2),
        (3, 0),
        Some(
            r###"{"name":"Total Expenses (YTD)","content":"{\"type\":\"sum\",\"fontSize\":20}","timeFrame":{"start":"2024-01-01","end":"2024-12-31","mode":"yearToDate"},"conditions":[{"field":"amount","op":"lt","value":0},{"field":"account","op":"onBudget","value":""},{"field":"transfer","op":"is","value":false}],"conditionsOp":"and"}"###,
        ),
    ),
    widget(
        "summary-card",
        (3, 2),
        (6, 0),
        Some(
            r###"{"name":"Avg Per Month","content":"{\"type\":\"avgPerMonth\",\"fontSize\":20}","timeFrame":{"start":"2024-01-01","end":"2024-12-31","mode":"yearToDate"},"conditions":[{"field":"amount","op":"lt","value":0},{"field":"account","op":"onBudget","value":""},{"field":"transfer","op":"is","value":false}],"conditionsOp":"and"}"###,
        ),
    ),
    widget(
        "summary-card",
        (3, 2),
        (9, 0),
        Some(
            r###"{"name":"Avg Per Transaction","content":"{\"type\":\"avgPerTransact\",\"fontSize\":20}","timeFrame":{"start":"2024-01-01","end":"2024-12-31","mode":"yearToDate"},"conditions":[{"field":"amount","op":"lt","value":0},{"field":"account","op":"onBudget","value":""},{"field":"transfer","op":"is","value":false}],"conditionsOp":"and"}"###,
        ),
    ),
    widget("net-worth-card", (6, 2), (0, 2), None),
    widget("cash-flow-card", (6, 2), (6, 2), None),
    widget(
        "spending-card",
        (4, 2),
        (0, 5),
        Some(r###"{"name":"This Month","mode":"single-month"}"###),
    ),
    widget(
        "spending-card",
        (4, 2),
        (4, 5),
        Some(r###"{"name":"Budget Overview","mode":"budget"}"###),
    ),
    widget(
        "spending-card",
        (4, 2),
        (8, 5),
        Some(r###"{"name":"3-Month Average","mode":"average"}"###),
    ),
    widget(
        "calendar-card",
        (8, 4),
        (0, 8),
        Some(
            r###"{"name":"Transaction Calendar","timeFrame":{"start":"2024-01-01","end":"2024-03-31","mode":"sliding-window"},"conditions":[{"field":"transfer","op":"is","value":false}],"conditionsOp":"and"}"###,
        ),
    ),
    widget(
        "summary-card",
        (4, 2),
        (8, 8),
        Some(
            r###"{"name":"Recent Net Worth Change","content":"{\"type\":\"sum\",\"fontSize\":32}","timeFrame":{"start":"2024-01-01","end":"2024-03-31","mode":"sliding-window"},"conditions":[],"conditionsOp":"and"}"###,
        ),
    ),
    widget(
        "markdown-card",
        (4, 2),
        (8, 10),
        Some(
            r###"{"content":"## Dashboard Tips\n\nYou can add new widgets or edit existing widgets by using the buttons at the top of the page. Choose a widget type and customize it to fit your needs.\n\n**Moving cards:** Drag any card by its header to reposition it.\n\n**Deleting cards:** Click the three-dot menu on any card and select \"Remove\"."}"###,
        ),
    ),
];

/// The three widgets a budget that already had custom reports got instead, with no `meta`.
pub(super) const REPORT_ERA_WIDGETS: [Widget; 3] = [
    widget("net-worth-card", (8, 2), (0, 0), None),
    widget("cash-flow-card", (4, 2), (8, 0), None),
    widget("spending-card", (4, 2), (0, 2), None),
];
