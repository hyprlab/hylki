//! Saving a message's file as it was sent, for an agent to file.

use super::*;

/// Where the sessions here save to.
pub(super) fn folder() -> Option<std::path::PathBuf> {
    Some(std::env::temp_dir().join(format!("hylki-mcp-saves-{}", std::process::id())))
}

/// A message with a PDF on it, under a name that points out of its folder.
fn with_pdf() -> Vec<u8> {
    b"From: a@example.net\r\nSubject: Invoice\r\nMIME-Version: 1.0\r\n\
      Content-Type: multipart/mixed; boundary=\"b\"\r\n\r\n\
      --b\r\nContent-Type: text/plain\r\n\r\nAttached.\r\n\
      --b\r\nContent-Type: application/pdf\r\nContent-Transfer-Encoding: base64\r\n\
      Content-Disposition: attachment; filename=\"../Invoice May.pdf\"\r\n\r\n\
      JVBERi0xLjcKYnl0ZXM=\r\n--b--\r\n"
        .to_vec()
}

#[tokio::test]
async fn a_pdf_is_saved_as_it_was_sent() {
    let caps = [AssistantCap::List, AssistantCap::Attachments];
    let mut s = Session::start(ada_may(&caps), Ok(with_pdf())).await;
    let args = json!({"id":id_of(ADA,"INBOX",5),"index":0});
    let saved = data(&s.call("save_attachment", args).await);
    let path = std::path::PathBuf::from(saved["path"].as_str().unwrap());
    assert!(path.starts_with(folder().unwrap()), "{saved}");
    assert_eq!(path.file_name().unwrap(), "Invoice May.pdf", "{saved}");
    assert_eq!(std::fs::read(&path).unwrap(), b"%PDF-1.7\nbytes");
    assert_eq!(saved["mime_type"], "application/pdf");
    let none = s
        .call(
            "save_attachment",
            json!({"id":id_of(ADA,"INBOX",5),"index":1}),
        )
        .await;
    assert!(refused(&none) && none.to_string().contains("1 file(s)"));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[tokio::test]
async fn saving_a_file_takes_leave_to_read_it() {
    let caps = [AssistantCap::List, AssistantCap::Read];
    let mut s = Session::start(ada_may(&caps), Ok(with_pdf())).await;
    let args = json!({"id":id_of(ADA,"INBOX",5),"index":0});
    let saved = s.call("save_attachment", args).await;
    assert!(
        refused(&saved) && saved.to_string().contains("read attachments"),
        "{saved}"
    );
    assert_eq!(s.saw.lock().unwrap().fetched, 0);
}
