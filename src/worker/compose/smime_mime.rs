//! S/MIME for an outgoing message (RFC 8551), through gpgsm: the body as one
//! MIME entity, signed into `multipart/signed` (#478), laid out byte for byte
//! as OpenPGP's is, and encrypted into `application/pkcs7-mime` (#847).
//!
//! CMS names every recipient's certificate to all the others, and gpgsm
//! cannot leave that out as gpg can. So whoever is in Bcc gets a message of
//! their own, encrypted to them alone (see [`Copies`]).
//!
//! Unlike OpenPGP mail, an encrypted message keeps its subject readable.
//! Outlook, Apple Mail and Thunderbird all send it that way, and Outlook and
//! Apple Mail would show the placeholder as the subject.

use lettre::message::header::{ContentDisposition, ContentType, HeaderName, HeaderValue};
use lettre::message::{MessageBuilder, SinglePart};
use lettre::{Address, Message as LettreMessage};

use crate::i18n::{i18n, i18n_f};
use crate::mail::smime::{sign_detached, Encryptor, Gpgsm, SignError};
use crate::worker::compose::build::file_body;
use crate::worker::compose::editable::{headers_len, with_bcc};
use crate::worker::compose::pgp_mime::{signed_multipart, split_recipients, PgpEntity};
use crate::worker::smtp::SmtpError;
use crate::worker::{parse_recipients, OutgoingMessage};

/// On a draft of a message to be encrypted with S/MIME, so the composer has
/// that ticked again when it is reopened.
const DRAFT_HEADER: &str = "X-Hylki-Smime";

pub(super) fn draft_header() -> HeaderValue {
    HeaderValue::new(
        HeaderName::new_from_ascii_str(DRAFT_HEADER),
        "encrypt".to_string(),
    )
}

/// Whether a draft was saved with [`draft_header`].
pub(super) fn draft_wants_encryption(raw: &[u8]) -> bool {
    crate::mail::pgp::autocrypt::header_fields(raw)
        .into_iter()
        .any(|(name, value)| {
            name.eq_ignore_ascii_case(DRAFT_HEADER) && value.trim().eq_ignore_ascii_case("encrypt")
        })
}

/// What S/MIME does to one message.
pub(super) struct Smime {
    pub(super) sign: bool,
    pub(super) encrypt: bool,
    draft: bool,
}

impl Smime {
    pub(super) fn of(msg: &OutgoingMessage, from_addr: &str, draft: bool) -> Smime {
        let encrypt = msg.smime_encrypt && !msg.encrypt;
        if draft {
            let seals = encrypt && Encryptor::system().own(from_addr).is_ok();
            if encrypt && !seals {
                tracing::warn!(
                    "no S/MIME certificate of your own for {from_addr}; draft kept unencrypted"
                );
            }
            return Smime {
                sign: false,
                encrypt: seals,
                draft,
            };
        }
        Smime {
            // OpenPGP signs it otherwise, but never around S/MIME.
            sign: msg.smime_sign && !msg.encrypt && (encrypt || !msg.sign),
            encrypt,
            draft,
        }
    }

    /// The message: `entity` signed, then encrypted, as this says, under
    /// the headers of `builder`.
    pub(super) fn finish(
        &self,
        builder: MessageBuilder,
        msg: &OutgoingMessage,
        from_addr: &str,
        entity: PgpEntity,
    ) -> Result<Built, SmtpError> {
        let gpgsm = Gpgsm::system();
        if !self.encrypt {
            let signed = smime_sign(&gpgsm, from_addr, entity)?;
            return Ok(Built::One(builder.singlepart(signed)?));
        }
        let data = if self.sign {
            smime_sign(&gpgsm, from_addr, entity)?.formatted()
        } else {
            entity.formatted()
        };
        // A draft is for its writer alone.
        let (visible, hidden) = match self.draft {
            true => (Vec::new(), Vec::new()),
            false => split_recipients(msg, from_addr),
        };
        let seal = Encryptor::system().seal(from_addr, &[&visible[..], &hidden].concat())?;
        if hidden.is_empty() {
            let part = encrypted_part(seal.encrypt(&visible, &data)?);
            return Ok(Built::One(builder.singlepart(part)?));
        }

        // The same message for each, at the same moment.
        let builder = builder.date_now();
        let from: Address = from_addr.parse()?;
        let to = |rcpts: Vec<Address>, readers: &[String], data: &[u8]| {
            let envelope = lettre::address::Envelope::new(Some(from.clone()), rcpts)?;
            let part = encrypted_part(seal.encrypt(readers, data)?);
            Ok::<_, SmtpError>(builder.clone().envelope(envelope).singlepart(part)?)
        };
        let mut open = Vec::new();
        let mut own = Vec::new();
        for (_, addr) in [&msg.to, &msg.cc, &msg.bcc]
            .into_iter()
            .flat_map(|field| parse_recipients(field))
        {
            let list = match hidden.iter().any(|h| h.eq_ignore_ascii_case(addr.trim())) {
                true => &mut own,
                false => &mut open,
            };
            let addr: Address = addr.trim().parse()?;
            if !list.contains(&addr) {
                list.push(addr);
            }
        }
        let mut bcc = Vec::new();
        for addr in own {
            let reader = addr.to_string();
            bcc.push(to(vec![addr], &[reader], &data)?);
        }
        let main = match open.is_empty() {
            true => bcc.remove(0),
            false => to(open, &visible, &data)?,
        };
        let sent = to(vec![from.clone()], &[], &bcc_inside(&data, &msg.bcc))?.formatted();
        Ok(Built::Copies(Box::new(Copies { main, bcc, sent })))
    }
}

/// A message built to be sent.
pub(in crate::worker) enum Built {
    One(LettreMessage),
    /// Encrypted with S/MIME, with recipients the others are not to know of.
    Copies(Box<Copies>),
}

/// One message as the several that have to be sent (#847).
pub(in crate::worker) struct Copies {
    /// For To and Cc; for the first in Bcc when nobody else is named.
    pub(in crate::worker) main: LettreMessage,
    /// For each of the others in Bcc, encrypted to them alone.
    pub(in crate::worker) bcc: Vec<LettreMessage>,
    /// What is filed in Sent: encrypted to the sender alone, with the Bcc
    /// inside, where nobody else can read it.
    pub(in crate::worker) sent: Vec<u8>,
}

/// `entity` with a `Bcc` among its own headers.
fn bcc_inside(entity: &[u8], bcc: &str) -> Vec<u8> {
    let (headers, rest) = entity.split_at(headers_len(entity));
    [headers, &with_bcc(&[], bcc), rest].concat()
}

fn encrypted_part(der: Vec<u8>) -> SinglePart {
    SinglePart::builder()
        .header(
            ContentType::parse(
                "application/pkcs7-mime; smime-type=enveloped-data; name=\"smime.p7m\"",
            )
            .expect("static content type"),
        )
        .header(ContentDisposition::attachment("smime.p7m"))
        .body(file_body(der))
}

/// `entity` signed with the certificate for the From address. An alias
/// the account's certificate does not name is not signed with it: Outlook
/// and Thunderbird warn when the signer is not the sender, so the sender
/// hears it first, and can send that one unsigned from the Send menu.
pub(super) fn smime_sign(
    gpgsm: &Gpgsm,
    from_addr: &str,
    entity: PgpEntity,
) -> Result<SinglePart, SmtpError> {
    let inner = entity.formatted();
    let (signature, micalg) =
        sign_detached(gpgsm, &inner, from_addr).map_err(|e| refusal(&e, from_addr))?;
    let sig_part = SinglePart::builder()
        .header(
            ContentType::parse("application/pkcs7-signature; name=\"smime.p7s\"")
                .expect("static content type"),
        )
        .header(ContentDisposition::attachment("smime.p7s"))
        .body(signature);
    signed_multipart(
        &inner,
        &sig_part.formatted(),
        "application/pkcs7-signature",
        micalg,
    )
}

/// What the sender reads when gpgsm would not sign.
fn refusal(error: &SignError, address: &str) -> SmtpError {
    let args = [("address", address)];
    match error {
        SignError::NoCertificate => i18n_f(
            "No S/MIME certificate for {address}. Import one with gpgsm, or turn off Sign with S/MIME in the Send menu.",
            &args,
        ),
        SignError::NoPrivateKey => i18n_f(
            "The S/MIME certificate for {address} has no private key. Import the certificate together with its key (a .p12 or .pfx file) with gpgsm, or turn off Sign with S/MIME in the Send menu.",
            &args,
        ),
        SignError::Revoked => i18n_f(
            "The S/MIME certificate for {address} has been revoked.",
            &args,
        ),
        SignError::Expired => i18n_f("The S/MIME certificate for {address} has expired.", &args),
        SignError::NotTrusted => i18n_f(
            "The S/MIME certificate for {address} is not trusted. Add its root certificate to gpgsm’s trustlist.txt.",
            &args,
        ),
        SignError::MissingIssuer => i18n_f(
            "The certificate that issued the S/MIME certificate for {address} is missing. Import your certificate authority’s certificates with gpgsm.",
            &args,
        ),
        SignError::Other(text) if text.is_empty() => i18n("gpgsm did not sign the message."),
        SignError::Other(text) => text.clone(),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    use crate::mail::smime::test_keybox::{keybox, DropKeybox};

    /// The bytes a `multipart/signed` covers and its decoded signature.
    fn split_signed(raw: &str) -> (String, Vec<u8>) {
        let boundary = raw
            .split("boundary=\"")
            .nth(1)
            .and_then(|r| r.split('"').next())
            .expect("a boundary");
        let open = format!("--{boundary}\r\n");
        let mid = format!("\r\n--{boundary}\r\n");
        let start = raw.find(&open).unwrap() + open.len();
        let end = start + raw[start..].find(&mid).unwrap();
        let sig_part = &raw[end + mid.len()..];
        let body = sig_part.split("\r\n\r\n").nth(1).unwrap();
        let b64: String = body
            .split(&format!("--{boundary}--"))
            .next()
            .unwrap()
            .split_whitespace()
            .collect();
        let sig = base64::engine::general_purpose::STANDARD
            .decode(&b64)
            .unwrap_or_else(|e| panic!("base64 signature: {e}\n{raw}"));
        (raw[start..end].to_string(), sig)
    }

    /// Signed through a real gpgsm: the message comes out as S/MIME
    /// multipart/signed whose signature gpgsm verifies over the exact
    /// bytes of the signed part. An alias the certificate does not name
    /// is refused, in words that say what to do. Skipped where gpgsm is
    /// missing.
    #[test]
    fn signs_into_multipart_signed_that_verifies() {
        let home = std::env::temp_dir().join(format!("hylki-gpgsm-{}", std::process::id()));
        let _cleanup = DropKeybox(home.clone());
        let name = "Name-DN: CN=Sender\nName-Email: sender@hylki.invalid";
        let Some(gpgsm) = keybox(&home, name, false) else {
            eprintln!("gpgsm not installed; skipping");
            return;
        };
        let entity = || PgpEntity::Single(SinglePart::plain(String::from("signed body text")));
        let part = smime_sign(&gpgsm, "sender@hylki.invalid", entity()).expect("signed");
        let raw = String::from_utf8(part.formatted()).unwrap();
        assert!(
            raw.contains("protocol=\"application/pkcs7-signature\""),
            "{raw}"
        );
        assert!(raw.contains("micalg=\"sha-256\""), "{raw}");
        assert!(raw.contains("filename=\"smime.p7s\""), "{raw}");
        let (signed, sig) = split_signed(&raw);
        assert!(signed.contains("signed body text"), "{signed}");
        let (sig_path, data_path) = (home.join("sig.p7s"), home.join("data"));
        std::fs::write(&sig_path, sig).unwrap();
        std::fs::write(&data_path, signed).unwrap();
        let out = gpgsm
            .command()
            .arg("--verify")
            .arg(&sig_path)
            .arg(&data_path)
            .output()
            .unwrap();
        let status = String::from_utf8_lossy(&out.stderr);
        assert!(status.contains("[GNUPG:] GOODSIG"), "{status}");

        let err = smime_sign(&gpgsm, "alias@hylki.invalid", entity())
            .expect_err("no certificate names the alias")
            .to_string();
        assert!(
            err.contains("No S/MIME certificate for alias@hylki.invalid"),
            "{err}"
        );
        // Part of the certificate's address is not its address.
        let err = smime_sign(&gpgsm, "ender@hylki.invalid", entity())
            .expect_err("no certificate names the shorter address")
            .to_string();
        assert!(err.contains("No S/MIME certificate"), "{err}");
    }

    /// With keyboxd, gpgsm does not find a certificate by an address that is
    /// only in its subject (#843). With its key gone the sender hears that,
    /// not that there is no certificate (#844).
    #[test]
    fn signs_with_an_address_only_in_the_subject() {
        let home = std::env::temp_dir().join(format!("hylki-gpgsm-dn-{}", std::process::id()));
        let _cleanup = DropKeybox(home.clone());
        let name = "Name-DN: CN=Sender,EMail=sender@hylki.invalid";
        let Some(gpgsm) = keybox(&home, name, true) else {
            eprintln!("gpgsm not installed; skipping");
            return;
        };
        let entity = || PgpEntity::Single(SinglePart::plain(String::from("signed body text")));
        smime_sign(&gpgsm, "Sender@hylki.invalid", entity()).expect("signed");

        std::fs::remove_dir_all(home.join("private-keys-v1.d")).unwrap();
        let err = smime_sign(&gpgsm, "sender@hylki.invalid", entity())
            .expect_err("the key is gone")
            .to_string();
        assert!(err.contains("has no private key"), "{err}");
    }
}
