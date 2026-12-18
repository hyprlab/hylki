//! A patch series for the demo (#820), with `HYLKI_DEMO_TREE=1`: replies
//! to each patch arriving in a mixed order, the shape a reply tree is for.
//! Off by default, so the demo the README shows is unchanged.

use crate::models::Message;

/// (id, from, address, subject, answers, minutes after the cover letter, text)
type Part = (u32, &'static str, &'static str, &'static str, &'static [u32], i64, &'static str);

const SERIES: &[Part] = &[
    (200, "Mira Okafor", "mira@kernel.example", "[PATCH 0/3] scheduler: batch throttling and fixes", &[], 0,
        "This series reworks batch throttling and fixes two bugs found while testing it."),
    (201, "Mira Okafor", "mira@kernel.example", "[PATCH 1/3] scheduler: reduce queue lock contention", &[200], 1,
        "Take the queue lock once per batch instead of once per job."),
    (202, "Mira Okafor", "mira@kernel.example", "[PATCH 2/3] scheduler: fix fence signal on job cancel", &[200], 2,
        "A canceled job never signaled its fence, so waiters hung."),
    (203, "Mira Okafor", "mira@kernel.example", "[PATCH 3/3] scheduler: add selftest for batch throttling", &[200], 3,
        "Cover the new throttling path with a selftest."),
    (204, "Tomas Lind", "tomas@kernel.example", "Re: [PATCH 3/3] scheduler: add selftest for batch throttling", &[200, 203], 120,
        "The selftest needs a timeout, or it hangs the run when throttling breaks."),
    (205, "Ines Duarte", "ines@kernel.example", "Re: [PATCH 1/3] scheduler: reduce queue lock contention", &[200, 201], 180,
        "Did you measure this on a single queue? The batch path may cost more there."),
    (206, "Tomas Lind", "tomas@kernel.example", "Re: [PATCH 2/3] scheduler: fix fence signal on job cancel", &[200, 202], 240,
        "Reviewed-by: Tomas Lind"),
    (207, "Mira Okafor", "mira@kernel.example", "Re: [PATCH 3/3] scheduler: add selftest for batch throttling", &[200, 203, 204], 300,
        "Good point, v2 adds a ten second timeout."),
    (208, "Mira Okafor", "mira@kernel.example", "Re: [PATCH 1/3] scheduler: reduce queue lock contention", &[200, 201, 205], 360,
        "Yes, a single queue is within noise. Numbers below."),
    (209, "Ines Duarte", "ines@kernel.example", "Re: [PATCH 1/3] scheduler: reduce queue lock contention", &[200, 201, 205, 208], 420,
        "Thanks, that settles it for me."),
    (210, "Mira Okafor", "mira@kernel.example", "Re: [PATCH 2/3] scheduler: fix fence signal on job cancel", &[200, 202, 206], 450,
        "Thanks, picked up for v2."),
    (211, "Ines Duarte", "ines@kernel.example", "Re: [PATCH 3/3] scheduler: add selftest for batch throttling", &[200, 203, 204], 480,
        "Agreed, ten seconds is plenty on the CI machines."),
    (212, "Tomas Lind", "tomas@kernel.example", "Re: [PATCH 1/3] scheduler: reduce queue lock contention", &[200, 201, 205], 510,
        "Same question for the NUMA case."),
    (213, "Mira Okafor", "mira@kernel.example", "Re: [PATCH 1/3] scheduler: reduce queue lock contention", &[200, 201, 205, 212], 540,
        "The NUMA numbers are in the v2 cover letter."),
];

/// The series in account 1's Inbox, its newest message an hour after
/// `newest`, the demo's newest mail.
pub(super) fn patch_series(newest: i64) -> Vec<Message> {
    let last = SERIES.iter().map(|p| p.5).max().unwrap_or(0);
    let start = newest + 3600 - last * 60;
    let id = |n: u32| format!("<demo-{n}@hylki.local>");
    SERIES
        .iter()
        .map(|&(n, name, addr, subject, answers, minutes, text)| Message {
            id: n,
            account_id: 1,
            folder_id: 1,
            uid: n,
            from_name: name.into(),
            from_addr: addr.into(),
            reply_to: String::new(),
            reply_to_name: String::new(),
            to: "sched@lists.kernel.example".into(),
            cc: String::new(),
            bcc: String::new(),
            subject: subject.into(),
            preview: text.into(),
            body: text.into(),
            date: "Today".into(),
            timestamp: start + minutes * 60,
            unread: minutes >= 300,
            starred: false,
            answered: false,
            forwarded: false,
            keywords: Vec::new(),
            has_attachment: false,
            message_id: id(n),
            references: answers.iter().map(|&a| id(a)).collect::<Vec<_>>().join(" "),
            importance: Default::default(),
            due: 0,
            labels: Vec::new(),
        })
        .collect()
}
