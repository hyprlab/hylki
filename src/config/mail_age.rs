//! How old a folder's mail may get before it goes to Trash (#842): a number
//! and a unit, kept per folder in `privacy.toml`.

use chrono::{DateTime, Duration, Months, Utc};
use serde::{Deserialize, Serialize};

/// The units an age is given in. Nothing shorter than a day: IMAP searches
/// by date alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AgeUnit {
    Days,
    Weeks,
    Months,
    Years,
}

impl AgeUnit {
    pub(crate) const ALL: [AgeUnit; 4] = [
        AgeUnit::Days,
        AgeUnit::Weeks,
        AgeUnit::Months,
        AgeUnit::Years,
    ];

    pub(crate) fn key(self) -> &'static str {
        match self {
            AgeUnit::Days => "days",
            AgeUnit::Weeks => "weeks",
            AgeUnit::Months => "months",
            AgeUnit::Years => "years",
        }
    }

    pub(crate) fn from_key(key: &str) -> Option<AgeUnit> {
        AgeUnit::ALL.into_iter().find(|u| u.key() == key)
    }
}

/// A folder's age limit. The unit is kept as its key, so a file with one
/// this version does not know still loads; such a limit is never reached.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub(crate) struct MailAge {
    #[serde(default)]
    pub(crate) count: u32,
    #[serde(default)]
    pub(crate) unit: String,
}

impl MailAge {
    pub(crate) fn new(count: u32, unit: AgeUnit) -> Self {
        Self {
            count,
            unit: unit.key().to_string(),
        }
    }

    /// The moment, as a Unix time, that mail received before has passed
    /// this age at `now`. `None` when there is no telling: a count of zero,
    /// an unknown unit or a date out of range must never match any mail.
    pub(crate) fn cutoff(&self, now: DateTime<Utc>) -> Option<i64> {
        if self.count == 0 {
            return None;
        }
        let n = self.count;
        let then = match AgeUnit::from_key(&self.unit)? {
            AgeUnit::Days => now.checked_sub_signed(Duration::days(i64::from(n)))?,
            AgeUnit::Weeks => now.checked_sub_signed(Duration::weeks(i64::from(n)))?,
            AgeUnit::Months => now.checked_sub_months(Months::new(n))?,
            AgeUnit::Years => now.checked_sub_months(Months::new(n.checked_mul(12)?))?,
        };
        Some(then.timestamp()).filter(|t| *t > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> DateTime<Utc> {
        text.parse().unwrap()
    }

    #[test]
    fn an_age_counts_back_by_the_calendar() {
        let now = at("2026-03-31T10:00:00Z");
        let cutoff = |n, unit| MailAge::new(n, unit).cutoff(now).unwrap();
        assert_eq!(
            cutoff(1, AgeUnit::Days),
            at("2026-03-30T10:00:00Z").timestamp()
        );
        assert_eq!(
            cutoff(2, AgeUnit::Weeks),
            at("2026-03-17T10:00:00Z").timestamp()
        );
        // The last day of a shorter month, not the start of the next.
        assert_eq!(
            cutoff(1, AgeUnit::Months),
            at("2026-02-28T10:00:00Z").timestamp()
        );
        assert_eq!(
            cutoff(2, AgeUnit::Years),
            at("2024-03-31T10:00:00Z").timestamp()
        );
    }

    #[test]
    fn an_age_that_makes_no_sense_reaches_no_mail() {
        let now = at("2026-03-31T10:00:00Z");
        assert_eq!(MailAge::default().cutoff(now), None);
        assert_eq!(MailAge::new(0, AgeUnit::Days).cutoff(now), None);
        let unknown = MailAge {
            count: 3,
            unit: "fortnights".into(),
        };
        assert_eq!(unknown.cutoff(now), None);
        assert_eq!(MailAge::new(u32::MAX, AgeUnit::Years).cutoff(now), None);
        assert_eq!(MailAge::new(999, AgeUnit::Years).cutoff(now), None);
    }
}
