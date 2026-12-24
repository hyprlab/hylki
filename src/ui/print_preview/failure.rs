//! Saying that printing did not work (#875): in the log, and in a dialog
//! over the window it was asked from. A job that never reached the queue
//! looked just like one that had.

use gtk::glib;

use crate::i18n::i18n;

/// Whether the user closed the print dialog: the ordinary way to change
/// one's mind, not a failure. Any other error is one, though it arrives
/// the same way.
fn dismissed(e: &glib::Error) -> bool {
    matches!(
        e.kind::<gtk::DialogError>(),
        Some(gtk::DialogError::Dismissed | gtk::DialogError::Cancelled)
    )
}

/// The print dialog gave no printer and paper to print with.
pub(super) fn from_dialog(parent: Option<&gtk::Window>, e: &glib::Error) {
    if dismissed(e) {
        tracing::debug!("print dialog dismissed: {e}");
    } else {
        show(parent, &e.to_string());
    }
}

/// What came of handing the file to the printer.
pub(super) fn sent(parent: Option<&gtk::Window>, result: Result<(), glib::Error>) {
    match result {
        // As far as Hylki can tell: what the queue does next is its own.
        Ok(()) => tracing::info!("print job handed over"),
        Err(e) => from_dialog(parent, &e),
    }
}

/// Log why printing failed, and tell the user.
pub(super) fn show(parent: Option<&gtk::Window>, why: &str) {
    tracing::warn!("printing failed: {why}");
    crate::ui::dialog::alert(parent, &i18n("Could Not Print"), why);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_closed_dialog_is_quiet() {
        let e = |kind| glib::Error::new(kind, "why");
        assert!(dismissed(&e(gtk::DialogError::Dismissed)));
        assert!(dismissed(&e(gtk::DialogError::Cancelled)));
        assert!(!dismissed(&e(gtk::DialogError::Failed)));
        assert!(!dismissed(&glib::Error::new(gtk::gio::IOErrorEnum::Failed, "why")));
    }
}
