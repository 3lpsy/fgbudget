use std::fmt;
use std::rc::Rc;

/// What a toast offers besides its words, such as the undo of what it confirms.
#[derive(Clone)]
pub struct ToastAction {
    pub label: &'static str,
    run: Rc<dyn Fn()>,
}

impl ToastAction {
    pub fn new(label: &'static str, run: impl Fn() + 'static) -> Self {
        Self {
            label,
            run: Rc::new(run),
        }
    }

    pub fn call(&self) {
        (self.run)();
    }
}

impl PartialEq for ToastAction {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.run, &other.run)
    }
}

impl Eq for ToastAction {}

impl fmt::Debug for ToastAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ToastAction")
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

/// A short message that confirms a write or reports a failure, then leaves by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Toast {
    pub id: u64,
    pub text: String,
    pub is_error: bool,
    pub action: Option<ToastAction>,
}

/// How long a toast stays, in milliseconds. An error stays longer: it has to be read. One
/// that offers an action stays longest: it has to be read and reached.
pub(crate) fn lifetime(is_error: bool, has_action: bool) -> u32 {
    match (has_action, is_error) {
        (true, _) => 8_000,
        (false, true) => 7_000,
        (false, false) => 3_500,
    }
}
