use fgbudget_wire_meta::ApiError;

use fgbudget_handlers::lookup::Lookup;

/// Refuses a name another payee has, case aside. Upstream lets two payees share a name; this
/// API finds payees by name, so it keeps names apart.
pub(crate) fn ensure_free(lookup: &Lookup, name: &str, own: Option<&str>) -> Result<(), ApiError> {
    match lookup.payee_named(name) {
        Some(payee) if Some(payee.id.as_str()) != own => {
            Err(ApiError::conflict("A payee has this name"))
        }
        _ => Ok(()),
    }
}
