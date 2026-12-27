use super::*;

fn account(service: Service, goa_id: &str) -> Account {
    Account {
        uid: "acc".into(),
        goa_id: goa_id.into(),
        service,
        name: "ann@example.org".into(),
        user: "ann".into(),
        url: "https://dav.example.org".into(),
        any_certificate: false,
        enabled: true,
    }
}

fn a_book(url: &str, name: &str) -> Book {
    Book {
        uid: book_uid("acc", url),
        url: url.into(),
        name: name.into(),
        read_only: false,
    }
}

/// The rest of Hylki reads the accounts as it reads Evolution's.
#[test]
fn the_key_files_name_and_group_the_books() {
    use crate::contacts::registry::{book_display_name, keeps_categories};
    let nc = a_book(
        "https://cloud.example.org/remote.php/dav/addressbooks/users/ann/contacts/",
        "Contacts",
    );
    let a = account(Service::WebDav, "account_1");
    let sources = HashMap::from([
        ("acc".to_string(), collection_key_file(&a)),
        (nc.uid.clone(), book_key_file(&a, &nc)),
    ]);
    let data = &sources[&nc.uid];
    assert_eq!(
        book_display_name(data, &sources),
        "CardDAV — ann@example.org · Contacts"
    );
    assert!(keeps_categories(data));
    assert_eq!(
        crate::contacts::contact_sources::group_of(&nc.uid, &sources),
        "acc"
    );
    let g = account(Service::Google, "account_2");
    let b = a_book("https://www.googleapis.com/carddav/v1/x/", "Address Book");
    let sources = HashMap::from([("acc".to_string(), collection_key_file(&g))]);
    assert_eq!(
        book_display_name(&book_key_file(&g, &b), &sources),
        "Google — ann@example.org · Address Book"
    );
    let m = account(Service::Microsoft365, "account_3");
    let data = book_key_file(&m, &a_book("contacts", "Contacts"));
    assert!(data.contains("BackendName=microsoft365") && !data.contains("WebDAV"));
}

#[test]
fn a_book_keeps_its_uid_when_its_server_moves() {
    let uid = |u: &str| book_uid("acc", u);
    assert_eq!(
        uid("https://p42-contacts.icloud.com/1/carddavhome/card/"),
        uid("https://p07-contacts.icloud.com:443/1/carddavhome/card/")
    );
    assert_eq!(uid("https://x.org/a%40b/c/"), uid("https://x.org/a@b/c/"));
    assert_ne!(uid("https://x.org/a/"), uid("https://x.org/b/"));
    assert_ne!(
        uid("https://x.org/a/"),
        book_uid("other", "https://x.org/a/")
    );
    assert_eq!(last_part("https://x.org/ann/My%20Friends/"), "My Friends");
}
