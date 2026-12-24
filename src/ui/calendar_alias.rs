//! Set Alias… (#878): a name of the user's own for a calendar or a task
//! list, in place of the one its server gives it. Kept here; the server
//! keeps its own.

use adw::prelude::*;

use crate::calendar::prefs::CalendarPrefs;
use crate::calendar::store::CalInfo;
use crate::i18n::{i18n, i18n_f};

/// Ask for `cal`'s alias over `parent`; `saved` runs once it is kept.
pub(crate) fn ask(parent: &impl IsA<gtk::Widget>, cal: &CalInfo, saved: impl Fn() + 'static) {
    let d = adw::AlertDialog::new(
        Some(&i18n("Set Alias")),
        Some(&i18n_f(
            "Shown here instead of “{name}”. Leave it empty to use that name.",
            &[("name", &cal.own_name)],
        )),
    );
    d.add_response("cancel", &i18n("Cancel"));
    d.add_response("save", &i18n("Save"));
    d.set_close_response("cancel");
    d.set_default_response(Some("save"));
    d.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    let entry = gtk::Entry::new();
    entry.set_placeholder_text(Some(&cal.own_name));
    if cal.name != cal.own_name {
        entry.set_text(&cal.name);
    }
    entry.set_activates_default(true);
    d.set_extra_child(Some(&entry));
    let field = entry.clone();
    let (uid, own) = (cal.uid.clone(), cal.own_name.clone());
    d.connect_response(Some("save"), move |_, _| {
        CalendarPrefs::update(|p| p.set_alias(&uid, &own, &entry.text()));
        saved();
    });
    d.present(Some(parent));
    // Presenting puts the focus on Save.
    field.grab_focus();
}
