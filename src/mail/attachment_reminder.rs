//! The attachment reminder: a message that says it has something attached
//! but has nothing attached is asked about before it is sent. The words
//! that count are set in Settings → Composing. Pure functions.

/// The words looked for when the user has not changed them, in the
/// languages the app is translated into. Each one matches at the start of
/// a word, so "attach" covers "attached" and "attachment", and "allegat"
/// covers "allegato" and "allegati"; a Chinese or Japanese one matches
/// anywhere.
pub(crate) const DEFAULT_KEYWORDS: &str = "attach, enclos, allegat, allego, anhang, anhäng, \
angehängt, angehangen, angefügt, anbei, beigefügt, beiliegend, beigelegt, in der anlage, \
als anlage, siehe anlage, adjunt, ci-joint, pièce jointe, pièces jointes, bijlage, \
bijgevoegd, anexo, anexa, załącz, csatol, συνημμέν, вложен, прикреп, прилага, \
příloh, příloz, přilož, přiklád, vedhæft, vedlagt, vedlægg, bilag, ekte, ekli, ekinde, \
添付, 別添, 同封, 附件, 附上, 随附";

/// The start of the message's own signature block in the editor's HTML.
const SIGNATURE: &str = "<div class=\"hylki-sig\"";

/// `html` without the signature block and all it holds: a disclaimer such
/// as "this email and any attachments are confidential" is not the user
/// saying that something is attached.
pub(crate) fn without_signature(html: &str) -> String {
    let mut out = html.to_string();
    while let Some(start) = out.find(SIGNATURE) {
        let end = div_end(&out, start);
        out.replace_range(start..end, "");
    }
    out
}

/// The byte just past the `</div>` that closes the `<div` at byte `start`
/// of `html`, counting the divs nested inside it; the end of `html` when
/// it is never closed.
fn div_end(html: &str, start: usize) -> usize {
    let mut depth = 0usize;
    let mut at = start;
    while let Some(found) = html[at..]
        .find("<div")
        .into_iter()
        .chain(html[at..].find("</div"))
        .min()
    {
        let pos = at + found;
        if html[pos..].starts_with("</div") {
            depth = depth.saturating_sub(1);
            at = html[pos..].find('>').map_or(html.len(), |gt| pos + gt + 1);
            if depth == 0 {
                return at;
            }
        } else {
            depth += 1;
            at = pos + "<div".len();
        }
    }
    html.len()
}

/// The words in a comma-separated `list` as they were written, trimmed, the
/// empty ones left out. A Chinese or Japanese comma separates them too.
pub(crate) fn words(list: &str) -> Vec<String> {
    list.split([',', '，', '、'])
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(str::to_string)
        .collect()
}

/// The keywords in a comma-separated `list`, lowercased to be looked for.
pub(crate) fn keywords(list: &str) -> Vec<String> {
    words(list).iter().map(|k| k.to_lowercase()).collect()
}

/// Whether `list` holds the default words and no others, in any order.
pub(crate) fn is_default(list: &str) -> bool {
    let sorted = |list| {
        let mut k = keywords(list);
        k.sort();
        k.dedup();
        k
    };
    sorted(list) == sorted(DEFAULT_KEYWORDS)
}

/// The first word of `text` that one of `keywords` starts, as written in
/// `text` (lowercased), or `None`. Quoted lines (starting with `>`) are the
/// original being answered or forwarded, not what the user wrote, so they
/// are left out.
pub(crate) fn mentioned(text: &str, keywords: &[String]) -> Option<String> {
    if keywords.is_empty() {
        return None;
    }
    text.lines()
        .filter(|line| !line.trim_start().starts_with('>'))
        .find_map(|line| mentioned_in_line(&line.to_lowercase(), keywords))
}

/// The word of `line` (already lowercased) one of `keywords` starts.
fn mentioned_in_line(line: &str, keywords: &[String]) -> Option<String> {
    keywords.iter().find_map(|keyword| {
        line.match_indices(keyword.as_str())
            .find(|(at, _)| unspaced(keyword) || starts_word(line, *at))
            .map(|(at, _)| {
                if unspaced(keyword) {
                    keyword.clone()
                } else {
                    word_at(line, at, keyword.len())
                }
            })
    })
}

/// Whether `keyword` is Chinese or Japanese, written without spaces: where
/// a word starts and ends in the text can't be told.
fn unspaced(keyword: &str) -> bool {
    keyword.starts_with(|c| matches!(c, '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}'))
}

/// Whether byte `at` of `line` is the start of a word.
fn starts_word(line: &str, at: usize) -> bool {
    line[..at]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric())
}

/// The word that starts at byte `at` of `line`: the matched keyword
/// (`len` bytes) and the letters that follow it.
fn word_at(line: &str, at: usize, len: usize) -> String {
    let rest = &line[at + len..];
    let end = rest
        .find(|c: char| !c.is_alphanumeric())
        .unwrap_or(rest.len());
    line[at..at + len + end].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> Vec<String> {
        keywords(DEFAULT_KEYWORDS)
    }

    #[test]
    fn a_keyword_matches_the_start_of_a_word() {
        let k = defaults();
        assert_eq!(
            mentioned("Ti mando in Allegato il preventivo.", &k).as_deref(),
            Some("allegato")
        );
        assert_eq!(
            mentioned("Please find the report attached.", &k).as_deref(),
            Some("attached")
        );
        assert_eq!(
            mentioned("Voir la pièce jointe.", &k).as_deref(),
            Some("pièce jointe")
        );
        assert_eq!(
            mentioned("Im Anhang findest du", &k).as_deref(),
            Some("anhang")
        );
    }

    #[test]
    fn a_keyword_inside_a_word_does_not_match() {
        let k = keywords("attach");
        assert_eq!(mentioned("He reattached nothing.", &k), None);
        assert_eq!(mentioned("Nothing to see here.", &k), None);
    }

    #[test]
    fn quoted_lines_are_left_out() {
        let k = defaults();
        let text =
            "Thanks, got it.\n\nOn Monday, Ada wrote:\n> The file is attached.\n  > > allegato";
        assert_eq!(mentioned(text, &k), None);
    }

    #[test]
    fn a_quoted_original_in_html_is_left_out() {
        let k = defaults();
        let quote = "<p class=\"hylki-quote-attr\">On Monday, Ada wrote:</p>\
            <blockquote><p>The file is attached.</p></blockquote>";
        let text = crate::mail::markdown::html_to_text(&format!("<p>Thanks!</p>{quote}"));
        assert_eq!(mentioned(&text, &k), None);
        let text =
            crate::mail::markdown::html_to_text(&format!("<p>Here it is attached.</p>{quote}"));
        assert_eq!(mentioned(&text, &k).as_deref(), Some("attached"));
    }

    #[test]
    fn the_signature_is_left_out() {
        let k = defaults();
        let sig = "<div class=\"hylki-sig\"><br>-- <br>Ann<div>This email and any \
            attachments are confidential.</div></div>";
        let html = format!("<p>See you on Monday.</p>{sig}<p>P.S. nothing more</p>");
        let text = crate::mail::markdown::html_to_text(&without_signature(&html));
        assert_eq!(mentioned(&text, &k), None);
        assert!(
            text.contains("nothing more"),
            "what follows the signature stays"
        );
        let html = format!("<p>The plan is attached.</p>{sig}");
        let text = crate::mail::markdown::html_to_text(&without_signature(&html));
        assert_eq!(mentioned(&text, &k).as_deref(), Some("attached"));
    }

    #[test]
    fn an_unclosed_signature_runs_to_the_end() {
        assert_eq!(
            without_signature("<p>Hi</p><div class=\"hylki-sig\">attached"),
            "<p>Hi</p>"
        );
    }

    /// "Anlage" alone is also a plant or an investment, so it only counts
    /// in the phrases that mean an attachment.
    #[test]
    fn german_is_in_the_default_list() {
        let k = defaults();
        for (text, word) in [
            ("Anbei die Rechnung.", "anbei"),
            ("Die Anhänge folgen.", "anhänge"),
            ("Ich habe die Datei angehangen.", "angehangen"),
            ("Die Datei ist angefügt.", "angefügt"),
            ("Beiliegend der Vertrag.", "beiliegend"),
            ("In der Anlage der Vertrag.", "in der anlage"),
            ("Den Vertrag sende ich als Anlage.", "als anlage"),
        ] {
            assert_eq!(mentioned(text, &k).as_deref(), Some(word));
        }
        assert_eq!(mentioned("Die Anlage läuft wieder.", &k), None);
    }

    #[test]
    fn russian_is_in_the_default_list() {
        assert_eq!(
            mentioned("Отчёт во вложении.", &defaults()).as_deref(),
            Some("вложении")
        );
    }

    #[test]
    fn czech_danish_and_turkish_are_in_the_default_list() {
        let k = defaults();
        for (text, word) in [
            ("Smlouva je v příloze.", "příloze"),
            ("Přikládám fakturu.", "přikládám"),
            ("Přiložený soubor", "přiložený"),
            ("Se den vedhæftede fil.", "vedhæftede"),
            ("Kontrakten er vedlagt.", "vedlagt"),
            ("Ekteki dosyaya bakın.", "ekteki"),
            ("Sözleşme ektedir.", "ektedir"),
            ("Ekli dosya", "ekli"),
        ] {
            assert_eq!(mentioned(text, &k).as_deref(), Some(word));
        }
    }

    #[test]
    fn chinese_and_japanese_match_inside_a_sentence() {
        let k = defaults();
        for (text, word) in [
            ("请查收附件，谢谢。", "附件"),
            ("现随信附上合同。", "附上"),
            ("資料を添付しますのでご確認ください。", "添付"),
        ] {
            assert_eq!(mentioned(text, &k).as_deref(), Some(word));
        }
        assert_eq!(mentioned("附近的餐厅", &k), None);
    }

    #[test]
    fn no_keywords_finds_nothing() {
        assert_eq!(mentioned("attached", &keywords(" , ,")), None);
        assert_eq!(mentioned("attached", &[]), None);
    }

    #[test]
    fn the_list_is_split_into_words() {
        assert_eq!(words(" Attach ,, Allegat "), vec!["Attach", "Allegat"]);
        assert_eq!(keywords(" Attach ,, Allegat "), vec!["attach", "allegat"]);
        assert_eq!(words("附件，附上、随附"), vec!["附件", "附上", "随附"]);
        assert_eq!(words(DEFAULT_KEYWORDS).join(", "), DEFAULT_KEYWORDS);
    }

    #[test]
    fn the_default_list_is_known_in_any_order() {
        let mut list = words(DEFAULT_KEYWORDS);
        let first = list.remove(0);
        assert!(!is_default(&list.join(", ")));
        list.push(first);
        assert!(is_default(&list.join(", ")));
        list.push("faktura".into());
        assert!(!is_default(&list.join(", ")));
        assert!(!is_default(""));
    }
}
