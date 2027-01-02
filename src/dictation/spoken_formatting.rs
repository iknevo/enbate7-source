//! Spoken paired quotes: "quote" … "unquote" (or "end quote") around words
//! become quotation marks (#1167), while Clean up what I say is on. Matching
//! ignores case and accents and needs word boundaries. The commas, periods,
//! and spaces a model puts around the words go with them.

#[derive(Clone, Copy)]
enum Mark {
    Open,
    Close,
}

/// `c` lowercased with Spanish, Italian, and French accents dropped, "’"
/// read as "'", and Russian "ё" and "й" read as "е" and "и", as the phrase
/// lists are written: "Párrafo" reads as "parrafo" and "Новый" as "новыи".
fn fold(c: char) -> char {
    let mut lower = c.to_lowercase();
    let lower = match (lower.next(), lower.next()) {
        (Some(single), None) => single,
        _ => c,
    };
    match lower {
        'á' | 'à' | 'â' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        '’' => '\'',
        'ё' => 'е',
        'й' => 'и',
        other => other,
    }
}

/// Only an explicit, nonempty quote/end-quote pair; other commands stay literal.
pub fn apply_paired_quotes(transcript: &str) -> String {
    let chars: Vec<char> = transcript.chars().collect();
    let mut out = String::with_capacity(transcript.len());
    let mut index = 0;
    // Where the "unquote" closing an open "quote" starts.
    let mut pending_unquote: Option<(usize, usize)> = None;
    while index < chars.len() {
        let word_start = index == 0
            || !(chars[index - 1].is_alphanumeric()
                || matches!(chars[index - 1], '-' | '\'' | '’'));
        if let Some((start, end)) = pending_unquote
            && start == index
        {
            pending_unquote = None;
            // ASR may put the same sentence mark on the content and its
            // closing command. Keep the content's mark inside the quote.
            let end = if chars.get(end).is_some_and(|c| {
                matches!(c, '.' | '?' | '!') && out.trim_end().ends_with(['.', '?', '!'])
            }) {
                end + 1
            } else {
                end
            };
            index = emit(&mut out, Mark::Close, &chars, end);
            continue;
        }
        if word_start
            && pending_unquote.is_none()
            && let Some(end) = word_at(&chars, index, "quote")
            && let Some(close) = unquote_after(&chars, end)
        {
            pending_unquote = Some(close);
            index = emit(&mut out, Mark::Open, &chars, end);
            continue;
        }
        out.push(chars[index]);
        index += 1;
    }
    out
}

/// Where the whole word `word` starting at `start` ends, if it is there.
fn word_at(chars: &[char], start: usize, word: &str) -> Option<usize> {
    let mut position = start;
    for expected in word.chars() {
        match chars.get(position) {
            Some(&c) if fold(c) == expected => position += 1,
            _ => return None,
        }
    }
    chars
        .get(position)
        .is_none_or(|next| !next.is_alphanumeric())
        .then_some(position)
}

/// Where the first whole-word "unquote" after `from` starts, when some words
/// come between: "quote unquote experts" is a figure of speech, not a quote.
fn unquote_after(chars: &[char], from: usize) -> Option<(usize, usize)> {
    let mut words = 0;
    let mut index = from;
    while index < chars.len() {
        if matches!(chars[index], '\n' | '\r') {
            return None;
        }
        if matches!(chars[index], '.' | '?' | '!') {
            let close = skip(chars, index + 1, &[]);
            return (words > 0)
                .then(|| close_at(chars, close).map(|end| (close, end)))
                .flatten();
        }
        if !chars[index].is_alphanumeric() {
            index += 1;
            continue;
        }
        // "the end quote" names a quote; it is not a spoken closing command.
        if word_at(chars, index, "end").is_some()
            && chars[from..index]
                .iter()
                .collect::<String>()
                .split_whitespace()
                .next_back()
                .is_some_and(|word| word.eq_ignore_ascii_case("the"))
        {
            return None;
        }
        let close = close_at(chars, index);
        if let Some(end) = close {
            return (1..=12).contains(&words).then_some((index, end));
        }
        // Nested quote commands make the pairing ambiguous.
        if word_at(chars, index, "quote").is_some() || words == 12 {
            return None;
        }
        words += 1;
        while index < chars.len()
            && (chars[index].is_alphanumeric() || matches!(chars[index], '\'' | '’' | '-'))
        {
            index += 1;
        }
    }
    None
}

fn close_at(chars: &[char], index: usize) -> Option<usize> {
    word_at(chars, index, "unquote").or_else(|| {
        let end = word_at(chars, index, "end")?;
        let quote = skip(chars, end, &[]);
        (quote > end)
            .then(|| word_at(chars, quote, "quote"))
            .flatten()
    })
}

fn is_space(c: char) -> bool {
    c.is_whitespace() && !matches!(c, '\n' | '\r')
}

fn trim_end(out: &mut String, also: &[char]) {
    while let Some(last) = out.chars().next_back() {
        if is_space(last) || also.contains(&last) {
            out.pop();
        } else {
            break;
        }
    }
}

fn skip(chars: &[char], mut index: usize, also: &[char]) -> usize {
    while chars
        .get(index)
        .is_some_and(|&c| is_space(c) || also.contains(&c))
    {
        index += 1;
    }
    index
}

/// Writes `mark` and returns where the text continues.
fn emit(out: &mut String, mark: Mark, chars: &[char], end: usize) -> usize {
    match mark {
        Mark::Open => {
            trim_end(out, &[]);
            if out
                .chars()
                .next_back()
                .is_some_and(|last| !matches!(last, '\n' | '(' | '[' | '"' | '«'))
            {
                out.push(' ');
            }
            out.push('"');
            skip(chars, end, &[',', '.', ':'])
        }
        Mark::Close => {
            trim_end(out, &[',']);
            out.push('"');
            let next = skip(chars, end, &[]);
            if chars.get(next).is_some_and(|c| c.is_alphanumeric()) {
                out.push(' ');
            }
            next
        }
    }
}

#[cfg(test)]
mod tests {
    use super::apply_paired_quotes as apply;

    #[test]
    fn quote_unquote_becomes_quotation_marks() {
        assert_eq!(apply("He said quote hello unquote."), "He said \"hello\".");
        assert_eq!(
            apply("Quote, something, unquote, and more"),
            "\"something\", and more"
        );
        for text in [
            "Can I get a quote for this",
            "quote unquote experts",
            "an unquote alone",
            "quotes and quoted text unquoted",
        ] {
            assert_eq!(apply(text), text);
        }
    }

    #[test]
    fn paired_quotes_are_bounded_and_leave_other_commands_literal() {
        for (raw, want) in [
            ("quote weekly sync unquote", "\"weekly sync\""),
            (
                "They said quote, check the parser. Unquote.",
                "They said \"check the parser.\"",
            ),
            ("quote: Parser ready end quote.", "\"Parser ready\"."),
            ("quote, Parser ready, unquote,", "\"Parser ready\","),
            ("quote Parser ready. end quote.", "\"Parser ready.\""),
            ("quote are you ready? End quote.", "\"are you ready?\""),
            ("quote stop! Unquote.", "\"stop!\""),
            ("Quote weekly sync end quote.", "\"weekly sync\"."),
            ("quote new line period unquote", "\"new line period\""),
            (
                "new line quote hello unquote period",
                "new line \"hello\" period",
            ),
        ] {
            assert_eq!(apply(raw), want);
        }
        for raw in [
            "Give me a quote before the end quote please",
            "self-quote hello unquote",
            "single-quote foo unquote",
            "Send me a quote. Don't unquote that string.",
            "quote hello\nworld unquote",
            "quote hello.\rEnd quote.",
            "quote hello end\rquote",
            "quote hello. A new sentence unquote",
            "quote",
            "quote unquote",
            "quote end quote",
            "new line period",
            "quote one two three four five six seven eight nine ten eleven twelve thirteen unquote",
        ] {
            assert_eq!(apply(raw), raw);
        }
        assert_eq!(
            apply("quote one two three four five six seven eight nine ten eleven twelve unquote"),
            "\"one two three four five six seven eight nine ten eleven twelve\""
        );
    }
}
