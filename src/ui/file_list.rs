//! The window an mbox file of many messages opens in (#398): one row per
//! message, newest first, with a search over senders and subjects. Rows are
//! drawn as they scroll into view, so a folder of thousands opens at once,
//! and a message is only rendered when it is opened.

use adw::prelude::*;
use std::rc::Rc;

use crate::i18n::{i18n, i18n_f, ni18n_f};
use crate::models::Message;

/// The icon of everything that imports mail.
pub(crate) const IMPORT_ICON: &str = "folder-download-symbolic";

/// What the window asks of the app.
pub(crate) struct FileListHooks {
    /// Open the message at this index of the list handed in.
    pub(crate) open: Box<dyn Fn(usize)>,
    /// Import every message: the button, to place the picker under.
    pub(crate) import_all: Box<dyn Fn(&gtk::Button)>,
    pub(crate) closed: Box<dyn Fn()>,
}

/// What an Import… button holds: the arrow Download has, and its label.
pub(crate) fn import_content(label: &str) -> adw::ButtonContent {
    adw::ButtonContent::builder()
        .icon_name(IMPORT_ICON)
        .label(label)
        .build()
}

/// Build and show the window, titled with the file's name. Like a message's
/// own window it has no parent, so it can go behind the main one.
pub(crate) fn show(
    file_name: &str,
    messages: Rc<Vec<Message>>,
    hooks: FileListHooks,
) -> adw::Window {
    let hooks = Rc::new(hooks);
    let window = adw::Window::builder()
        .default_width(720)
        .default_height(640)
        .title(file_name)
        .build();

    let title = adw::WindowTitle::new(
        file_name,
        &ni18n_f(
            "One message",
            "{n} messages",
            messages.len() as u32,
            &[("n", &messages.len().to_string())],
        ),
    );
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&title));
    let import = gtk::Button::new();
    import.set_child(Some(&import_content(&i18n("Import All…"))));
    {
        let hooks = hooks.clone();
        import.connect_clicked(move |b| (hooks.import_all)(b));
    }
    header.pack_start(&import);

    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some(&i18n("Search senders and subjects")));
    search.set_hexpand(true);
    let search_bar = gtk::SearchBar::new();
    search_bar.set_child(Some(&search));
    search_bar.connect_entry(&search);
    search_bar.set_key_capture_widget(Some(&window));
    search_bar.set_search_mode(true);
    search_bar.set_show_close_button(false);

    // Newest first, as a folder lists them; the store holds indexes into
    // `messages`.
    let mut order: Vec<usize> = (0..messages.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(messages[i].timestamp));
    let store = gtk::gio::ListStore::new::<gtk::glib::BoxedAnyObject>();
    let items: Vec<gtk::glib::BoxedAnyObject> = order
        .into_iter()
        .map(gtk::glib::BoxedAnyObject::new)
        .collect();
    store.extend_from_slice(&items);

    let filter = {
        let messages = messages.clone();
        let search = search.clone();
        gtk::CustomFilter::new(move |obj| {
            let query = search.text().to_lowercase();
            if query.is_empty() {
                return true;
            }
            let Some(i) = index_of(obj) else { return false };
            let m = &messages[i];
            [&m.from_name, &m.from_addr, &m.subject]
                .iter()
                .any(|s| s.to_lowercase().contains(&query))
        })
    };
    let filtered = gtk::FilterListModel::new(Some(store), Some(filter.clone()));
    search.connect_search_changed(move |_| filter.changed(gtk::FilterChange::Different));

    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
            return;
        };
        item.set_child(Some(&Row::new().root));
    });
    {
        let messages = messages.clone();
        factory.connect_bind(move |_, item| {
            let Some(item) = item.downcast_ref::<gtk::ListItem>() else {
                return;
            };
            let (Some(i), Some(root)) = (item.item().as_ref().and_then(index_of), item.child())
            else {
                return;
            };
            Row::of(&root).fill(&messages[i]);
        });
    }

    let selection = gtk::SingleSelection::new(Some(filtered.clone()));
    selection.set_autoselect(false);
    let list = gtk::ListView::new(Some(selection), Some(factory));
    list.set_single_click_activate(true);
    list.add_css_class("navigation-sidebar");
    {
        let hooks = hooks.clone();
        list.connect_activate(move |list, pos| {
            let Some(model) = list.model() else { return };
            if let Some(i) = model.item(pos).as_ref().and_then(index_of) {
                (hooks.open)(i);
            }
        });
    }
    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(&list)
        .build();

    let empty = adw::StatusPage::builder()
        .icon_name("edit-find-symbolic")
        .title(i18n("No Results"))
        .vexpand(true)
        .build();
    empty.add_css_class("compact");
    let stack = gtk::Stack::new();
    stack.add_named(&scrolled, Some("list"));
    stack.add_named(&empty, Some("empty"));
    {
        let stack = stack.clone();
        filtered.connect_items_changed(move |model, _, _, _| {
            stack.set_visible_child_name(if model.n_items() == 0 {
                "empty"
            } else {
                "list"
            });
        });
    }

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&search_bar);
    content.append(&stack);
    let view = adw::ToolbarView::new();
    view.add_top_bar(&header);
    view.set_content(Some(&content));
    window.set_content(Some(&view));

    let keys = gtk::EventControllerKey::new();
    {
        let window = window.clone();
        keys.connect_key_pressed(move |_, key, _, mods| {
            if key == gtk::gdk::Key::Escape
                || (key == gtk::gdk::Key::w && mods.contains(gtk::gdk::ModifierType::CONTROL_MASK))
            {
                window.close();
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);
    window.connect_close_request(move |_| {
        (hooks.closed)();
        gtk::glib::Propagation::Proceed
    });
    window.present();
    list.grab_focus();
    window
}

fn index_of(obj: &gtk::glib::Object) -> Option<usize> {
    obj.downcast_ref::<gtk::glib::BoxedAnyObject>()
        .and_then(|b| b.try_borrow::<usize>().ok().map(|i| *i))
}

/// One row: the sender and date over the subject.
struct Row {
    root: gtk::Box,
    sender: gtk::Label,
    date: gtk::Label,
    subject: gtk::Label,
    clip: gtk::Image,
}

impl Row {
    fn new() -> Self {
        let label = |xalign: f32| {
            let l = gtk::Label::new(None);
            l.set_xalign(xalign);
            l.set_ellipsize(gtk::pango::EllipsizeMode::End);
            l
        };
        let sender = label(0.0);
        sender.set_hexpand(true);
        let date = label(1.0);
        date.add_css_class("dim-label");
        date.add_css_class("caption");
        let clip = gtk::Image::from_icon_name("mail-attachment-symbolic");
        clip.add_css_class("dim-label");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        top.append(&sender);
        top.append(&clip);
        top.append(&date);
        let subject = label(0.0);
        subject.add_css_class("dim-label");
        let root = gtk::Box::new(gtk::Orientation::Vertical, 2);
        root.set_margin_top(6);
        root.set_margin_bottom(6);
        root.set_margin_start(6);
        root.set_margin_end(6);
        root.append(&top);
        root.append(&subject);
        Row {
            root,
            sender,
            date,
            subject,
            clip,
        }
    }

    /// The row's parts again, from the widget the list hands back.
    fn of(root: &gtk::Widget) -> Self {
        let root = root
            .clone()
            .downcast::<gtk::Box>()
            .expect("a file list row");
        let top = root
            .first_child()
            .and_downcast::<gtk::Box>()
            .expect("its top line");
        let sender = top
            .first_child()
            .and_downcast::<gtk::Label>()
            .expect("sender");
        let clip = sender
            .next_sibling()
            .and_downcast::<gtk::Image>()
            .expect("clip");
        let date = clip
            .next_sibling()
            .and_downcast::<gtk::Label>()
            .expect("date");
        let subject = top
            .next_sibling()
            .and_downcast::<gtk::Label>()
            .expect("subject");
        Row {
            root,
            sender,
            date,
            subject,
            clip,
        }
    }

    fn fill(&self, m: &Message) {
        let name = if m.from_name.is_empty() {
            &m.from_addr
        } else {
            &m.from_name
        };
        self.sender.set_text(name);
        self.sender
            .set_tooltip_text((!m.from_addr.is_empty()).then_some(m.from_addr.as_str()));
        if m.unread {
            self.sender.add_css_class("heading");
        } else {
            self.sender.remove_css_class("heading");
        }
        self.date.set_text(&m.date);
        self.clip.set_visible(m.has_attachment);
        if m.subject.trim().is_empty() {
            self.subject.set_text(&i18n("(no subject)"));
        } else {
            self.subject.set_text(&m.subject);
        }
        self.root
            .update_property(&[gtk::accessible::Property::Label(&i18n_f(
                "{sender}, {subject}, {date}",
                &[("sender", name), ("subject", &m.subject), ("date", &m.date)],
            ))]);
    }
}
