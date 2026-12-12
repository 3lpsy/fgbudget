use super::{
    BackupConfig, BackupFile, BankSyncConfig, BankSyncFile, BulkConfig, BulkFile,
    CategorizerConfig, CategorizerFile, InboxConfig, InboxFile, MailAiConfig, MailAiFile,
    MailConfig, MailFile, MergeConfig, MergeFile, ReferenceConfig, ReferenceFile, SimplefinConfig,
    SimplefinFile, WorkerConfig, WorkerFile, backup, bank_sync, bulk, categorizer, inbox, mail,
    mail_ai, merge, reference, simplefin, worker,
};
use crate::ConfigError;
use crate::env::Env;

/// The settings of bank sync, the inbox, received mail and the worker that runs them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bridge {
    pub worker: WorkerConfig,
    /// Snapshots of the data directory, written by the worker.
    pub backup: BackupConfig,
    pub bank_sync: BankSyncConfig,
    pub simplefin: SimplefinConfig,
    /// `None`: no model; suggestions come from the budget's history alone.
    pub categorizer: Option<CategorizerConfig>,
    pub inbox: InboxConfig,
    /// How much one bulk request may change. Read by the API, worker or not.
    pub bulk: BulkConfig,
    /// Which transactions are offered for merging. Read by the API, worker or not.
    pub merge: MergeConfig,
    /// Received mail. Read by the API and the worker.
    pub mail: MailConfig,
    /// `None`: mail is read by its rules and patterns alone.
    pub mail_ai: Option<MailAiConfig>,
    /// Reference documents: model context and jobs that end with proposals.
    pub reference: ReferenceConfig,
}

/// The configuration tables used by bridge services.
#[derive(Debug, Default)]
pub(crate) struct BridgeFile {
    pub worker: WorkerFile,
    pub backup: BackupFile,
    pub bank_sync: BankSyncFile,
    pub simplefin: SimplefinFile,
    pub categorizer: CategorizerFile,
    pub inbox: InboxFile,
    pub bulk: BulkFile,
    pub merge: MergeFile,
    pub mail: MailFile,
    pub mail_ai: MailAiFile,
    pub reference: ReferenceFile,
}

pub(crate) fn resolve(file: BridgeFile, env: &Env) -> Result<Bridge, ConfigError> {
    let simplefin = simplefin::resolve(file.simplefin, env)?;
    let worker = worker::resolve(file.worker, env)?;
    let backup = backup::resolve(file.backup, env)?;
    let mail = mail::resolve(file.mail, env)?;
    let mail_ai = mail_ai::resolve(file.mail_ai, env)?;
    let categorizer = categorizer::resolve(file.categorizer, env)?;
    if mail_ai.is_some() && !mail.enabled {
        return Err(ConfigError::new("mail_ai.enabled needs mail.enabled"));
    }
    if let Some(ai) = &mail_ai {
        if ai.categorization_enabled && categorizer.is_none() {
            return Err(ConfigError::new(
                "mail_ai.categorization_enabled needs categorizer.enabled",
            ));
        }
        if ai.auto_apply && !ai.categorization_enabled {
            return Err(ConfigError::new(
                "mail_ai.auto_apply needs mail_ai.categorization_enabled",
            ));
        }
    }
    // Only the worker writes snapshots: without it the switch would do nothing, silently.
    if backup.enabled && !worker.enabled {
        return Err(ConfigError::new("backup.enabled needs worker.enabled"));
    }
    Ok(Bridge {
        worker,
        backup,
        bank_sync: bank_sync::resolve(file.bank_sync, env, &simplefin)?,
        simplefin,
        categorizer,
        inbox: inbox::resolve(file.inbox, env)?,
        bulk: bulk::resolve(file.bulk, env)?,
        merge: merge::resolve(file.merge, env)?,
        mail,
        mail_ai,
        reference: reference::resolve(file.reference, env)?,
    })
}
