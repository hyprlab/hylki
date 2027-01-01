//! The bar that says remote content is blocked: the shield, the words, and
//! the two buttons. It lays itself out in the width it is given, in one row
//! while the words keep to two lines beside the buttons. Narrower, the
//! buttons go under the words, side by side or one under the other. A box
//! cannot do this: in one row it asks for that row's width, which held the
//! reader wider than a phone, or than a desktop pane at large text (#728).

use crate::i18n::i18n;
use adw::prelude::*;
use gtk::{glib, subclass::prelude::*};

/// Between the shield, the words and the buttons, along a row.
const SPACING: i32 = 8;
/// Between the words and the buttons under them, and between two rows of
/// buttons.
const LINE_SPACING: i32 = 4;
/// Above and below the words and the buttons under them, past the bar's own
/// padding: one row stands in the middle of the bar and needs none.
const ROWS_PADDING: i32 = 5;
/// A button's height in one row, GNOME's usual. Under the words it is as low
/// as the style sheet lets it, so the bar takes little of a phone's height.
const ROW_BUTTON_HEIGHT: i32 = 34;

/// Where the buttons go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrangement {
    /// After the words, in one row.
    Beside,
    /// Under the words, side by side.
    Under,
    /// Under the words, one under the other.
    Stacked,
}

/// How a bar with `room` past its shield is laid out. `buttons` are the two
/// buttons' natural widths; `words_fit` says whether the words read well in
/// a width.
fn arrangement(room: i32, buttons: [i32; 2], words_fit: impl Fn(i32) -> bool) -> Arrangement {
    let pair = buttons[0] + SPACING + buttons[1];
    if words_fit(room - SPACING - pair) {
        Arrangement::Beside
    } else if pair <= room {
        Arrangement::Under
    } else {
        Arrangement::Stacked
    }
}

/// One child's place, as if read left to right.
struct Place {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// A laid-out bar: its height, and the places of the shield, the words and
/// the two buttons.
struct Plan {
    height: i32,
    places: [Place; 4],
}

mod imp {
    use super::*;

    pub(crate) struct RemoteBar {
        pub(super) shield: gtk::Image,
        pub(super) words: gtk::Label,
        pub(super) load: gtk::Button,
        pub(super) always: gtk::Button,
    }

    impl Default for RemoteBar {
        fn default() -> Self {
            // Shortened only where it is wider than the whole bar.
            let button =
                |label: String| gtk::Button::builder().label(label).can_shrink(true).build();
            Self {
                shield: gtk::Image::from_icon_name("security-high-symbolic"),
                words: gtk::Label::builder()
                    .label(i18n("Remote content is blocked to protect your privacy."))
                    .wrap(true)
                    // The natural width is the one line's.
                    .natural_wrap_mode(gtk::NaturalWrapMode::None)
                    .xalign(0.0)
                    .build(),
                load: button(i18n("Load")),
                always: button(i18n("Always Allow Sender")),
            }
        }
    }

    #[glib::object_subclass]
    impl ObjectSubclass for RemoteBar {
        const NAME: &'static str = "HylkiRemoteBar";
        type Type = super::RemoteBar;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for RemoteBar {
        fn constructed(&self) {
            self.parent_constructed();
            let obj = self.obj();
            obj.add_css_class("remote-alert");
            for child in obj.parts() {
                child.set_parent(&*obj);
            }
        }

        fn dispose(&self) {
            while let Some(child) = self.obj().first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for RemoteBar {
        fn request_mode(&self) -> gtk::SizeRequestMode {
            gtk::SizeRequestMode::HeightForWidth
        }

        fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
            let obj = self.obj();
            if orientation == gtk::Orientation::Horizontal {
                let [shield, words, load, always] = obj.parts().map(|part| {
                    let (min, nat, _, _) = part.measure(orientation, -1);
                    (min, nat)
                });
                let indent = shield.1 + SPACING;
                (
                    indent + words.0.max(load.0).max(always.0),
                    indent + words.1 + SPACING + load.1 + SPACING + always.1,
                    -1,
                    -1,
                )
            } else {
                let width = if for_size < 0 {
                    self.measure(gtk::Orientation::Horizontal, -1).1
                } else {
                    for_size
                };
                let height = obj.plan(width).height;
                (height, height, -1, -1)
            }
        }

        fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
            let obj = self.obj();
            let plan = obj.plan(width);
            let rtl = obj.direction() == gtk::TextDirection::Rtl;
            // The style sheet's minimum height can be more than is needed.
            let top = (height - plan.height).max(0) / 2;
            for (part, p) in obj.parts().iter().zip(&plan.places) {
                let x = if rtl { width - p.x - p.w } else { p.x };
                part.size_allocate(&gtk::Allocation::new(x, top + p.y, p.w, p.h), -1);
            }
        }
    }
}

glib::wrapper! {
    pub(crate) struct RemoteBar(ObjectSubclass<imp::RemoteBar>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Default for RemoteBar {
    fn default() -> Self {
        glib::Object::new()
    }
}

impl RemoteBar {
    /// Load was clicked: this message, this once.
    pub(super) fn connect_load(&self, f: impl Fn(&gtk::Button) + 'static) {
        self.imp().load.connect_clicked(f);
    }

    /// Always Allow Sender was clicked.
    pub(super) fn connect_always_allow(&self, f: impl Fn(&gtk::Button) + 'static) {
        self.imp().always.connect_clicked(f);
    }

    /// The address Always Allow Sender would allow, as its tooltip.
    pub(super) fn set_sender(&self, address: Option<&str>) {
        self.imp().always.set_tooltip_text(address);
    }

    /// The shield, the words, Load and Always Allow Sender.
    fn parts(&self) -> [gtk::Widget; 4] {
        let imp = self.imp();
        [
            imp.shield.clone().upcast(),
            imp.words.clone().upcast(),
            imp.load.clone().upcast(),
            imp.always.clone().upcast(),
        ]
    }

    fn plan(&self, width: i32) -> Plan {
        let [shield, words, load, always] = self.parts();
        let wide = |w: &gtk::Widget| w.measure(gtk::Orientation::Horizontal, -1);
        let tall = |w: &gtk::Widget, width: i32| w.measure(gtk::Orientation::Vertical, width).1;

        let (shield_w, shield_h) = (wide(&shield).1, tall(&shield, -1));
        let (words_min, words_line, _, _) = wide(&words);
        let indent = shield_w + SPACING;
        let room = (width - indent).max(words_min);
        let two_lines = tall(&words, words_line) * 2;
        let (load_w, always_w) = (wide(&load).1, wide(&always).1);
        let button_h = tall(&load, -1).max(tall(&always, -1));

        let how = arrangement(room, [load_w, always_w], |w| {
            w >= words_min && tall(&words, w) <= two_lines
        });
        if how == Arrangement::Beside {
            let words_w = room - 2 * SPACING - load_w - always_w;
            let words_h = tall(&words, words_w);
            let button_h = button_h.max(ROW_BUTTON_HEIGHT);
            let height = words_h.max(button_h).max(shield_h);
            let place = |x: i32, w: i32, h: i32| Place {
                x,
                y: (height - h) / 2,
                w,
                h,
            };
            let load_x = indent + words_w + SPACING;
            return Plan {
                height,
                places: [
                    place(0, shield_w, shield_h),
                    place(indent, words_w, words_h),
                    place(load_x, load_w, button_h),
                    place(load_x + load_w + SPACING, always_w, button_h),
                ],
            };
        }

        let words_h = tall(&words, room);
        let first_h = words_h.max(shield_h);
        let under = ROWS_PADDING + first_h + LINE_SPACING;
        let button = |x: i32, y: i32, w: i32| Place {
            x,
            y,
            w,
            h: button_h,
        };
        let (load, always) = if how == Arrangement::Under {
            (
                button(indent, under, load_w),
                button(indent + load_w + SPACING, under, always_w),
            )
        } else {
            // One width for both, the wider one's.
            let w = load_w.max(always_w).min(room);
            (
                button(indent, under, w),
                button(indent, under + button_h + LINE_SPACING, w),
            )
        };
        Plan {
            height: always.y + button_h + ROWS_PADDING,
            places: [
                Place {
                    x: 0,
                    y: ROWS_PADDING + (first_h - shield_h) / 2,
                    w: shield_w,
                    h: shield_h,
                },
                Place {
                    x: indent,
                    y: ROWS_PADDING + (first_h - words_h) / 2,
                    w: room,
                    h: words_h,
                },
                load,
                always,
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words of 400 pixels on one line, which read well in 200 or more.
    fn at(room: i32, buttons: [i32; 2]) -> Arrangement {
        arrangement(room, buttons, |w| w >= 200)
    }

    #[test]
    fn the_buttons_go_under_the_words_before_they_squeeze_them() {
        let buttons = [60, 140];
        assert_eq!(at(700, buttons), Arrangement::Beside);
        // 200 for the words, 8 and 208 for the buttons.
        assert_eq!(at(416, buttons), Arrangement::Beside);
        assert_eq!(at(415, buttons), Arrangement::Under);
        assert_eq!(at(208, buttons), Arrangement::Under);
    }

    #[test]
    fn a_pair_wider_than_the_bar_is_stacked() {
        assert_eq!(at(207, [60, 140]), Arrangement::Stacked);
        assert_eq!(at(100, [60, 140]), Arrangement::Stacked);
    }
}
