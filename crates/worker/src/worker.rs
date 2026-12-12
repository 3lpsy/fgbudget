use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use fgbudget_bank_sync::BankSync;
use fgbudget_inbox::Inbox;
use fgbudget_mail_intake::{Mail, Wish};
use fgbudget_orm::DbConnection;
use fgbudget_reference_jobs::ReferenceJobs;
use tokio::sync::mpsc::Receiver;
use tokio::sync::{Semaphore, watch};

use crate::status::Board;
use crate::{Declared, RecurringStep, WorkerSettings};

/// The services one server has. Each is there only when its settings switch it on; a server
/// with none of them still has an inbox, which then holds nothing.
pub struct Services {
    pub bank: Option<Arc<BankSync>>,
    pub inbox: Arc<Inbox>,
    /// Received mail, when `[mail] enabled`.
    pub mail: Option<Arc<Mail>>,
    /// Reference documents and their jobs, when `[reference] enabled`.
    pub reference: Option<Arc<ReferenceJobs>>,
    pub declared: Option<Declared>,
    /// The recurring pass, when `[recurring] enabled`.
    pub recurring: Option<RecurringStep>,
}

/// The worker and the services it runs. Shared behind an `Arc`: the scheduler holds one, and
/// the HTTP handlers hold another for the services and `run_now`.
pub struct Worker {
    pub(crate) db: DbConnection,
    pub(crate) services: Services,
    pub(crate) settings: WorkerSettings,
    /// The files with a run in flight: one run at a time per budget.
    running: Mutex<HashSet<String>>,
    pub(crate) board: Mutex<Board>,
    pub(crate) slots: Semaphore,
    pub(crate) stop: watch::Sender<bool>,
    pub(crate) limited: crate::limit::Limited,
    // Taken once by the server, which files the proposals and receipts mail asks for.
    wishes: Mutex<Option<Receiver<Wish>>>,
}

/// Marks a file as running until dropped.
pub(crate) struct Running<'a> {
    worker: &'a Worker,
    file_id: String,
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.worker.running_files().remove(&self.file_id);
    }
}

impl Worker {
    pub fn new(db: DbConnection, services: Services, settings: WorkerSettings) -> Arc<Self> {
        let slots = Semaphore::new(settings.concurrency.max(1));
        Arc::new(Self {
            db,
            services,
            settings,
            running: Mutex::new(HashSet::new()),
            board: Mutex::new(Board::default()),
            slots,
            stop: watch::Sender::new(false),
            limited: crate::limit::Limited::default(),
            wishes: Mutex::new(None),
        })
    }

    /// Bank sync, when the server has its key.
    pub fn bank(&self) -> Option<&Arc<BankSync>> {
        self.services.bank.as_ref()
    }

    pub fn inbox(&self) -> &Arc<Inbox> {
        &self.services.inbox
    }

    /// Received mail, when `[mail] enabled`.
    pub fn mail(&self) -> Option<&Arc<Mail>> {
        self.services.mail.as_ref()
    }

    /// Reference documents and their jobs, when `[reference] enabled`.
    pub fn reference(&self) -> Option<&Arc<ReferenceJobs>> {
        self.services.reference.as_ref()
    }

    pub(crate) fn hold_wishes(&self, wishes: Receiver<Wish>) {
        *self.wishes.lock().unwrap_or_else(PoisonError::into_inner) = Some(wishes);
    }

    /// The category changes and receipt splits mail asks a person about, for the one task
    /// that files them.
    pub fn take_mail_wishes(&self) -> Option<Receiver<Wish>> {
        self.wishes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    fn running_files(&self) -> std::sync::MutexGuard<'_, HashSet<String>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Claims a file for one run; none while another run of it is in flight.
    pub(crate) fn begin(&self, file_id: &str) -> Option<Running<'_>> {
        self.running_files()
            .insert(file_id.to_owned())
            .then(|| Running {
                worker: self,
                file_id: file_id.to_owned(),
            })
    }

    pub(crate) fn is_running(&self, file_id: &str) -> bool {
        self.running_files().contains(file_id)
    }

    pub(crate) fn is_stopping(&self) -> bool {
        *self.stop.borrow()
    }
}
