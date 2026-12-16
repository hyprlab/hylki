//! Verification codes: the one-time sign-in code a message delivers, if it
//! delivers one, so a notification and the reader can offer to copy it.
//!
//! The method is that of the Vericode add-on for Thunderbird (MIT licence,
//! by shiquda): every run of four to eight digits, or of letters and digits,
//! is a candidate, and the words right around it decide whether the message
//! is handing it over. A label bound to the value ("verification code:
//! 123456", "123456 ist Ihr Bestätigungscode", "enter the following code:")
//! outranks a number that only sits near the word "code", and an order
//! number, an amount, a postcode, a phone number, a date or a link is ruled
//! out where it stands, not for the whole message, so a code delivered
//! elsewhere in the same mail still wins.
//!
//! Everything runs here, on the text already downloaded; nothing is sent
//! anywhere.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

/// How much of a message is looked at. Codes sit at the top; a newsletter's
/// hundredth paragraph is not worth the time.
const MAX_CHARS: usize = 30_000;

/// How far either side of a candidate its context reaches, in characters.
const WINDOW: usize = 60;

/// How far either side of a candidate its sentence is looked for, in
/// characters: text with no full stop and no line break is one sentence
/// as long as the message.
const CLAUSE: usize = 5 * WINDOW;

/// How strongly the text right around a candidate says it is the code
/// delivered. The order is the ranking: a lower variant wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Binding {
    /// A label right before it: "Your verification code is 123456".
    Label,
    /// A label right after it: "123456 is your verification code".
    Postfix,
    /// An instruction right before it: "Enter the following code: 123456".
    Command,
    /// Alone on its line, under a line that ends in such a label.
    LineAbove,
    /// A word as common as "code:" or "password:" right before it.
    Generic,
    /// Nothing binds it; only verification words somewhere near.
    Unbound,
}

impl Binding {
    /// Whether the message says outright that this is the code.
    fn bound(self) -> bool {
        self <= Binding::LineAbove
    }
}

/// One place in the text that could be the code.
#[derive(Clone, Debug)]
struct Candidate {
    /// The code as it is to be typed: grouped digits ("123 456") joined.
    code: String,
    start: usize,
    end: usize,
    /// Which shape it has, for a tie: six digits are the commonest code.
    priority: u8,
    binding: Binding,
    /// Characters to the nearest verification word.
    distance: usize,
}

/// A pattern compiled on first use. One that does not compile is a bug
/// `every_pattern_compiles` catches.
macro_rules! re {
    ($pattern:expr $(,)?) => {
        LazyLock::new(|| Regex::new($pattern).expect("verification code pattern"))
    };
}

// ---------------------------------------------------------------------------
// Words
// ---------------------------------------------------------------------------

/// Words a message about a verification code uses. Matched anywhere, case
/// aside, so "verif" covers verify, verification, Verifizierung and
/// verificación. Two different ones are needed before a value nothing binds
/// can be the code.
#[rustfmt::skip]
const KEYWORDS: &[&str] = &[
    // English
    "code", "verif", "login", "log-in", "log in", "sign-in", "sign in", "validat",
    "authenticat", "authoriz", "password", "passcode", "one-time", "onetime",
    "one time", "two-factor", "two factor", "multi-factor", "2fa", "otp",
    // German
    "bestätig", "bestaetig", "anmeld", "einmal", "sicherheit", "passwort",
    "kennwort", "authentifizier", "zwei-faktor", "zwei faktor", "zugang",
    // French, Spanish, Italian, Dutch
    "connexion", "mot de passe", "sécurité", "usage unique", "código",
    "contraseña", "acceso", "seguridad", "codice", "accesso", "sicurezza",
    "inlog", "aanmeld", "beveiliging", "wachtwoord",
    // Chinese
    "码", "碼", "验证", "驗證", "校验", "认证", "認證", "登录", "登入", "口令",
    "动态", "動態",
];

static KEYWORD_RE: LazyLock<Regex> = LazyLock::new(|| {
    let mut words: Vec<&str> = KEYWORDS.to_vec();
    // Longest first, so "one-time" is found whole rather than as "one".
    words.sort_by_key(|w| std::cmp::Reverse(w.len()));
    let alternation: Vec<String> = words.iter().map(|w| regex::escape(w)).collect();
    Regex::new(&format!("(?i){}", alternation.join("|"))).expect("keyword pattern")
});

/// "code" after one of these is not a sign-in code: a postcode, a coupon.
static NON_VERIFICATION_CODE_PREFIX: LazyLock<Regex> = re!(
    r"(?i)(?:postal|zip|area|country|promo|promotional|discount|coupon|voucher|qr|bar|barcode|source|referral|invite|gutschein|rabatt|aktions|post|bestell|kunden|einladungs|qr-)[\s-]*$",
);

/// Words a bound label may sit before that are never the code itself.
#[rustfmt::skip]
const NON_CODE_WORDS: &[&str] = &[
    "code", "codes", "passcode", "passcodes", "password", "passwords", "login",
    "token", "tokens", "auth", "verify", "otp", "pin", "pins", "security", "access",
    "secret", "number", "numbers", "your", "yours", "this", "that", "with", "from",
    "have", "will", "been", "only", "also", "please", "enter", "below", "above",
    "click", "here", "team", "support", "service", "account", "email", "http",
    "https", "html", "null", "true", "false", "usdt", "usdc", "lautet", "ihr",
    "ihre", "dein", "deine", "unten", "folgt", "hier", "bitte", "diese", "dieser",
    "einmal", "konto", "hallo", "hello", "dear", "thanks", "danke", "valid",
    "expires", "minutes", "minuten",
];

// ---------------------------------------------------------------------------
// What binds a value to the message as its code
// ---------------------------------------------------------------------------

static LABEL_EN: LazyLock<Regex> = re!(
    r"(?i)\b(?:verification\s+code|security\s+code|authentication\s+code|authorization\s+code|confirmation\s+code|login\s+code|log-in\s+code|sign-in\s+code|sign\s+in\s+code|access\s+code|one[- ]time\s+(?:passcode|password|code|pin)|two[- ]factor\s+(?:code|passcode)|2fa\s+code|mfa\s+code|otp\s+code|otp|passcode)\s*(?:\([A-Za-z0-9]+\))?\s*(?:is|are|as|to\s+use|for\s+login)?\s*[:：=—\-#]?\s*#?\s*$",
);

static LABEL_DE: LazyLock<Regex> = re!(
    r"(?i)(?:(?:bestätigungs|bestaetigungs|sicherheits|verifizierungs|verifikations|anmelde|login|einmal|zugangs|authentifizierungs|authentisierungs|aktivierungs|freischalt|prüf|pruef|zwei-?faktor-?|2fa-?|mfa-?|otp-?)code|einmal(?:passwort|kennwort|-?pin)|code\s+(?:zur|für\s+(?:die|ihre|deine))\s+\w+)\s*(?:\([A-Za-z0-9]+\))?\s*(?:lautet|lauten|ist)?\s*[:：=—\-#]?\s*#?\s*$",
);

static LABEL_ROMANCE: LazyLock<Regex> = re!(
    r"(?i)(?:code\s+(?:de\s+(?:vérification|verification|sécurité|securite|connexion|confirmation|validation)|d['’]acc[èe]s|à\s+usage\s+unique|temporaire)|mot\s+de\s+passe\s+(?:à\s+usage\s+unique|temporaire)|c[óo]digo\s+de\s+(?:verificaci[óo]n|seguridad|acceso|confirmaci[óo]n|inicio\s+de\s+sesi[óo]n|un\s+solo\s+uso)|codice\s+(?:di\s+(?:verifica|sicurezza|accesso|conferma)|monouso|otp)|(?:verificatie|beveiligings|inlog|toegangs|bevestigings)code|eenmalige\s+code)\s*(?:est|es|è|e|is)?\s*[:：=—\-#]?\s*#?\s*$",
);

static LABEL_ZH: LazyLock<Regex> = re!(
    r"(?:验证码|驗證碼|校验码|校驗碼|认证码|認證碼|动态码|動態碼|动态口令|動態口令|动态密码|動態密碼|一次性密码|一次性密碼|一次性验证码|一次性驗證碼|两步验证码|兩步驟驗證碼|双重验证码|雙重驗證碼|登录验证码|登入驗證碼|登录码|登入碼|身份验证码|身分驗證碼|安全验证码|安全驗證碼|授权码|授權碼|安全码|安全碼|确认码|確認碼)(?:\s*(?:登录|登入|验证|驗證|认证|認證)?\s*(?:账号|帳號|帐号|账户|帳戶)?)?\s*(?:为|為|是|:|：|=|-|—|\s)*#?\s*$",
);

static POSTFIX: LazyLock<Regex> = re!(
    r"(?i)^\s*(?:(?:is|was|ist|lautet|est|es|è)\s+|[-–—:]\s*)(?:your|the|ihr|dein|der|ihre|deine|votre|ton|tu|su|il\s+tuo|il\s+suo|uw|je)\s+(?:[^\s.,;:!?]+\s+){0,3}?[^\s.,;:!?]*(?:code|passcode|otp|pin|passwort|kennwort|código|codice|tan)\b",
);

static POSTFIX_ZH: LazyLock<Regex> = re!(
    r"^\s*(?:是|为|為)\s*(?:您|你)?\s*(?:的)?\s*(?:本次)?\s*(?:登录|登入|注册|註冊|安全|身份)?\s*(?:的)?\s*(?:验证码|驗證碼|校验码|动态码|动态口令|動態密碼)",
);

static COMMAND_EN: LazyLock<Regex> = re!(
    r"(?i)\b(?:please\s+)?(?:enter|input|type|use|submit|copy|paste)\s+(?:the\s+|this\s+)?(?:following\s+)?(?:verification\s+|security\s+|authentication\s+|one[- ]time\s+|login\s+|confirmation\s+)?(?:code|passcode|password|otp|pin)(?:\s+below)?(?:\s*[:：=]|\s+is)?\s*$",
);

static COMMAND_DE: LazyLock<Regex> = re!(
    r"(?i)\b(?:gib|gebe|geben\s+sie|nutze|nutzen\s+sie|verwende|verwenden\s+sie|kopiere|kopieren\s+sie)\s+(?:bitte\s+)?(?:(?:den|diesen)\s+)?(?:folgenden\s+)?(?:\S*code|einmalpasswort|pin|tan)\s*(?:ein|an)?\s*[:：]?\s*$",
);

static COMMAND_ZH: LazyLock<Regex> = re!(
    r"(?:请|請)?\s*(?:输入|輸入|使用)\s*(?:以下)?\s*(?:授权|授權|安全|登录|登入)?\s*(?:验证码|驗證碼|动态码|口令|代码|代碼)[：:]?\s*$",
);

/// "Use 482913 to sign in": the instruction before the value, its purpose
/// after it.
static USE_BEFORE: LazyLock<Regex> =
    re!(r"(?i)\b(?:use|enter|type|input|verwenden\s+sie|nutzen\s+sie|verwende|nutze)\s*$");

static USE_AFTER: LazyLock<Regex> = re!(
    r"(?i)^\s*(?:to|for|um|zur|zum)\s+(?:verify|confirm|sign\s*in|sign\s+into|log\s*in|log\s+into|authenticate|complete|continue|finish|reset|access|activate|bestätigen|bestaetigen|anmelden|anmeldung|verifizieren|bestätigung)\b",
);

/// A clause that ends by handing over what follows: "the following code to
/// proceed: 9X3K21", "Ihre TAN für die Anmeldung lautet: 482193".
static CLAUSE_END: LazyLock<Regex> =
    re!(r"(?i)(?:[:：]|\b(?:is|lautet|ist|est|es|è)\s*[:：]?)\s*$");

/// A clause about some other kind of code or number.
static CLAUSE_OTHER: LazyLock<Regex> = re!(
    r"(?i)promo|discount|coupon|voucher|gift|referral|invit|einladung|rabatt|gutschein|aktion|postal|zip|area\s+code|country\s+code|qr|bar\s*code|order|bestell|tracking|sendung|meeting|zoom|booking|reservation|error|fehler|优惠|邀请|订单|会议",
);

/// A line ending in this, then a line with only the code on it.
static LABEL_WORD: LazyLock<Regex> = re!(
    r"(?i)(?:code|passcode|password|passwort|kennwort|otp|código|codice)\b|\b(?:pin|tan)\b|码|碼|口令",
);

static GENERIC: LazyLock<Regex> = re!(
    r"(?i)\b(?:code|password|passcode|token|pin|passwort|kennwort|código|codice|tan)\s*(?:is|are|lautet|ist|est|es|è)?\s*[:：=—\-#]?\s*#?\s*$",
);

static GENERIC_ZH: LazyLock<Regex> =
    re!(r"(?:代码|口令|密码|密碼|码|碼)\s*(?:为|為|是|:|：|=|-|—|\s)*#?\s*$");

// ---------------------------------------------------------------------------
// What rules one occurrence out
// ---------------------------------------------------------------------------

/// A label that says the value is something else: an order, a coupon, a
/// postcode, a meeting.
static NEGATIVE_LABEL_PREFIX: LazyLock<Regex> = re!(
    r"(?i)(?:\b(?:promo(?:tional)?|discount|coupon|voucher|referral|gift\s*card|deal|offer|postal(?:\s*code)?|zip(?:\s*code)?|postcode|area(?:\s*code)?|country(?:\s*code)?|source|barcode|qr(?:\s*code)?|order(?:\s*(?:no\.?|number|id|#|code))?|invoice(?:\s*(?:no\.?|number|id|#))?|tracking(?:\s*(?:no\.?|number|id|#))?|shipment(?:\s*(?:no\.?|number|id|#))?|waybill|flight(?:\s*(?:no\.?|number|#))?|booking(?:\s*(?:ref|code|reference|number|#))?|pnr|reservation(?:\s*(?:code|number|#))?|meeting(?:\s*(?:id|number|code|passcode))?|conference(?:\s*id)?|zoom(?:\s*(?:meeting|id))?|account(?:\s*(?:number|id|#))?|acct|card(?:\s*(?:ending\s*in|number))?|sample(?:\s*code)?|example(?:\s*code)?|test(?:\s*code)?|static\s+password|default\s+password|current\s+password|old\s+password|(?:bestell|auftrags|rechnungs|kunden|sendungs|vertrags|buchungs|vorgangs|mitglieds|ticket|artikel|kontakt)(?:nummer|-?nr\.?)|referenz(?:nummer)?|aktenzeichen|postleitzahl|plz|gutschein(?:code)?|rabatt(?:code)?|aktionscode|konto(?:nummer)?|iban|bic)\s*(?:is|are|was|lautet|ist|:|=|：|—|-|#)*\s*#?\s*$|(?:优惠(?:券|码)?|折扣(?:券|码)?|代金券|礼品卡|邀请(?:码)?|邮编|邮政编码|区号|订单(?:号|编号)?|运单(?:号)?|快递(?:单号)?|物流(?:号)?|包裹(?:号)?|账单(?:号)?|发票(?:号)?|航班(?:号)?|预订(?:号)?|会议(?:号|密码)?|入会(?:密码)?|账号|卡号|尾号|示例|例子|初始密码|临时密码|默认密码|静态密码|旧密码|原密码)\s*(?:为|為|是|:|：|—|-|#)*\s*#?\s*$)",
);

static NEGATIVE_LABEL_SUFFIX: LazyLock<Regex> = re!(
    r"(?i)^\s*(?:off\b|discount|coupon|voucher|redeem|at\s+checkout|einl[öo]sen|einl[öo]st|im\s+warenkorb|an\s+der\s+kasse|rabatt|prozent|percent|points|miles|punkte|meilen|usd|cny|eur|gbp|cad|aud|chf|yen|yuan|rmb|元|折|点|积分|street|st\b|avenue|ave\b|boulevard|blvd\b|road|rd\b|drive|dr\b|lane|ln\b|way|court|ct\b|place|pl\b|highway|hwy\b)",
);

static MONEY_PREFIX: LazyLock<Regex> = re!(
    r"(?i)(?:[$€£¥￥]|US\$|HK\$|NT\$|RMB|EUR|CHF)\s*$|(?:\b(?:price|total|subtotal|amount|paid|payment|fee|balance|tax|charge|refund|cost|billed|due|betrag|summe|gesamt|preis|gebühr|zahlung)\b|(?:金额|总计|合计|应付|实付|扣款|消费|费用|价格))\s*[:：=]?\s*[$€£¥￥]?\s*$",
);

static MONEY_SUFFIX: LazyLock<Regex> = re!(
    r"(?i)^\s*(?:元|块|€|\$|£|(?:usd|eur|gbp|cny|rmb|chf|dollars?|cents?|euro)\b)|^[.,]\d{2}\b",
);

static URL_SPAN: LazyLock<Regex> = re!(r#"https?://[^\s<>"'`]+|www\.[^\s<>"'`]+"#);

static URL_EDGE_PREFIX: LazyLock<Regex> =
    re!(r#"(?i)(?:https?://|www\.|[/?&=@]|href=["']?|src=["']?|action=["']?|url=)$"#);

static URL_EDGE_SUFFIX: LazyLock<Regex> = re!(r"^(?:[/?&=@#]|\.[a-zA-Z][a-zA-Z0-9_-]*)");

static HTML_ATTR_EDGE: LazyLock<Regex> =
    re!(r#"(?i)(?:color|bgcolor|style|class|id|href|src|name|value)=["']?\s*$"#);

static ACCOUNT_CARD_PREFIX: LazyLock<Regex> = re!(
    r"(?i)(?:\b(?:account|card|acct|konto|karte)\s+(?:ending\s+in|number|no\.?|#|endet\s+auf|endend\s+auf)\b|\b(?:ending\s+in|ending\s+with|endet\s+auf|endet\s+mit)\b|\b(?:user(?:\s*id)?|customer(?:\s*id)?|client(?:\s*id)?|member(?:\s*id|ship)?|subscriber(?:\s*id)?|login\s+id|kundennummer|kunden-?nr\.?|benutzer(?:name|-?id)?)\s*[:：=]?\s*#?\s*$|(?:账号|卡号|账户)?(?:尾号|后[四4]位)\s*(?:为|是)?\s*[:：=]?\s*#?\s*$|(?:银行卡号|卡号|账户号)\s*[:：=]?\s*#?\s*$|(?:\*{3,}|[xX•]{3,})\s*$)",
);

static PHONE_LABEL_PREFIX: LazyLock<Regex> = re!(
    r"(?i)(?:\b(?:tel|telephone|phone|call|fax|mobile|cell|hotline|contact|support|helpline|dial|telefon|mobil|handy|anrufen|rufen\s+sie|servicenummer|service-nummer)\b\.?|(?:电话|客服电话|服务热线|联系电话|咨询热线|热线|致电|拨打))\s*(?:(?:uns\s+)?(?:an|at|unter))?\s*[:#-]?\s*(?:\(?\+?\d{2,5}\)?[\s/-]{0,2})?$",
);

static PHONE_NUMBER_PREFIX: LazyLock<Regex> = re!(
    r"(?i)(?:\+\d{1,3}[- ]?(?:\(0\)\s*)?|\(\d{2,5}\)\s*|\b\d{2,5}[-./]\s*|\b(?:1-?800|1-?888|1-?877|1-?866|1-?855|400|800)[- ]?)$",
);

static PHONE_NUMBER_SUFFIX: LazyLock<Regex> = re!(r"^\s*[-./]\s?\d{2,}\b");

static DATE_OR_TIME_BEFORE: LazyLock<Regex> = re!(
    r"(?:\b\d{1,2}[/-]\s*|\b\d{4}[/-]\s*|\b\d{1,2}\.\d{1,2}\.\s*|\b\d{1,4}\s*年\s*|\b\d{1,2}:\s*)$",
);

static DATE_OR_TIME_AFTER: LazyLock<Regex> =
    re!(r"^(?:\s*[/-]\d{1,2}\b|\s*[/-]\d{4}\b|\s*(?:年|月|日)|:\d{2}\b|\s*uhr\b|\s*h\b)");

static YYYYMMDD: LazyLock<Regex> = re!(r"^(?:19|20)\d{2}(?:0[1-9]|1[0-2])(?:0[1-9]|[12]\d|3[01])$");

static SAFETY_WARNING: LazyLock<Regex> = re!(
    r"(?i)(?:\b(?:never\s+share|do\s+not\s+share|will\s+never\s+ask|beware\s+of\s+scam|fraud\s+hotline|report\s+suspicious|niemals\s+weiter|nicht\s+weiter|niemals\s+nach)\b|(?:请勿告知|不要透露|严防诈骗|警惕诈骗|客服不会向您索要))",
);

static SAFETY_CONTACT: LazyLock<Regex> =
    re!(r"(?i)call|contact|hotline|anruf|kontakt|致电|拨打|联系");

// Shapes that look like a code but are an address, a postcode or a year.

static STREET_SUFFIX: LazyLock<Regex> = re!(
    r"(?i)^[ \t]+(?:[A-Za-z0-9.'-]+[ \t]+){1,4}(?:street|st\.?|avenue|ave\.?|boulevard|blvd\.?|road|rd\.?|drive|dr\.?|lane|ln\.?|way|court|ct\.?|place|pl\.?|terrace|ter\.?|parkway|pkwy\.?|highway|hwy\.?|circle|cir\.?|square|sq\.?|loop|alley|broadway)\b",
);

static UNIT_PREFIX: LazyLock<Regex> = re!(
    r"(?i)(?:suite|ste|apt|apartment|unit|room|rm|floor|fl|box|p\.?o\.?\s*box|bldg|building|postfach|zimmer|raum)\.?\s*#?\s*$",
);

/// "Hauptstraße 12": a German address puts the number after the street.
static GERMAN_STREET_PREFIX: LazyLock<Regex> = re!(
    r"(?i)(?:straße|strasse|str\.|weg|allee|platz|gasse|ring|damm|ufer|chaussee|steig|pfad)\s*$",
);

static CHINESE_ROAD_PREFIX: LazyLock<Regex> = re!(r"(?:路|街|道|巷)\s*$");
static CHINESE_ADDR_SUFFIX: LazyLock<Regex> = re!(r"^\s*(?:号楼|号院|弄|号|栋|单元|室)");
static CANADIAN_POSTAL: LazyLock<Regex> = re!(r"^[A-Za-z]\d[A-Za-z][ -]?\d[A-Za-z]\d$");
static US_POSTAL_LABEL_PREFIX: LazyLock<Regex> =
    re!(r"(?i)(?:zip(?:\s*code)?|postal(?:\s*code)?|postcode|plz|postleitzahl)\s*[:#-]?\s*$");
static US_STATE_PREFIX: LazyLock<Regex> = re!(
    r"\b(?:AL|AK|AZ|AR|CA|CO|CT|DE|FL|GA|HI|ID|IL|IN|IA|KS|KY|LA|ME|MD|MA|MI|MN|MS|MO|MT|NE|NV|NH|NJ|NM|NY|NC|ND|OH|OK|OR|PA|RI|SC|SD|TN|TX|UT|VT|VA|WA|WV|WI|WY)\s+$",
);
static ZIP_PLUS_4_SUFFIX: LazyLock<Regex> = re!(r"^\s*-\s*\d{4}\b");
/// "D-10115", "A-1010", "CH-8001".
static COUNTRY_POSTAL_PREFIX: LazyLock<Regex> = re!(r"\b(?:D|DE|A|AT|CH|F|NL|B|L)-$");
/// "10115 Berlin": five digits, then a town's name.
static TOWN_AFTER: LazyLock<Regex> = re!(r"^[ \t]+[A-ZÄÖÜ][a-zäöüß]{2,}");

static COPYRIGHT_PREFIX: LazyLock<Regex> =
    re!(r"(?i)(?:©|&copy;|\(c\)|copyright)\s*(?:\d{4}\s*[-–—]\s*)?$");
static COPYRIGHT_SUFFIX: LazyLock<Regex> = re!(
    r"(?i)^\s*(?:[-–—]\s*\d{4})?\s*(?:all\s+rights\s+reserved|alle\s+rechte\s+vorbehalten|inc\b|llc\b|ltd\b|corp\b|gmbh\b|ag\b)",
);
static DATE_MONTH_PREFIX: LazyLock<Regex> = re!(
    r"(?i)(?:january|february|march|april|may|june|july|august|september|october|november|december|januar|februar|märz|maerz|juni|juli|oktober|dezember|jan|feb|mar|apr|jun|jul|aug|sep|sept|oct|okt|nov|dec|dez)\.?\s+(?:\d{1,2}(?:st|nd|rd|th)?,\s*)?$",
);
static DATE_DAY_MONTH_PREFIX: LazyLock<Regex> = re!(
    r"(?i)\b\d{1,2}\.?\s+(?:january|february|march|april|may|june|july|august|september|october|november|december|januar|februar|märz|maerz|juni|juli|oktober|dezember|jan|feb|mar|apr|jun|jul|aug|sep|sept|oct|okt|nov|dec|dez)[a-z]*\.?,?\s*$",
);

// ---------------------------------------------------------------------------
// Finding the code
// ---------------------------------------------------------------------------

/// The code `subject` and `text` (plain text) deliver, if any.
pub(crate) fn find(subject: &str, text: &str) -> Option<String> {
    let combined = normalize(&format!("{subject}\n{text}"));
    detect(&combined).map(|c| c.code)
}

/// The code a message delivers, with its body as the HTML the reader shows.
pub(crate) fn find_in_html(subject: &str, html: &str) -> Option<String> {
    find(subject, &html_to_text(html))
}

/// The words of an HTML body, a line per block, without what is never read
/// (styles, scripts, the head).
pub(crate) fn html_to_text(html: &str) -> String {
    static HIDDEN: LazyLock<Regex> = re!(
        r"(?is)<style\b.*?</style\s*>|<script\b.*?</script\s*>|<head\b.*?</head\s*>|<title\b.*?</title\s*>",
    );
    static BLOCK: LazyLock<Regex> = re!(
        r"(?i)<(?:br|hr|/?p|/?div|/?tr|/?li|/?h[1-6]|/?table|/?td|/?th|/?blockquote|/?pre|/?section|/?article|/?center)\b[^>]*>",
    );
    let shown = HIDDEN.replace_all(html, " ");
    let lined = BLOCK.replace_all(&shown, "\n");
    crate::mail::preview_text::speaking_text(&lined)
}

/// One space between words, one empty line between paragraphs, nothing
/// invisible, and no more than [`MAX_CHARS`].
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len().min(MAX_CHARS * 2));
    let mut blank = false;
    let mut chars = 0;
    for line in text.lines() {
        let words: String = line
            .chars()
            .map(|c| if c.is_whitespace() { ' ' } else { c })
            .filter(|&c| !crate::mail::preview_text::invisible(c))
            .collect();
        let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            if !blank && !out.is_empty() {
                out.push('\n');
            }
            blank = true;
            continue;
        }
        blank = false;
        // A body with no block element and no line break is one line of
        // any length, and each candidate is weighed against the text
        // around it: the limit holds inside a line too, at a whole word,
        // so that half a number is never taken for a code.
        let room = MAX_CHARS - chars;
        let (line, cut) = match line.char_indices().nth(room) {
            Some((at, _)) => (
                line[..at].rsplit_once(' ').map_or("", |(kept, _)| kept),
                true,
            ),
            None => (line.as_str(), false),
        };
        chars += line.chars().count() + 1;
        out.push_str(line);
        out.push('\n');
        if cut || chars >= MAX_CHARS {
            break;
        }
    }
    out
}

/// A run of ASCII letters and digits, by byte offsets. ASCII bytes never
/// occur inside a multi-byte character, so both ends are char boundaries.
#[derive(Clone, Copy, Debug)]
struct Token {
    start: usize,
    end: usize,
}

fn tokens(text: &str) -> Vec<Token> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphanumeric() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
                i += 1;
            }
            out.push(Token { start, end: i });
        } else {
            i += 1;
        }
    }
    out
}

/// Up to `n` characters before byte `at`.
fn before(text: &str, at: usize, n: usize) -> &str {
    let head = &text[..at];
    let start = head
        .char_indices()
        .rev()
        .nth(n.saturating_sub(1))
        .map_or(0, |(i, _)| i);
    &head[start..]
}

/// Up to `n` characters after byte `at`.
fn after(text: &str, at: usize, n: usize) -> &str {
    let tail = &text[at..];
    let end = tail.char_indices().nth(n).map_or(tail.len(), |(i, _)| i);
    &tail[..end]
}

/// For each byte offset, how many characters come before it.
fn char_offsets(text: &str) -> Vec<usize> {
    let mut out = Vec::with_capacity(text.len() + 1);
    let mut count = 0;
    for &b in text.as_bytes() {
        out.push(count);
        // Every byte but a continuation byte starts a character.
        if b & 0xC0 != 0x80 {
            count += 1;
        }
    }
    out.push(count);
    out
}

/// The priority of a plain shape, `None` when it is not one.
fn shape_priority(s: &str) -> Option<u8> {
    let len = s.len();
    if !(4..=8).contains(&len) {
        return None;
    }
    let digits = s.bytes().all(|b| b.is_ascii_digit());
    if digits {
        return Some(match len {
            6 => 1,
            4 => 2,
            8 => 3,
            5 => 4,
            _ => 5,
        });
    }
    let has_digit = s.bytes().any(|b| b.is_ascii_digit());
    let has_letter = s.bytes().any(|b| b.is_ascii_alphabetic());
    (has_digit && has_letter).then_some(6)
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn detect(text: &str) -> Option<Candidate> {
    let offsets = char_offsets(text);

    // Where the verification words are, and how many different ones.
    let mut keyword_spans: Vec<(usize, usize)> = Vec::new();
    let mut distinct: Vec<String> = Vec::new();
    for m in KEYWORD_RE.find_iter(text) {
        let word = m.as_str().to_lowercase();
        if matches!(word.as_str(), "code" | "码" | "碼")
            && NON_VERIFICATION_CODE_PREFIX.is_match(before(text, m.start(), 20))
        {
            continue;
        }
        keyword_spans.push((offsets[m.start()], offsets[m.end()]));
        if !distinct.contains(&word) {
            distinct.push(word);
        }
    }
    let keywords_enough = distinct.len() >= 2;

    let toks = tokens(text);
    let urls: Vec<(usize, usize)> = URL_SPAN
        .find_iter(text)
        .map(|m| (m.start(), m.end()))
        .collect();
    let mut candidates: Vec<Candidate> = Vec::new();

    for t in &toks {
        let s = &text[t.start..t.end];
        if let Some(priority) = shape_priority(s) {
            candidates.push(Candidate {
                code: s.to_string(),
                start: t.start,
                end: t.end,
                priority,
                binding: Binding::Unbound,
                distance: usize::MAX,
            });
        }
    }

    // Shapes that count only under a label bound to them: grouped digits
    // ("123 456") and capital letters ("ZKFDLE"). Unbound, they are far
    // more often a reference number or a word.
    let mut gated: Vec<Candidate> = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        if let Some(c) = grouped_at(text, &toks, i) {
            gated.push(c);
        }
        let s = &text[t.start..t.end];
        if (4..=8).contains(&s.len())
            && s.bytes().all(|b| b.is_ascii_uppercase())
            && !NON_CODE_WORDS.contains(&s.to_lowercase().as_str())
        {
            gated.push(Candidate {
                code: s.to_string(),
                start: t.start,
                end: t.end,
                priority: 7,
                binding: Binding::Unbound,
                distance: usize::MAX,
            });
        }
    }
    for mut g in gated {
        if let Some(b) = binding(text, g.start, g.end).filter(|b| b.bound()) {
            g.binding = b;
            // A group's own parts ("1234 5678") are not codes of their own.
            if g.code.len() != g.end - g.start {
                candidates.retain(|c| c.end <= g.start || c.start >= g.end);
            }
            candidates.push(g);
        }
    }

    // How each is bound, and how far it is from the nearest verification word.
    let mut kept: HashMap<String, Candidate> = HashMap::new();
    for mut c in candidates {
        let Some(b) = (if c.binding == Binding::Unbound {
            binding(text, c.start, c.end)
        } else {
            Some(c.binding)
        }) else {
            continue;
        };
        c.binding = b;
        let (cs, ce) = (offsets[c.start], offsets[c.end]);
        c.distance = keyword_spans
            .iter()
            .map(|&(ks, ke)| {
                if cs >= ke {
                    cs - ke
                } else {
                    ks.saturating_sub(ce)
                }
            })
            .min()
            .unwrap_or(usize::MAX);
        if contradicted(text, &urls, &c) {
            continue;
        }
        // One value may occur several times (in a link, then in the text):
        // its best occurrence speaks for it.
        let better = kept
            .get(&c.code)
            .is_none_or(|k| (c.binding, c.distance) < (k.binding, k.distance));
        if better {
            kept.insert(c.code.clone(), c);
        }
    }

    let mut valid: Vec<Candidate> = kept
        .into_values()
        .filter(|c| {
            // A message without enough verification words needs a label
            // bound to the value. "Code: 816294" will do for digits, but
            // not for "Code: SOMMER20", which is far more often a coupon.
            let weak_label_will_do = c.binding == Binding::Generic && is_digits(&c.code);
            if !keywords_enough && !c.binding.bound() && !weak_label_will_do {
                return false;
            }
            // Nothing binds it, so only the layout can say it is the code: a
            // code is set apart on a line of its own. Inline, it is a
            // reference, an issue number or a piece of an ID
            // ("GHSA-39c2-6jcg-4cj9") in mail that talks about codes.
            if c.binding == Binding::Unbound && !alone_on_line(text, c.start, c.end) {
                return false;
            }
            // Nothing binds it, and no verification word is near.
            if c.binding >= Binding::Generic && is_digits(&c.code) && c.distance > 100 {
                return false;
            }
            !looks_like_something_else(text, c)
        })
        .collect();

    valid.sort_by(|a, b| {
        (a.binding, a.distance, a.priority, a.start)
            .cmp(&(b.binding, b.distance, b.priority, b.start))
    });
    valid.into_iter().next()
}

/// Whether the value at `start..end` is all its line holds, give or take
/// the punctuation around it. Only a window either side is looked at, so a
/// body that is one long line costs no more than a short one: `normalize`
/// has folded runs of spaces, so a window without a line break that holds
/// more than punctuation means other words share the line.
fn alone_on_line(text: &str, start: usize, end: usize) -> bool {
    let filler = |s: &str| {
        s.chars().all(|c| {
            c.is_whitespace()
                || matches!(
                    c,
                    '.' | ',' | ':' | ';' | '!' | '*' | '"' | '\'' | '“' | '”' | '：'
                )
        })
    };
    let head = before(text, start, WINDOW)
        .rsplit('\n')
        .next()
        .unwrap_or("");
    let tail = after(text, end, WINDOW).split('\n').next().unwrap_or("");
    filler(head) && filler(tail)
}

/// Digits written in groups at token `i`: "123 456", "12-34-56",
/// "1234 5678", "123-4567". A longer chain is a phone or account number.
fn grouped_at(text: &str, toks: &[Token], i: usize) -> Option<Candidate> {
    let sep = |a: &Token, b: &Token| matches!(&text[a.end..b.start], " " | "-");
    let digits = |t: &Token| is_digits(&text[t.start..t.end]);
    let len = |t: &Token| t.end - t.start;
    let first = toks.get(i)?;
    if !digits(first) {
        return None;
    }
    // Not the middle of a chain.
    if i > 0 && digits(&toks[i - 1]) && sep(&toks[i - 1], first) {
        return None;
    }
    let mut group = vec![*first];
    while let Some(next) = toks.get(i + group.len()) {
        let last = group[group.len() - 1];
        if group.len() < 4 && digits(next) && sep(&last, next) {
            group.push(*next);
        } else {
            break;
        }
    }
    let lens: Vec<usize> = group.iter().map(len).collect();
    let priority = match lens.as_slice() {
        [3, 3] | [2, 2, 2] => 1,
        [4, 4] => 3,
        [3, 4] => 5,
        _ => return None,
    };
    let code: String = group.iter().map(|t| &text[t.start..t.end]).collect();
    Some(Candidate {
        code,
        start: first.start,
        end: group[group.len() - 1].end,
        priority,
        binding: Binding::Unbound,
        distance: usize::MAX,
    })
}

/// How the text binds the value at `start..end`; `None` when a label says
/// it is something else.
fn binding(text: &str, start: usize, end: usize) -> Option<Binding> {
    let pre = before(text, start, WINDOW);
    let post = after(text, end, WINDOW);
    if NEGATIVE_LABEL_PREFIX.is_match(pre) || NEGATIVE_LABEL_SUFFIX.is_match(post) {
        return None;
    }
    let label = |s: &str| {
        LABEL_EN.is_match(s)
            || LABEL_DE.is_match(s)
            || LABEL_ROMANCE.is_match(s)
            || LABEL_ZH.is_match(s)
    };
    let command =
        |s: &str| COMMAND_EN.is_match(s) || COMMAND_DE.is_match(s) || COMMAND_ZH.is_match(s);
    if label(pre) {
        return Some(Binding::Label);
    }
    if POSTFIX.is_match(post) || POSTFIX_ZH.is_match(post) {
        return Some(Binding::Postfix);
    }
    if command(pre) || (USE_BEFORE.is_match(pre) && USE_AFTER.is_match(post)) {
        return Some(Binding::Command);
    }
    let clause = pre.rsplit(['.', '!', '?', '\n', '。']).next().unwrap_or("");
    if CLAUSE_END.is_match(clause) && LABEL_WORD.is_match(clause) && !CLAUSE_OTHER.is_match(clause)
    {
        return Some(Binding::Command);
    }
    // A label ending its line, the code alone on the next one (an empty
    // line between them is fine).
    let mut lines = before(text, start, 3 * WINDOW).rsplit('\n');
    if lines
        .next()
        .is_some_and(|own| own.trim().chars().count() <= 4)
    {
        if let Some(prev) = lines.map(str::trim).find(|l| !l.is_empty()) {
            if label(prev)
                || command(prev)
                || (prev.ends_with([':', '：']) && LABEL_WORD.is_match(prev))
            {
                return Some(Binding::LineAbove);
            }
        }
    }
    if GENERIC.is_match(pre) || GENERIC_ZH.is_match(pre) {
        return Some(Binding::Generic);
    }
    Some(Binding::Unbound)
}

/// Whether what stands right around this occurrence makes it an amount, a
/// link, an account, a phone number or a date. A bound label wins over all
/// but the first three.
fn contradicted(text: &str, urls: &[(usize, usize)], c: &Candidate) -> bool {
    let pre = before(text, c.start, WINDOW);
    let post = after(text, c.end, WINDOW);
    if MONEY_SUFFIX.is_match(post) || MONEY_PREFIX.is_match(pre) {
        return true;
    }
    if inside_url(text, urls, c.start, c.end) || HTML_ATTR_EDGE.is_match(pre) {
        return true;
    }
    if c.binding.bound() {
        return false;
    }
    if ACCOUNT_CARD_PREFIX.is_match(pre) {
        return true;
    }
    if PHONE_LABEL_PREFIX.is_match(pre)
        || PHONE_NUMBER_PREFIX.is_match(pre)
        || PHONE_NUMBER_SUFFIX.is_match(post)
    {
        return true;
    }
    if DATE_OR_TIME_BEFORE.is_match(pre) || DATE_OR_TIME_AFTER.is_match(post) {
        return true;
    }
    if YYYYMMDD.is_match(&c.code) {
        return true;
    }
    // Safety boilerplate ("never share this code, call our hotline") drops
    // the unbound numbers in it, never a code delivered above it.
    let clause = clause(text, c.start, c.end);
    SAFETY_WARNING.is_match(clause) && SAFETY_CONTACT.is_match(clause)
}

/// The sentence `start..end` stands in: back to a full stop or a line
/// break and on to the next, [`CLAUSE`] characters either way at most.
fn clause(text: &str, start: usize, end: usize) -> &str {
    let head = before(text, start, CLAUSE);
    let tail = after(text, end, CLAUSE);
    let from = start - head.len() + head.rfind(['.', '\n']).map_or(0, |i| i + 1);
    let to = end + tail.find(['.', '\n']).unwrap_or(tail.len());
    &text[from..to]
}

/// Whether the value is part of a link: inside one of `urls` (the links'
/// byte spans), or right against a slash, a query or an extension.
fn inside_url(text: &str, urls: &[(usize, usize)], start: usize, end: usize) -> bool {
    if urls.iter().any(|&(s, e)| start >= s && end <= e) {
        return true;
    }
    URL_EDGE_PREFIX.is_match(before(text, start, WINDOW))
        || URL_EDGE_SUFFIX.is_match(after(text, end, WINDOW))
}

/// Shapes that look like a code here but are an address, a postcode, a
/// year or a phone number. A label right before the value overrides them:
/// "Your verification code is A1B2C3" is not a Canadian postcode.
fn looks_like_something_else(text: &str, c: &Candidate) -> bool {
    if c.binding == Binding::Label {
        return false;
    }
    let pre = before(text, c.start, WINDOW);
    let post = after(text, c.end, 80);
    let s = c.code.as_str();
    let numeric = is_digits(s);

    if numeric {
        if STREET_SUFFIX.is_match(post) || UNIT_PREFIX.is_match(pre) {
            return true;
        }
        if GERMAN_STREET_PREFIX.is_match(pre) {
            return true;
        }
        if CHINESE_ROAD_PREFIX.is_match(pre) && CHINESE_ADDR_SUFFIX.is_match(post) {
            return true;
        }
    }

    if CANADIAN_POSTAL.is_match(s) {
        return true;
    }
    let postcode_shape = numeric && matches!(s.len(), 4 | 5);
    if postcode_shape
        && (US_POSTAL_LABEL_PREFIX.is_match(pre) || COUNTRY_POSTAL_PREFIX.is_match(pre))
    {
        return true;
    }
    if numeric
        && s.len() == 5
        && (US_STATE_PREFIX.is_match(pre)
            || ZIP_PLUS_4_SUFFIX.is_match(post)
            || (c.binding == Binding::Unbound && TOWN_AFTER.is_match(post)))
    {
        return true;
    }

    if s.len() == 4 && numeric {
        if let Ok(year) = s.parse::<u32>() {
            if (1900..=2099).contains(&year)
                && (COPYRIGHT_PREFIX.is_match(pre)
                    || COPYRIGHT_SUFFIX.is_match(post)
                    || DATE_MONTH_PREFIX.is_match(pre)
                    || DATE_DAY_MONTH_PREFIX.is_match(pre)
                    || DATE_OR_TIME_BEFORE.is_match(pre)
                    || DATE_OR_TIME_AFTER.is_match(post))
            {
                return true;
            }
        }
    }

    if PHONE_LABEL_PREFIX.is_match(pre)
        || PHONE_NUMBER_PREFIX.is_match(pre)
        || PHONE_NUMBER_SUFFIX.is_match(post)
    {
        return true;
    }

    let mixed = !numeric && s.bytes().any(|b| b.is_ascii_digit());
    if mixed {
        // A colour (#00c1d5), a path or a query string.
        if pre.ends_with('#') {
            return true;
        }
        // Letters and digits only count close to a verification word.
        if c.distance > 150 {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// The setting
// ---------------------------------------------------------------------------

thread_local! {
    /// Settings → General → Verification Codes, as the app last handed it
    /// over: the notification and the reader both ask here.
    static SETTINGS: RefCell<crate::config::VerificationCodes> =
        RefCell::new(crate::config::VerificationCodes::default());
}

/// Hand the detection the setting (at start and whenever it changes).
pub(crate) fn set_settings(settings: &crate::config::VerificationCodes) {
    SETTINGS.with(|s| *s.borrow_mut() = settings.clone());
}

/// Whether codes are looked for in mail from `from_addr` at all.
pub(crate) fn wanted_from(from_addr: &str) -> bool {
    SETTINGS.with(|s| {
        let s = s.borrow();
        s.enabled && !s.ignores(from_addr)
    })
}

/// The code in a message from `from_addr`, when the setting asks for one:
/// `text` is the list preview (plain) or, with `html`, the body.
pub(crate) fn for_message(
    from_addr: &str,
    subject: &str,
    text: &str,
    html: bool,
) -> Option<String> {
    if !wanted_from(from_addr) {
        return None;
    }
    if html {
        find_in_html(subject, text)
    } else {
        find(subject, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn code(text: &str) -> Option<String> {
        find("", text)
    }

    fn bound(text: &str) -> Option<Binding> {
        detect(&normalize(text)).map(|c| c.binding)
    }

    #[test]
    fn every_pattern_compiles() {
        for r in [
            &*KEYWORD_RE,
            &*NON_VERIFICATION_CODE_PREFIX,
            &*LABEL_EN,
            &*LABEL_DE,
            &*LABEL_ROMANCE,
            &*LABEL_ZH,
            &*POSTFIX,
            &*POSTFIX_ZH,
            &*COMMAND_EN,
            &*COMMAND_DE,
            &*COMMAND_ZH,
            &*USE_BEFORE,
            &*USE_AFTER,
            &*CLAUSE_END,
            &*CLAUSE_OTHER,
            &*LABEL_WORD,
            &*GENERIC,
            &*GENERIC_ZH,
            &*NEGATIVE_LABEL_PREFIX,
            &*NEGATIVE_LABEL_SUFFIX,
            &*MONEY_PREFIX,
            &*MONEY_SUFFIX,
            &*URL_SPAN,
            &*URL_EDGE_PREFIX,
            &*URL_EDGE_SUFFIX,
            &*HTML_ATTR_EDGE,
            &*ACCOUNT_CARD_PREFIX,
            &*PHONE_LABEL_PREFIX,
            &*PHONE_NUMBER_PREFIX,
            &*PHONE_NUMBER_SUFFIX,
            &*DATE_OR_TIME_BEFORE,
            &*DATE_OR_TIME_AFTER,
            &*YYYYMMDD,
            &*SAFETY_WARNING,
            &*SAFETY_CONTACT,
            &*STREET_SUFFIX,
            &*UNIT_PREFIX,
            &*GERMAN_STREET_PREFIX,
            &*CHINESE_ROAD_PREFIX,
            &*CHINESE_ADDR_SUFFIX,
            &*CANADIAN_POSTAL,
            &*US_POSTAL_LABEL_PREFIX,
            &*US_STATE_PREFIX,
            &*ZIP_PLUS_4_SUFFIX,
            &*COUNTRY_POSTAL_PREFIX,
            &*TOWN_AFTER,
            &*COPYRIGHT_PREFIX,
            &*COPYRIGHT_SUFFIX,
            &*DATE_MONTH_PREFIX,
            &*DATE_DAY_MONTH_PREFIX,
        ] {
            let _ = r.is_match("");
        }
    }

    #[test]
    fn plain_numeric_codes() {
        assert_eq!(
            code("Your verification code is 849201. Please enter it to login.").as_deref(),
            Some("849201")
        );
        assert_eq!(
            code("Your login verification code is 5821.").as_deref(),
            Some("5821")
        );
        assert_eq!(
            code("Two-factor authentication code: 91827364").as_deref(),
            Some("91827364")
        );
        // A code that looks like a year is still a code under its label.
        assert_eq!(
            code("Your verification code is 2026. Do not share this login code.").as_deref(),
            Some("2026")
        );
    }

    #[test]
    fn letters_and_digits() {
        assert_eq!(
            code("Please enter the following code to proceed: 9X3K21. Verification required.")
                .as_deref(),
            Some("9X3K21")
        );
        assert_eq!(
            code("Your authentication code is 4a9b2k.").as_deref(),
            Some("4a9b2k")
        );
        assert_eq!(
            code("Your verification code is A1B2C3.").as_deref(),
            Some("A1B2C3")
        );
        assert_eq!(
            code("Your verification code: #3CWTRQ").as_deref(),
            Some("3CWTRQ")
        );
    }

    #[test]
    fn code_on_a_line_of_its_own() {
        let body = "Hi John,\nPlease enter the following code to proceed with accessing the credit card portal.\n3CWTRQ\nThe Brim Team\nBrim Financial Inc.\n4101 Yonge Street, Suite 506 Toronto, Ontario M2P 1N6";
        assert_eq!(find("Verification code", body).as_deref(), Some("3CWTRQ"));

        let body = "Thank you for using JAPAN eVISA.\n\nThis is to inform you that a one-time password for authentication has been issued.\nPlease enter the one-time password below to log-in to JAPAN eVISA.\n\n074037\n\nThe One-time password will expire in 15 minutes for security reasons.";
        assert_eq!(
            find(
                "JAPAN eVISA [Notification of multi-factor authentication One-time password]",
                body
            )
            .as_deref(),
            Some("074037")
        );

        assert_eq!(
            bound("Use this code to sign in:\n\n482913\n\nIt expires soon."),
            Some(Binding::LineAbove)
        );
    }

    #[test]
    fn addresses_are_not_codes() {
        assert_eq!(code("Verification of your account. Office address: 4101 Yonge Street, Toronto. Please login."), None);
        assert_eq!(
            code("Verification notice for your login. Location: Suite 1506, Market Plaza."),
            None
        );
        assert_eq!(
            code("Your verification code is 654321. Our office is located at 1234 Main Street.")
                .as_deref(),
            Some("654321")
        );
        assert_eq!(
            code("Your verification code: 123456\n1 Main Street").as_deref(),
            Some("123456")
        );
    }

    #[test]
    fn postcodes_are_not_codes() {
        assert_eq!(
            code("Verification notice for login. Postal code: M2P 1N6."),
            None
        );
        assert_eq!(
            code("Account login verification. Beverly Hills, CA 90210."),
            None
        );
        assert_eq!(code("Login verification details. Zip code: 90210."), None);
        assert_eq!(
            code("Your verification code is 192837. Billing zip code: 90210.").as_deref(),
            Some("192837")
        );
        assert_eq!(code("Your postal code is 90210. Thank you."), None);
    }

    #[test]
    fn years_are_not_codes_in_dates() {
        assert_eq!(
            code("Please verify your login. Copyright © 2025 Brim Financial Inc."),
            None
        );
        assert_eq!(
            code("Verification notice for your login on August 18, 2025."),
            None
        );
        assert_eq!(code("Verification notice. Login at 2025-08-18."), None);
        assert_eq!(
            code("Your login verification code is 987654. © 2025 Example Corp.").as_deref(),
            Some("987654")
        );
    }

    #[test]
    fn phone_numbers_are_not_codes() {
        assert_eq!(
            code("Customer login verification. Call our hotline at 1-800-555-0199."),
            None
        );
        assert_eq!(
            code("Your verification code is 384920. Support: 1-800-123-4567.").as_deref(),
            Some("384920")
        );
    }

    #[test]
    fn other_kinds_of_code_are_not_sign_in_codes() {
        assert_eq!(code("Use promo code 50OFF for your discount."), None);
        assert_eq!(code("Your login code was requested. Order 123456 shipped today.\nYour verification code is 908172.").as_deref(), Some("908172"));
        assert_eq!(
            code("Your verification code is 908172. Order number: 771234.").as_deref(),
            Some("908172")
        );
        assert_eq!(
            code("Login verification notice. Order number: 771234."),
            None
        );
        assert_eq!(code("Order 123456"), None);
    }

    #[test]
    fn binding_ranks() {
        assert_eq!(
            bound("Your verification code is 908172."),
            Some(Binding::Label)
        );
        assert_eq!(
            bound("Login verification. 908172 is your verification code."),
            Some(Binding::Postfix)
        );
        assert_eq!(
            bound("Verification login notice.\n\n908172\n\nIt expires soon."),
            Some(Binding::Unbound)
        );
        assert_eq!(bound("Verification login notice. Reference 908172."), None);
        assert_eq!(
            bound("Use 482913 to sign in to your account."),
            Some(Binding::Command)
        );
        assert_eq!(
            bound("G-482913 is your Google verification code."),
            Some(Binding::Postfix)
        );
    }

    #[test]
    fn a_code_also_in_a_link_is_found_in_the_text() {
        assert_eq!(
            code("Login verification code: 908172. Confirm at https://example.invalid/verify?token=908172").as_deref(),
            Some("908172")
        );
        assert_eq!(code("登入驗證通知 authenticator migration https://example.invalid/p?utm=mail-20240512&id=12"), None);
    }

    #[test]
    fn grouped_digits_need_a_label() {
        assert_eq!(
            code("Your verification code is 908-172.").as_deref(),
            Some("908172")
        );
        assert_eq!(
            code("Your verification code is 908 172.").as_deref(),
            Some("908172")
        );
        assert_eq!(
            code("Ihr Bestätigungscode lautet: 1234 5678").as_deref(),
            Some("12345678")
        );
        assert_eq!(
            code("Verification login notice. Invoice 908-172 attached."),
            None
        );
    }

    #[test]
    fn capital_letters_need_a_label() {
        assert_eq!(
            code("Your verification code is ZKFDLE.").as_deref(),
            Some("ZKFDLE")
        );
        assert_eq!(
            code("Verification login notice. YOUR account is ready."),
            None
        );
        assert_eq!(
            code("Your verification code is 908172. Thank you.").as_deref(),
            Some("908172")
        );
    }

    #[test]
    fn a_safety_note_keeps_the_code_above_it() {
        let text = "Your verification code is 908172.\n\nNever share this code. If you did not request it, contact support.";
        assert_eq!(code(text).as_deref(), Some("908172"));
    }

    #[test]
    fn chinese() {
        assert_eq!(code("您的登入驗證碼為：723951").as_deref(), Some("723951"));
        assert_eq!(code("請輸入以下驗證碼：554812").as_deref(), Some("554812"));
        assert_eq!(
            code("您的验证码是 384756，5分钟内有效。").as_deref(),
            Some("384756")
        );
    }

    #[test]
    fn german() {
        assert_eq!(
            code("Ihr Bestätigungscode lautet: 482913").as_deref(),
            Some("482913")
        );
        assert_eq!(
            code("Dein Anmeldecode: 123456. Er ist 10 Minuten gültig.").as_deref(),
            Some("123456")
        );
        assert_eq!(
            find("Anmeldung bestätigen", "Geben Sie folgenden Code ein: 7391").as_deref(),
            Some("7391")
        );
        assert_eq!(
            code("482913 ist Ihr Sicherheitscode für die Anmeldung.").as_deref(),
            Some("482913")
        );
        assert_eq!(
            code("Ihr Einmalpasswort: 55 12 98").as_deref(),
            Some("551298")
        );
        assert_eq!(
            code("Ihr Bestätigungscode lautet 482913.\n\nMusterfirma GmbH, Hauptstraße 5, 10115 Berlin\nTelefon: 030 1234567").as_deref(),
            Some("482913")
        );
    }

    #[test]
    fn german_mail_without_a_code() {
        assert_eq!(
            code("Ihre Bestellnummer: 123456. Vielen Dank, wir bestätigen den Eingang."),
            None
        );
        assert_eq!(
            code("Sichern Sie sich 20 % Rabatt mit dem Gutscheincode SOMMER25 bis 31.08.2025."),
            None
        );
        assert_eq!(code("Anmeldung zum Newsletter bestätigt. Musterweg 12, D-10115 Berlin. Sicherheit geht vor."), None);
        assert_eq!(code("Neue Anmeldung bei Ihrem Konto am 18.08.2025 um 14:32 Uhr. Rufen Sie uns an: 0800 1234567."), None);
        assert_eq!(code("Rechnungsbetrag: 1234,56 € – Ihre Zugangsdaten bleiben gleich, Passwort unverändert."), None);
    }

    #[test]
    fn other_languages() {
        assert_eq!(
            code("Votre code de vérification est : 739201").as_deref(),
            Some("739201")
        );
        assert_eq!(
            code("Tu código de verificación es 739201").as_deref(),
            Some("739201")
        );
        assert_eq!(
            code("Il tuo codice di verifica è 739201").as_deref(),
            Some("739201")
        );
        assert_eq!(
            code("Je verificatiecode is 739201").as_deref(),
            Some("739201")
        );
    }

    #[test]
    fn the_subject_alone_can_carry_it() {
        assert_eq!(
            find("Ihr Anmeldecode: 552901", "").as_deref(),
            Some("552901")
        );
        assert_eq!(
            find("552901 is your Example sign-in code", "Hello").as_deref(),
            Some("552901")
        );
    }

    #[test]
    fn html_bodies() {
        let html = "<html><head><style>.c{color:#123456}</style></head><body>\
                    <table><tr><td>Your verification code</td></tr>\
                    <tr><td style=\"font-size:32px\"><b>918273</b></td></tr></table>\
                    <p>&copy; 2025 Example Inc.</p></body></html>";
        assert_eq!(
            find_in_html("Sign in to Example", html).as_deref(),
            Some("918273")
        );
    }

    #[test]
    fn mail_as_services_send_it() {
        assert_eq!(
            find(
                "Your Apple Account Code",
                "Your Apple Account code is: 816294. Don't share it with anyone."
            )
            .as_deref(),
            Some("816294")
        );
        assert_eq!(
            find(
                "Microsoft-Kontosicherheitscode",
                "Microsoft-Konto\nSicherheitscode\nVerwenden Sie den folgenden Sicherheitscode für das Microsoft-Konto to*****@example.org.\nSicherheitscode: 8297\nWenn Sie diesen Code nicht angefordert haben, können Sie diese E-Mail ignorieren."
            )
            .as_deref(),
            Some("8297")
        );
        assert_eq!(
            find(
                "Ihr Sicherheitscode",
                "Hallo,\nIhr Sicherheitscode lautet 723 116. Der Code ist 10 Minuten gültig. Geben Sie diesen Code niemals weiter.\nExample S.à r.l., 22-24 Boulevard Royal, L-2449 Luxembourg"
            )
            .as_deref(),
            Some("723116")
        );
        assert_eq!(
            find(
                "Steam Guard: Neues Gerät",
                "Hallo,\nHier ist der Steam Guard-Code, den Sie zur Anmeldung bei Konto example benötigen:\n\nF7K2D\n\nDiese E-Mail wurde generiert, weil eine Anmeldung versucht wurde."
            )
            .as_deref(),
            Some("F7K2D")
        );
        assert_eq!(
            find("Ihr Login", "Sehr geehrter Kunde,\nIhre TAN für die Anmeldung lautet: 482193\nGültig bis 14:35 Uhr.").as_deref(),
            Some("482193")
        );
    }

    #[test]
    fn newsletters_and_shipping_mail_have_no_code() {
        assert_eq!(
            find(
                "Newsletter November",
                "Die besten Angebote im November! Code SAVE2026 einlösen. Anmelden und sparen. Unser Passwort-Manager ist sicher. Mehr unter www.example.com/2026/11"
            ),
            None
        );
        assert_eq!(
            find(
                "Ihre Bestellung #302-4711-9921 wurde versandt",
                "Hallo,\ndeine Bestellung wurde versandt. Sendungsnummer: 00340434161234567890. Voraussichtliche Zustellung: 28.11.2026.\nRechnungsbetrag 49,99 €\nKundenservice: 0800 1234567"
            ),
            None
        );
        assert_eq!(
            find(
                "Bestätigen Sie Ihre E-Mail-Adresse",
                "Bitte bestätigen Sie Ihre E-Mail-Adresse über den folgenden Link: https://example.de/confirm?token=839201\nExample GmbH, Musterstraße 12, 80331 München, Tel. +49 89 123456"
            ),
            None
        );
    }

    #[test]
    fn mail_about_verification_codes_has_no_code() {
        // An advisory whose title talks about verification codes: the
        // pieces of its ID are not one.
        assert_eq!(
            find(
                "[hyprlab/hylki] Verification code search is quadratic on one-line HTML bodies and blocks the UI thread (GHSA-39c2-6jcg-4cj9)",
                "James Reilly reported a vulnerability.\nVerification code search is quadratic on one-line HTML bodies and blocks the UI thread\nhttps://github.com/hyprlab/hylki/security/advisories/GHSA-39c2-6jcg-4cj9\nYou are receiving this because you are a maintainer."
            ),
            None
        );
        assert_eq!(
            find(
                "Re: [hyprlab/hylki] Login verification code not copied (#1234)",
                "The sign-in code from my bank is not offered for copying since 2.2.0, see commit b3faa347.\nReply to this email directly or view it on GitHub."
            ),
            None
        );
        assert_eq!(
            code("Verification login notice. Use promo code at checkout: SAVE2026"),
            None
        );
    }

    #[test]
    fn a_code_used_for_something() {
        assert_eq!(
            find(
                "Sign in to Example",
                "Hi,\nUse 482913 to sign in. It expires in 10 minutes."
            )
            .as_deref(),
            Some("482913")
        );
    }

    #[test]
    fn ordinary_mail_has_no_code() {
        assert_eq!(
            code("Hi, the meeting moved to room 4012 on Tuesday. See you there."),
            None
        );
        assert_eq!(
            code("Your order 4711 has shipped and arrives on 12/04."),
            None
        );
        assert_eq!(code(""), None);
    }

    #[test]
    fn a_body_of_one_line_is_looked_at_up_to_the_limit() {
        // No block element and no line break: the body is one line.
        let line = normalize(&"a1b2 ".repeat(MAX_CHARS));
        assert!(line.chars().count() <= MAX_CHARS + 1, "{}", line.len());
        let filler = "lorem ".repeat(MAX_CHARS / 6 + 1);
        assert_eq!(
            code(&format!("Your verification code is 483920 {filler}")).as_deref(),
            Some("483920")
        );
        assert_eq!(
            code(&format!("{filler} your verification code is 483920")),
            None
        );
    }

    #[test]
    fn the_limit_falls_on_a_whole_word() {
        // The limit lands after "4839": half a number is not the code.
        let label = "Your verification code is ";
        let pad = "x".repeat(MAX_CHARS - label.len() - 5);
        assert_eq!(code(&format!("{pad} {label}48392017")), None);
    }

    #[test]
    fn a_sentence_reaches_no_further_than_its_limit() {
        assert_eq!(
            clause("One. Two 123456 three. Four", 9, 15),
            " Two 123456 three"
        );
        let text = format!("{}123456{}", "é ".repeat(1000), " é".repeat(1000));
        let at = text.find("123456").unwrap_or_default();
        assert_eq!(clause(&text, at, at + 6).chars().count(), 2 * CLAUSE + 6);
    }

    #[test]
    fn a_long_line_does_not_hold_the_reader_up() {
        // Text with no full stop and no line break was read through again
        // for every candidate, verification word and link in it: at this
        // size, minutes. The limit is far above what a slow machine needs.
        for unit in ["é a1b2 ", "http://a 1234 ", "otp 1234 "] {
            let body = unit.repeat(150_000 / unit.len());
            let started = std::time::Instant::now();
            let _ = find_in_html("", &body);
            let took = started.elapsed();
            assert!(took.as_secs() < 30, "{unit:?}: {took:?}");
        }
    }
}
