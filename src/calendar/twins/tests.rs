use super::*;

fn collection(backend: &str, identity: &str, more: &str) -> String {
    format!(
        "[Data Source]\nDisplayName={identity}\nEnabled=true\n\n\
         [Collection]\nBackendName={backend}\nIdentity={identity}\n{more}"
    )
}

fn dav(parent: &str, section: &str, user: &str, host: &str, path: &str) -> String {
    format!(
        "[Data Source]\nDisplayName=x\nEnabled=true\nParent={parent}\n\n\
         [Authentication]\nHost={host}\nUser={user}\n\n\
         [WebDAV Backend]\nResourcePath={path}\n\n[{section}]\nBackendName=caldav\n"
    )
}

const GOOGLE: &str = "apidata.googleusercontent.com";
const FAMILY: &str = "/caldav/v2/fam%40group.calendar.google.com/events/";
const GOA: &str = "\n[GNOME Online Accounts]\nAccountId=account_1\n";

/// Google set up in Online Accounts and in Evolution: Family in both, with
/// a task list, and Work in Evolution's alone.
fn google() -> HashMap<String, String> {
    let ann = "ann@gmail.com";
    let tasks = |parent: &str| {
        format!(
            "[Data Source]\nDisplayName=My Tasks\nParent={parent}\n\n[Authentication]\nUser={ann}\n\n\
             [Resource]\nIdentity=gtasks::MTE3\n\n[Task List]\nBackendName=gtasks\n"
        )
    };
    [
        ("evo", collection("google", ann, "")),
        ("goa", collection("google", ann, GOA)),
        ("goa-family", dav("goa", "Calendar", ann, GOOGLE, FAMILY)),
        (
            "evo-family",
            dav(
                "evo",
                "Calendar",
                "Ann@gmail.com",
                "www.google.com",
                "/calendar/dav/fam@group.calendar.google.com/events",
            ),
        ),
        (
            "evo-work",
            dav("evo", "Calendar", ann, GOOGLE, "/caldav/v2/work%40group.calendar.google.com/events/"),
        ),
        ("goa-tasks", tasks("goa")),
        ("evo-tasks", tasks("evo")),
        (
            "system-calendar",
            "[Data Source]\nDisplayName=Personal\n\n[Calendar]\nBackendName=local\n".into(),
        ),
    ]
    .into_iter()
    .map(|(u, d)| (u.to_string(), d))
    .collect()
}

fn gone(twins: &[Twins], p: &CalendarPrefs) -> Vec<(String, bool)> {
    let mut v: Vec<_> = dropped(twins, &p.duplicates).into_iter().collect();
    v.sort();
    v
}

#[test]
fn an_account_set_up_twice_is_found_and_shown_once() {
    let found = find(&google());
    assert_eq!(found.len(), 1);
    let t = &found[0];
    assert_eq!(t.name, "ann@gmail.com");
    assert_eq!(
        t.accounts,
        [
            ("goa".to_string(), Place::Online),
            ("evo".to_string(), Place::Evolution)
        ]
    );
    let mut p = CalendarPrefs::default();
    assert_eq!(t.answer(&p.duplicates), Answer::Unasked);
    assert!(gone(&found, &p).is_empty(), "nothing goes before the user says so");
    p.choose_one(t, "goa");
    assert_eq!(t.answer(&p.duplicates), Answer::Only("goa"));
    // Work, which only Evolution's has, stays.
    let evo = [("evo-family".to_string(), false), ("evo-tasks".to_string(), true)];
    assert_eq!(gone(&found, &p), evo);
    p.choose(t, None);
    assert_eq!(p.duplicates.len(), 1);
    assert_eq!(t.answer(&p.duplicates), Answer::All);
    assert!(gone(&found, &p).is_empty());
}

#[test]
fn the_copy_kept_stays_in_view_and_takes_over() {
    let found = find(&google());
    let mut p = CalendarPrefs {
        hidden: vec!["goa-family".into()],
        hidden_tasks: vec!["evo-tasks".into(), "goa-tasks".into()],
        default_calendar: "evo-family".into(),
        task_list: "evo-tasks".into(),
        ..Default::default()
    };
    p.choose_one(&found[0], "goa");
    assert!(p.hidden.is_empty(), "one copy was in view");
    assert!(p.hidden_tasks.contains(&"goa-tasks".to_string()), "neither was");
    assert_eq!(p.default_calendar, "goa-family");
    assert_eq!(p.task_list, "goa-tasks");
}

#[test]
fn the_other_copy_is_back_once_the_one_kept_is_gone() {
    let mut registry = google();
    let mut p = CalendarPrefs::default();
    p.choose_one(&find(&registry)[0], "goa");
    // Its Calendar switch off in Online Accounts.
    let off = collection("google", "ann@gmail.com", &format!("CalendarEnabled=false\n{GOA}"));
    registry.insert("goa".into(), off);
    assert!(find(&registry).is_empty());
    // Set up again it is another account, and a new question.
    registry.insert("goa".into(), "[Data Source]\nEnabled=false\n".into());
    registry.insert("new".into(), collection("google", "ann@gmail.com", GOA));
    registry.insert("new-family".into(), dav("new", "Calendar", "ann@gmail.com", GOOGLE, FAMILY));
    let found = find(&registry);
    assert_eq!(found[0].answer(&p.duplicates), Answer::Unasked);
    assert!(gone(&found, &p).is_empty());
}

#[test]
fn a_calendar_two_people_share_is_not_a_copy() {
    let mut registry = google();
    registry.retain(|uid, _| !uid.starts_with("evo"));
    registry.insert("bob".into(), collection("google", "bob@gmail.com", GOA));
    registry.insert("bob-family".into(), dav("bob", "Calendar", "bob@gmail.com", GOOGLE, FAMILY));
    assert!(find(&registry).is_empty());
}

#[test]
fn caldav_accounts_are_told_by_server_path_and_user() {
    let user = "ann@icloud.com";
    let home = "/123/calendars/home/";
    let mut registry: HashMap<String, String> = [
        ("goa", collection("webdav", user, GOA)),
        ("goa-home", dav("goa", "Calendar", user, "p23-caldav.icloud.com", home)),
        ("own", collection("webdav", "ann", "ContactsEnabled=false\n")),
        ("own-home", dav("own", "Calendar", "ann", "caldav.icloud.com", "/123/calendars/home")),
    ]
    .into_iter()
    .map(|(u, d)| (u.to_string(), d))
    .collect();
    let found = find(&registry);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].accounts[1], ("own".to_string(), Place::Hylki));
    // The same path on another server is another calendar.
    registry.insert("own-home".into(), dav("own", "Calendar", "ann", "dav.example.org", home));
    assert!(find(&registry).is_empty());
}

#[test]
fn the_choice_is_kept_in_the_settings_file() {
    let mut p = CalendarPrefs::default();
    p.choose_one(&find(&google())[0], "goa");
    let text = toml::to_string(&p).unwrap();
    assert_eq!(toml::from_str::<CalendarPrefs>(&text).unwrap(), p);
}
