/// The instrumentation scope of every span this crate starts. The exporter drops any other.
pub const SCOPE: &str = "fgbudget.explicit";

/// A unit of work worth a span. The list is closed: a span is named by one of these and by
/// nothing a request or a budget supplies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operation {
    /// Messages applied to a budget's live copy.
    SyncApply,
    /// The server's own change written as messages.
    SyncEmit,
    /// A live copy rebuilt from its blob and log.
    SyncRebuild,
    /// A reopened live copy that may be behind its log, brought up to it.
    SyncReplay,
    /// A live copy packed for download.
    SyncPack,
    /// One worker run of one budget file, and its steps.
    WorkerRun,
    WorkerBankSync,
    WorkerMail,
    WorkerInbox,
    WorkerRecurring,
    /// The worker's own jobs, which belong to no one budget.
    WorkerBankSeed,
    WorkerDeclared,
    WorkerPrune,
    WorkerBackup,
    /// Outbound calls to the OpenID provider.
    OidcDiscovery,
    OidcToken,
    OidcUserInfo,
    /// Outbound calls to the SimpleFIN bridge.
    SimplefinClaim,
    SimplefinAccounts,
    /// Outbound calls to the mail bucket.
    StorageList,
    StorageGet,
    StorageDelete,
    StorageCopy,
    /// One chat completion asked of a model.
    ModelChat,
    /// One declared budget reconciled.
    DeclaredReconcile,
    /// The server database brought up to date at start.
    StartupMigrations,
    /// One reference job over a budget, from its start to the proposals it files.
    ReferenceJob,
}

impl Operation {
    pub const ALL: [Self; 27] = [
        Self::SyncApply,
        Self::SyncEmit,
        Self::SyncRebuild,
        Self::SyncReplay,
        Self::SyncPack,
        Self::WorkerRun,
        Self::WorkerBankSync,
        Self::WorkerMail,
        Self::WorkerInbox,
        Self::WorkerRecurring,
        Self::WorkerBankSeed,
        Self::WorkerDeclared,
        Self::WorkerPrune,
        Self::WorkerBackup,
        Self::OidcDiscovery,
        Self::OidcToken,
        Self::OidcUserInfo,
        Self::SimplefinClaim,
        Self::SimplefinAccounts,
        Self::StorageList,
        Self::StorageGet,
        Self::StorageDelete,
        Self::StorageCopy,
        Self::ModelChat,
        Self::DeclaredReconcile,
        Self::StartupMigrations,
        Self::ReferenceJob,
    ];

    /// The span's name, and the `op` field of the lines logged inside it.
    pub fn name(self) -> &'static str {
        match self {
            Self::SyncApply => "sync.apply",
            Self::SyncEmit => "sync.emit",
            Self::SyncRebuild => "sync.rebuild",
            Self::SyncReplay => "sync.replay",
            Self::SyncPack => "sync.pack",
            Self::WorkerRun => "worker.run",
            Self::WorkerBankSync => "worker.bank_sync",
            Self::WorkerMail => "worker.mail",
            Self::WorkerInbox => "worker.inbox",
            Self::WorkerRecurring => "worker.recurring",
            Self::WorkerBankSeed => "worker.bank_seed",
            Self::WorkerDeclared => "worker.declared",
            Self::WorkerPrune => "worker.prune",
            Self::WorkerBackup => "worker.backup",
            Self::OidcDiscovery => "oidc.discovery",
            Self::OidcToken => "oidc.token",
            Self::OidcUserInfo => "oidc.userinfo",
            Self::SimplefinClaim => "simplefin.claim",
            Self::SimplefinAccounts => "simplefin.accounts",
            Self::StorageList => "s3.list",
            Self::StorageGet => "s3.get",
            Self::StorageDelete => "s3.delete",
            Self::StorageCopy => "s3.copy",
            Self::ModelChat => "model.chat",
            Self::DeclaredReconcile => "declared.reconcile",
            Self::StartupMigrations => "startup.migrations",
            Self::ReferenceJob => "reference.job",
        }
    }

    /// Whether a span name is one of the vocabulary's.
    pub fn is_name(name: &str) -> bool {
        Self::ALL.iter().any(|operation| operation.name() == name)
    }

    /// The kind of service the unit calls, for one that leaves the process.
    pub fn destination(self) -> Option<&'static str> {
        match self {
            Self::OidcDiscovery | Self::OidcToken | Self::OidcUserInfo => Some("openid"),
            Self::SimplefinClaim | Self::SimplefinAccounts => Some("simplefin"),
            Self::StorageList | Self::StorageGet | Self::StorageDelete | Self::StorageCopy => {
                Some("s3")
            }
            Self::ModelChat => Some("model"),
            _ => None,
        }
    }

    /// Whether an outbound call answered with `status` was answered as asked. fgbudget expects
    /// no answer outside 2xx today: every refusal it reads is one its caller turns into `Err`.
    pub fn is_answer(self, status: u16) -> bool {
        (200..300).contains(&status)
    }

    /// Whether the unit leaves the process: its span is a client's.
    pub(crate) fn is_outbound(self) -> bool {
        self.destination().is_some()
    }
}
