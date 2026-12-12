//! Where fgbudget's own API lives. Actual's paths sit at the root and are not listed here.

/// The prefix of every route of fgbudget's own API.
pub const PREFIX: &str = "/api/v1";
pub const MCP_POLICY: &str = "/mcp/policy";
pub const MCP_GRANTS: &str = "/mcp/grants";
pub const MCP_GRANT: &str = "/mcp/grants/{id}";
pub const API_KEYS: &str = "/api-keys";
/// One key, by its id.
pub const API_KEY: &str = "/api-keys/{api_key}";

pub const SESSION: &str = "/session";
/// Where the web UI trades the token it was handed for the session cookie.
pub const SESSION_COOKIE: &str = "/session/cookie";
pub const SIGN_IN: &str = "/sign-in";
pub const SIGN_OUT: &str = "/sign-out";
/// The budget files the actor may open.
pub const BUDGETS: &str = "/budgets";
pub const MONTH_HOLD: &str = "/months/{month}/hold";

pub const MONTH: &str = "/months/{month}";
pub const MONTH_CATEGORY: &str = "/months/{month}/categories/{category_id}";
pub const MONTH_MOVES: &str = "/months/{month}/moves";
pub const SAVINGS_GOAL: &str = "/savings-goal";

pub const CATEGORY_GROUPS: &str = "/category-groups";
pub const CATEGORY_GROUP: &str = "/category-groups/{id}";
pub const CATEGORIES: &str = "/categories";
pub const CATEGORY: &str = "/categories/{id}";
pub const CATEGORY_MOVE: &str = "/categories/{id}/move";
pub const CATEGORY_GROUP_MOVE: &str = "/category-groups/{id}/move";
/// How many transactions each category has, and which rows the declared budgets hold.
pub const CATEGORY_USAGE: &str = "/category-usage";
pub const CATEGORY_HISTORY: &str = "/categories/{id}/history";
pub const CATEGORY_TOP_PAYEES: &str = "/categories/{id}/top-payees";
/// A group's categories added up month by month, in the shape of a category's history.
pub const CATEGORY_GROUP_HISTORY: &str = "/category-groups/{id}/history";

pub const ACCOUNTS: &str = "/accounts";
pub const ACCOUNT: &str = "/accounts/{id}";
pub const ACCOUNT_CLOSE: &str = "/accounts/{id}/close";
pub const ACCOUNT_REOPEN: &str = "/accounts/{id}/reopen";
pub const ACCOUNT_RECONCILIATIONS: &str = "/accounts/{id}/reconciliations";

pub const TRANSACTIONS: &str = "/transactions";
pub const TRANSACTION: &str = "/transactions/{id}";
/// One action for many transactions.
pub const IGNORED_TRANSACTIONS: &str = "/transactions/ignored";
pub const IGNORE_TRANSACTION: &str = "/transactions/{id}/ignore";
pub const RESTORE_TRANSACTION: &str = "/transactions/{id}/restore";
pub const TRANSACTION_BULK: &str = "/transactions/bulk";
/// The model's category for a saved transaction, a draft, and several saved ones.
pub const TRANSACTION_SUGGESTION: &str = "/transactions/{id}/suggestion";
pub const TRANSACTION_DRAFT_SUGGESTION: &str = "/transactions/suggestion";
pub const TRANSACTION_SUGGESTIONS: &str = "/transactions/suggestions";
/// A static segment beside `{id}`: no transaction is addressed as `summary`.
pub const TRANSACTION_SUMMARY: &str = "/transactions/summary";
pub const TRANSACTION_MERGE: &str = "/transactions/{id}/merge";
pub const TRANSACTION_MERGE_CANDIDATES: &str = "/transactions/{id}/merge-candidates";
pub const TRANSACTION_SPLIT_APART: &str = "/transactions/{id}/split-apart";
pub const TRANSACTION_TRANSFER_CANDIDATES: &str = "/transactions/{id}/transfer-candidates";
pub const TRANSACTION_CONFIRM_TRANSFER: &str = "/transactions/{id}/confirm-transfer";
pub const TRANSACTION_LINK_TRANSFER: &str = "/transactions/{id}/link-transfer";

pub const PAYEES: &str = "/payees";
pub const PAYEE: &str = "/payees/{id}";
pub const PAYEE_MERGE: &str = "/payees/{id}/merge";

pub const RULES: &str = "/rules";
pub const RULE: &str = "/rules/{id}";

pub const REPORT_SPENDING: &str = "/reports/spending";

pub const MEMBERS: &str = "/members";
pub const ABOUT: &str = "/about";
/// Browser monitoring settings, for a signed-in page.
pub const RUM_CONFIG: &str = "/rum-config";
/// How money and dates read in one budget: its own preferences over the server's locale.
pub const LOCALE: &str = "/locale";

/// The notices feed: what went wrong in the background.
pub const NOTICES: &str = "/notices";
pub const NOTICES_UNREAD: &str = "/notices/unread-count";
pub const NOTICE_READ: &str = "/notices/{notice}/read";
pub const NOTICE_DISMISS: &str = "/notices/{notice}/dismiss";
/// The recent log records, for admins.
pub const LOGS: &str = "/logs";
/// What the server is doing: feature switches and job state.
pub const STATUS: &str = "/status";

pub const BANK_CONNECTIONS: &str = "/bank-connections";
pub const BANK_CONNECTION: &str = "/bank-connections/{id}";
pub const BANK_CONNECTION_RECONNECT: &str = "/bank-connections/{id}/reconnect";
/// The accounts the bank offers through one connection.
pub const BANK_CONNECTION_ACCOUNTS: &str = "/bank-connections/{id}/accounts";
pub const BANK_CONNECTION_LINK: &str = "/bank-connections/{id}/links/{external_id}";
pub const BANK_SYNC: &str = "/bank-connections/sync";
/// One connection asked for a named span of days: imported, or answered as a CSV.
pub const BANK_CONNECTION_SYNC_RANGE: &str = "/bank-connections/{id}/sync-range";
pub const BANK_CONNECTION_EXPORT_RANGE: &str = "/bank-connections/{id}/export-range";

pub const INBOX: &str = "/inbox";
pub const INBOX_COUNTS: &str = "/inbox/counts";
pub const INBOX_RESOLUTION: &str = "/inbox/{id}/resolution";
pub const INBOX_ACCEPT: &str = "/inbox/accept";
/// One answer for many items.
pub const INBOX_RESCAN: &str = "/inbox/rescan";
pub const INBOX_BULK: &str = "/inbox/bulk";

pub const RECEIPT_INBOX: &str = "/receipt-inbox";
pub const CATEGORIZER: &str = "/categorizer";
pub const PROPOSAL_SETTINGS: &str = "/proposal-settings";
pub const RECURRING_SETTINGS: &str = "/recurring-settings";

/// The lists that page by cursor (`size`, `after`), each beside the whole list it replaces.
pub const PAYEES_PAGE: &str = "/payees/page";
pub const RULES_PAGE: &str = "/rules/page";
pub const INBOX_PAGE: &str = "/inbox/page";
pub const NOTICES_PAGE: &str = "/notices/page";
pub const LOGS_PAGE: &str = "/logs/page";
pub const API_KEYS_PAGE: &str = "/api-keys/page";
pub const BANK_CONNECTIONS_PAGE: &str = "/bank-connections/page";
pub const BANK_CONNECTION_ACCOUNTS_PAGE: &str = "/bank-connections/{id}/accounts/page";

/// Changes that wait for a person's approval.
pub const PROPOSALS: &str = "/proposals";
pub const PROPOSALS_PAGE: &str = "/proposals/page";
pub const PROPOSALS_COUNTS: &str = "/proposals/counts";
/// One decision for many proposals.
pub const PROPOSALS_BULK: &str = "/proposals/bulk";
pub const PROPOSAL: &str = "/proposals/{id}";
pub const PROPOSAL_APPROVE: &str = "/proposals/{id}/approve";
pub const PROPOSAL_REJECT: &str = "/proposals/{id}/reject";
/// Who did what to a budget through a feature.
pub const ACTIVITY_PAGE: &str = "/activity/page";

/// Subscriptions and bills over the budget's schedules.
pub const RECURRING_BREAKDOWN: &str = "/recurring/breakdown";
pub const RECURRING_SUMMARY: &str = "/recurring/summary";
pub const RECURRING_ITEMS: &str = "/recurring/items";
pub const RECURRING_ITEMS_PAGE: &str = "/recurring/items/page";
pub const RECURRING_ITEM: &str = "/recurring/items/{id}";
pub const RECURRING_ITEM_CHARGES_PAGE: &str = "/recurring/items/{id}/charges/page";
pub const RECURRING_UPCOMING: &str = "/recurring/upcoming";
pub const RECURRING_COMMITMENTS: &str = "/recurring/commitments/{month}";
pub const RECURRING_SUGGESTIONS_PAGE: &str = "/recurring/suggestions/page";
pub const RECURRING_SUGGESTIONS_DECIDE: &str = "/recurring/suggestions/decide";
pub const RECURRING_SUGGESTIONS_UNDO: &str = "/recurring/suggestions/undo";
pub const RECURRING_SCAN: &str = "/recurring/scan";

/// Received mail: forwarded messages, what became of them, and the rules that sort them.
pub const MAIL: &str = "/mail";
pub const MAIL_SUMMARY: &str = "/mail/summary";
pub const MAIL_PAGE: &str = "/mail/page";
pub const MAIL_BULK: &str = "/mail/bulk";
pub const MAIL_SETTINGS: &str = "/mail/settings";
pub const MAIL_MESSAGE: &str = "/mail/messages/{id}";
pub const MAIL_ATTACHMENT: &str = "/mail/messages/{id}/attachments/{index}";
pub const MAIL_ASSIGN: &str = "/mail/messages/{id}/assign";
pub const MAIL_CREATE: &str = "/mail/messages/{id}/create";
pub const MAIL_UNDO: &str = "/mail/messages/{id}/undo";
pub const MAIL_RULES: &str = "/mail/rules";
pub const MAIL_RULES_PAGE: &str = "/mail/rules/page";
pub const MAIL_RULES_TEST: &str = "/mail/rules/test";
pub const MAIL_RULE: &str = "/mail/rules/{id}";
pub const MAIL_RULE_MOVE: &str = "/mail/rules/{id}/move";
/// Reference documents a household keeps, and the jobs run over them.
pub const REFERENCE: &str = "/reference";
pub const REFERENCE_PDF_TEXT: &str = "/reference/pdf-text";
pub const REFERENCE_SUMMARY: &str = "/reference/summary";
pub const REFERENCE_PAGE: &str = "/reference/page";
pub const REFERENCE_CONTEXT: &str = "/reference/context";
pub const REFERENCE_DOCUMENT: &str = "/reference/documents/{id}";
pub const REFERENCE_JOBS: &str = "/reference/documents/{id}/jobs";
pub const REFERENCE_JOB: &str = "/reference/jobs/{id}";

/// The assistant: a chat that reads a budget and proposes changes, and its conversations.
pub const ASSISTANT: &str = "/assistant";
pub const ASSISTANT_CONVERSATIONS: &str = "/assistant/conversations";
pub const ASSISTANT_CONVERSATIONS_PAGE: &str = "/assistant/conversations/page";
pub const ASSISTANT_CONVERSATION: &str = "/assistant/conversations/{id}";
pub const ASSISTANT_TURNS: &str = "/assistant/conversations/{id}/turns";
/// A transaction's long text, kept on the server.
pub const TRANSACTION_DETAILS: &str = "/transactions/{id}/details";

pub const SERVER_CONFIG: &str = "/server-config";
