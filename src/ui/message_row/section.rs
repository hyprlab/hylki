//! The headings that divide the list: by date (#435), or by who wrote (#900).

use std::sync::Arc;

use crate::i18n::i18n;

/// The heading a row sits under. `None` everywhere when the list is not
/// grouped: one section, and no heading.
#[derive(Clone, Debug, Default)]
pub(crate) enum Section {
    #[default]
    None,
    Day(DaySection),
    People(Arc<PeopleHeading>),
}

/// The person, or the people, a group of the list is for.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct PeopleHeading {
    /// Their addresses, lower case, in order: what makes two groups one.
    pub(crate) key: String,
    /// Their names, as the heading shows them.
    pub(crate) label: String,
    /// Names and addresses, for the tooltip.
    pub(crate) tip: String,
}

/// By who a group holds, not by the name on it: two runs of one group side
/// by side are one section to the view, or GTK aborts (#449).
impl PartialEq for Section {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Section::None, Section::None) => true,
            (Section::Day(a), Section::Day(b)) => a == b,
            (Section::People(a), Section::People(b)) => Arc::ptr_eq(a, b) || a.key == b.key,
            _ => false,
        }
    }
}

impl Eq for Section {}

impl Section {
    pub(crate) fn is_none(&self) -> bool {
        matches!(self, Section::None)
    }

    pub(crate) fn label(&self) -> String {
        match self {
            Section::None => String::new(),
            Section::Day(day) => day.label(),
            Section::People(people) => people.label.clone(),
        }
    }

    pub(crate) fn tip(&self) -> Option<&str> {
        match self {
            Section::People(people) => Some(&people.tip),
            _ => None,
        }
    }

    /// Whether the headings read the same.
    pub(super) fn same_text(&self, other: &Self) -> bool {
        match (self, other) {
            (Section::People(a), Section::People(b)) => Arc::ptr_eq(a, b) || a == b,
            _ => true,
        }
    }

    /// Two numbers that tell this section's folded row from every other's.
    pub(super) fn stub_ids(&self) -> (u32, u32) {
        match self {
            Section::None => (u32::MAX, u32::MAX),
            Section::Day(day) => (u32::MAX, u32::MAX - 1 - *day as u32),
            Section::People(people) => {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                people.key.hash(&mut h);
                let h = h.finish();
                // The id up where no message's UID is: rows leave the list
                // by id alone.
                ((h >> 32) as u32, h as u32 | 0xF000_0000)
            }
        }
    }
}

/// A date heading (#435).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DaySection {
    Today,
    Yesterday,
    LastWeek,
    LastFortnight,
    Older,
}

impl DaySection {
    pub(crate) const ALL: [DaySection; 5] = [
        DaySection::Today,
        DaySection::Yesterday,
        DaySection::LastWeek,
        DaySection::LastFortnight,
        DaySection::Older,
    ];

    /// The section `ts` falls in, given the local midnights that start
    /// today, yesterday, the last 7 days and the last 14 days
    /// (`crate::datefmt::day_starts`). Mail dated ahead of the clock counts
    /// as today's.
    pub(crate) fn of(ts: i64, starts: &[i64; 4]) -> Self {
        let [today, yesterday, week, fortnight] = *starts;
        if ts >= today {
            DaySection::Today
        } else if ts >= yesterday {
            DaySection::Yesterday
        } else if ts >= week {
            DaySection::LastWeek
        } else if ts >= fortnight {
            DaySection::LastFortnight
        } else {
            DaySection::Older
        }
    }

    pub(crate) fn label(self) -> String {
        match self {
            DaySection::Today => i18n("Today"),
            DaySection::Yesterday => i18n("Yesterday"),
            DaySection::LastWeek => i18n("Last 7 days"),
            DaySection::LastFortnight => i18n("Last 14 days"),
            DaySection::Older => i18n("Older"),
        }
    }

    /// The section's name in the settings, where a view keeps the ones it
    /// has folded (#659).
    pub(crate) fn key(self) -> &'static str {
        match self {
            DaySection::Today => "today",
            DaySection::Yesterday => "yesterday",
            DaySection::LastWeek => "week",
            DaySection::LastFortnight => "fortnight",
            DaySection::Older => "older",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<Self> {
        DaySection::ALL.into_iter().find(|s| s.key() == key)
    }
}
