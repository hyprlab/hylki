//! Every other menu on a phone (#728): a menu button's menu model as the
//! same rows as a context menu's sheet, and a popover's own content moved
//! into a sheet while it is open, then handed back to the popover.

use std::cell::RefCell;
use std::collections::HashMap;

use adw::prelude::*;
use gtk::gio;
use gtk::glib;

use super::{sheet, MenuEntry};

thread_local! {
    /// Popovers whose content is in a sheet now, so a popdown closes it.
    static OPEN: RefCell<Vec<(glib::WeakRef<gtk::Popover>, glib::WeakRef<adw::Dialog>)>> =
        const { RefCell::new(Vec::new()) };
    /// Action groups by prefix, for a menu model's checks and greyed items.
    static GROUPS: RefCell<HashMap<String, gio::ActionGroup>> = RefCell::new(HashMap::new());
}

/// Make the actions of `group`, inserted on a widget as `prefix`, known to
/// menus read into a sheet: GTK has no way to look them up from a widget.
pub(crate) fn register_actions(prefix: &str, group: &impl IsA<gio::ActionGroup>) {
    GROUPS.with(|g| {
        g.borrow_mut()
            .insert(prefix.to_owned(), group.clone().upcast())
    });
}

/// On a phone, open `button`'s menu or popover as a sheet.
pub(crate) fn sheet_on_phone(button: &gtk::MenuButton) {
    sheet_on_phone_or(button, |_| {});
}

/// [`sheet_on_phone`], running `desktop` before a popover opens anywhere else
/// (a button's own create-popup function).
pub(crate) fn sheet_on_phone_or(
    button: &gtk::MenuButton,
    desktop: impl Fn(&gtk::MenuButton) + 'static,
) {
    wire(button, desktop, |_| {});
}

/// [`sheet_on_phone`], telling `lay_out` the popover's content is going
/// into a sheet (true) or back to the popover (false), for content laid out
/// for a popover's width.
pub(crate) fn sheet_on_phone_with(button: &gtk::MenuButton, lay_out: impl Fn(bool) + 'static) {
    wire(button, |_| {}, lay_out);
}

fn wire(
    button: &gtk::MenuButton,
    desktop: impl Fn(&gtk::MenuButton) + 'static,
    lay_out: impl Fn(bool) + 'static,
) {
    let lay_out = std::rc::Rc::new(lay_out);
    button.set_create_popup_func(move |b| {
        if !sheet::wanted(b) {
            desktop(b);
            return;
        }
        if let Some(model) = b.menu_model() {
            // Taking the popover off the button also takes the model: put
            // back when the sheet goes.
            b.set_popover(None::<&gtk::Widget>);
            let dialog = sheet::show(b.upcast_ref(), None, entries(&model, b.upcast_ref()));
            let weak = b.downgrade();
            dialog.connect_closed(move |_| {
                if let Some(b) = weak.upgrade() {
                    b.set_menu_model(Some(&model));
                }
            });
        } else if let Some(popover) = b.popover().and_downcast::<gtk::Popover>() {
            b.set_popover(None::<&gtk::Widget>);
            lay_out(true);
            if let Some(dialog) = open(&popover, b.upcast_ref()) {
                let weak = b.downgrade();
                let lay_out = lay_out.clone();
                dialog.connect_closed(move |_| {
                    lay_out(false);
                    if let Some(b) = weak.upgrade() {
                        b.set_popover(Some(&popover));
                    }
                });
            } else {
                lay_out(false);
                b.set_popover(Some(&popover));
                return;
            }
        } else {
            return;
        }
        // Left pressed by the click that opened no popover.
        let b = b.clone();
        glib::idle_add_local_once(move || b.set_active(false));
    });
}

/// Pop `popover` up, or on a phone show its content in a sheet over the
/// window of the widget it is attached to.
pub(crate) fn popup(popover: &gtk::Popover) {
    let parent = popover.parent();
    match parent.filter(sheet::wanted) {
        Some(parent) => {
            if let Some(dialog) = open(popover, &parent) {
                let weak = popover.downgrade();
                dialog.connect_closed(move |_| {
                    if let Some(p) = weak.upgrade() {
                        p.emit_by_name::<()>("closed", &[]);
                    }
                });
            }
        }
        None => popover.popup(),
    }
}

/// Close `popover`, or the sheet its content is in.
pub(crate) fn popdown(popover: &gtk::Popover) {
    let dialog = OPEN.with(|o| {
        o.borrow()
            .iter()
            .find(|(p, _)| p.upgrade().as_ref() == Some(popover))
            .and_then(|(_, d)| d.upgrade())
    });
    match dialog {
        Some(d) => {
            d.close();
        }
        None => popover.popdown(),
    }
}

/// Close the popover or sheet `widget` is in.
pub(crate) fn dismiss(widget: &impl IsA<gtk::Widget>) {
    if let Some(p) = widget
        .ancestor(gtk::Popover::static_type())
        .and_downcast::<gtk::Popover>()
    {
        popdown(&p);
    } else if let Some(d) = widget
        .ancestor(adw::Dialog::static_type())
        .and_downcast::<adw::Dialog>()
        .filter(|d| d.has_css_class("menu-sheet"))
    {
        d.close();
    }
}

/// Move `popover`'s content into a sheet over `parent`'s window until the
/// sheet closes.
fn open(popover: &gtk::Popover, parent: &gtk::Widget) -> Option<adw::Dialog> {
    let child = popover.child()?;
    popover.set_child(None::<&gtk::Widget>);
    let dialog = adw::Dialog::new();
    dialog.add_css_class("popover-sheet");
    // Content that scrolls already keeps its own scroller.
    let (content, scroller) = if child.is::<gtk::ScrolledWindow>() {
        (child.clone(), None)
    } else {
        let s = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .propagate_natural_height(true)
            .child(&child)
            .build();
        (s.clone().upcast(), Some(s))
    };
    // Clear of the drag handle, which the sheet draws over its content.
    content.set_margin_top(24);
    content.set_margin_bottom(12);
    content.set_margin_start(12);
    content.set_margin_end(12);
    sheet::present(&dialog, parent, &content);
    OPEN.with(|o| {
        o.borrow_mut()
            .push((popover.downgrade(), dialog.downgrade()))
    });
    let weak = popover.downgrade();
    dialog.connect_closed(move |d| {
        OPEN.with(|o| {
            o.borrow_mut()
                .retain(|(_, w)| w.upgrade().is_some_and(|w| &w != d))
        });
        d.set_child(None::<&gtk::Widget>);
        if let Some(s) = &scroller {
            s.set_child(None::<&gtk::Widget>);
        }
        if scroller.is_none() {
            for m in [
                gtk::Widget::set_margin_top,
                gtk::Widget::set_margin_bottom,
                gtk::Widget::set_margin_start,
                gtk::Widget::set_margin_end,
            ] {
                m(&child, 0);
            }
        }
        if let Some(p) = weak.upgrade() {
            p.set_child(Some(&child));
        }
    });
    Some(dialog)
}

/// A menu model's items as entries: each section a section, each submenu a
/// page, a check or radio item ticked when its action says so.
fn entries(model: &gio::MenuModel, widget: &gtk::Widget) -> Vec<Vec<MenuEntry>> {
    let mut sections = vec![Vec::new()];
    for i in 0..model.n_items() {
        if let Some(section) = model.item_link(i, gio::MENU_LINK_SECTION) {
            sections.extend(entries(&section, widget));
            sections.push(Vec::new());
            continue;
        }
        let Some(label) = string_attr(model, i, gio::MENU_ATTRIBUTE_LABEL) else {
            continue;
        };
        let label = without_mnemonic(&label);
        if let Some(sub) = model.item_link(i, gio::MENU_LINK_SUBMENU) {
            if let Some(last) = sections.last_mut() {
                last.push(MenuEntry::submenu(label, entries(&sub, widget)));
            }
            continue;
        }
        let action = string_attr(model, i, gio::MENU_ATTRIBUTE_ACTION);
        let target = model.item_attribute_value(i, gio::MENU_ATTRIBUTE_TARGET, None);
        let group = action.as_deref().and_then(lookup);
        let name = action
            .as_deref()
            .and_then(|a| a.split_once('.'))
            .map(|(_, n)| n.to_owned());
        let (enabled, checked) = match (&group, &name) {
            (Some(g), Some(n)) if g.has_action(n) => {
                let state = g.action_state(n);
                let checked = match (&state, &target) {
                    (Some(s), Some(t)) => s == t,
                    (Some(s), None) => s.get::<bool>() == Some(true),
                    _ => false,
                };
                (g.is_action_enabled(n), checked)
            }
            _ => (action.is_some(), false),
        };
        let weak = widget.downgrade();
        let entry = MenuEntry::new(label, move || {
            let (Some(w), Some(a)) = (weak.upgrade(), action.as_deref()) else {
                return;
            };
            let _ = w.activate_action(a, target.as_ref());
        })
        .enabled(enabled)
        .checked(checked);
        if let Some(last) = sections.last_mut() {
            last.push(entry);
        }
    }
    sections.retain(|s| !s.is_empty());
    sections
}

fn string_attr(model: &gio::MenuModel, i: i32, name: &str) -> Option<String> {
    model
        .item_attribute_value(i, name, Some(glib::VariantTy::STRING))
        .and_then(|v| v.get::<String>())
}

/// The group an action name such as `app.quit` belongs to.
fn lookup(action: &str) -> Option<gio::ActionGroup> {
    let (prefix, _) = action.split_once('.')?;
    if prefix == "app" {
        return gio::Application::default().map(|a| a.upcast());
    }
    GROUPS.with(|g| g.borrow().get(prefix).cloned())
}

/// A label as shown: `_` marks a mnemonic, `__` a real underscore.
fn without_mnemonic(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '_' {
            if chars.peek() == Some(&'_') {
                out.push('_');
                chars.next();
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::without_mnemonic;

    #[test]
    fn mnemonics_are_dropped() {
        assert_eq!(without_mnemonic("_Quit"), "Quit");
        assert_eq!(without_mnemonic("snake__case"), "snake_case");
        assert_eq!(without_mnemonic("Plain"), "Plain");
    }
}
