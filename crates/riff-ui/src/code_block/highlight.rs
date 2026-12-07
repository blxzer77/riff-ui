//! Zero-dependency syntax colorizer matching riff-uiux's built-in `code-block.tsx`
//! rules for TypeScript/JavaScript, JSON, Bash, and Python.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TokenKind {
    Com,
    Str,
    Kw,
    Num,
    Lit,
    Fn,
    Key,
    Var,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lang {
    Js,
    Json,
    Bash,
    Python,
}

pub(crate) fn resolve_lang(language: Option<&str>) -> Option<Lang> {
    match language?.to_ascii_lowercase().as_str() {
        "ts" | "tsx" | "typescript" | "js" | "jsx" | "javascript" | "mjs" | "cjs" => Some(Lang::Js),
        "json" | "jsonc" => Some(Lang::Json),
        "bash" | "sh" | "shell" | "zsh" | "console" => Some(Lang::Bash),
        "python" | "py" => Some(Lang::Python),
        _ => None,
    }
}

pub(crate) fn language_name(language: Option<&str>) -> Option<String> {
    let raw = language?;
    if raw.is_empty() {
        return None;
    }
    let mapped = match raw.to_ascii_lowercase().as_str() {
        "ts" | "typescript" => "TypeScript",
        "tsx" => "TSX",
        "js" | "javascript" | "mjs" | "cjs" => "JavaScript",
        "jsx" => "JSX",
        "json" | "jsonc" => "JSON",
        "bash" => "Bash",
        "sh" | "shell" => "Shell",
        "zsh" => "Zsh",
        "console" => "Terminal",
        "python" | "py" => "Python",
        _ => return Some(raw.to_owned()),
    };
    Some(mapped.to_owned())
}

/// Normalizes CRLF/CR to LF and strips a single trailing newline (matching `code-block.tsx`).
pub(crate) fn normalize_source(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' {
            out.push('\n');
            i += 1;
            if i < bytes.len() && bytes[i] == b'\n' {
                i += 1;
            }
        } else {
            let ch = source[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    if out.ends_with('\n') {
        out.pop();
    }
    out
}

pub(crate) fn tokenize(text: &str, lang: Option<Lang>) -> Vec<(Option<TokenKind>, String)> {
    let Some(lang) = lang else {
        return vec![(None, text.to_owned())];
    };
    if text.is_empty() {
        return vec![(None, String::new())];
    }
    match lang {
        Lang::Js => tokenize_js(text),
        Lang::Json => tokenize_json(text),
        Lang::Bash => tokenize_bash(text),
        Lang::Python => tokenize_python(text),
    }
}

/// Splits tokens across `\n` boundaries so multiline comments and strings retain
/// their highlight kind on every line, and expands `\t` to 2 spaces (`tab-size: 2`).
pub(crate) fn to_lines(
    tokens: Vec<(Option<TokenKind>, String)>,
) -> Vec<Vec<(Option<TokenKind>, String)>> {
    let mut lines: Vec<Vec<(Option<TokenKind>, String)>> = vec![Vec::new()];
    for (kind, text) in tokens {
        for (idx, part) in text.split('\n').enumerate() {
            if idx > 0 {
                lines.push(Vec::new());
            }
            if !part.is_empty() {
                let expanded = if part.contains('\t') {
                    part.replace('\t', "  ")
                } else {
                    part.to_owned()
                };
                lines.last_mut().unwrap().push((kind, expanded));
            }
        }
    }
    lines
}

fn push_plain(out: &mut Vec<(Option<TokenKind>, String)>, slice: &str) {
    if slice.is_empty() {
        return;
    }
    if let Some((None, prev)) = out.last_mut() {
        prev.push_str(slice);
    } else {
        out.push((None, slice.to_owned()));
    }
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_js_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b == b'$'
}

fn is_js_ident_cont(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn scan_quoted(bytes: &[u8], start: usize, quote: u8, multiline: bool) -> usize {
    let mut i = start + 1;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' {
            i = (i + 2).min(bytes.len());
            continue;
        }
        if b == quote {
            return i + 1;
        }
        if !multiline && b == b'\n' {
            return i;
        }
        i += 1;
    }
    i
}

fn scan_block_comment(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 2;
    while i + 1 < bytes.len() {
        if bytes[i] == b'*' && bytes[i + 1] == b'/' {
            return i + 2;
        }
        i += 1;
    }
    bytes.len()
}

fn scan_line_comment(bytes: &[u8], start: usize) -> usize {
    let mut i = start;
    while i < bytes.len() && bytes[i] != b'\n' {
        i += 1;
    }
    i
}

fn scan_number_js_or_py(bytes: &[u8], start: usize, allow_n: bool, allow_j: bool) -> Option<usize> {
    if !bytes[start].is_ascii_digit() {
        return None;
    }
    if start > 0 && is_word_byte(bytes[start - 1]) {
        return None;
    }
    let mut i = start;
    if bytes[i] == b'0'
        && i + 1 < bytes.len()
        && matches!(bytes[i + 1], b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
    {
        let mut j = i + 2;
        while j < bytes.len() && (bytes[j].is_ascii_hexdigit() || bytes[j] == b'_') {
            j += 1;
        }
        if j > i + 2 {
            if allow_n && j < bytes.len() && bytes[j] == b'n' {
                j += 1;
            }
            if j == bytes.len() || !is_word_byte(bytes[j]) {
                return Some(j);
            }
        }
    }
    while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
        i += 1;
    }
    if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
        i += 2;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
    }
    if i < bytes.len() && matches!(bytes[i], b'e' | b'E') {
        let mut k = i + 1;
        if k < bytes.len() && matches!(bytes[k], b'+' | b'-') {
            k += 1;
        }
        if k < bytes.len() && bytes[k].is_ascii_digit() {
            i = k + 1;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
        }
    }
    if i < bytes.len() && ((allow_n && bytes[i] == b'n') || (allow_j && bytes[i] == b'j')) {
        i += 1;
    }
    if i < bytes.len() && is_word_byte(bytes[i]) {
        return None;
    }
    Some(i)
}

fn next_non_ws_is(bytes: &[u8], mut i: usize, target: u8) -> bool {
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    i < bytes.len() && bytes[i] == target
}

fn tokenize_js(text: &str) -> Vec<(Option<TokenKind>, String)> {
    const JS_LITS: &[&str] = &["true", "false", "null", "undefined", "NaN", "Infinity"];
    const JS_KWS: &[&str] = &[
        "abstract",
        "as",
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "debugger",
        "declare",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "export",
        "extends",
        "finally",
        "for",
        "from",
        "function",
        "if",
        "implements",
        "import",
        "in",
        "instanceof",
        "interface",
        "keyof",
        "let",
        "new",
        "of",
        "private",
        "protected",
        "public",
        "readonly",
        "return",
        "satisfies",
        "static",
        "super",
        "switch",
        "this",
        "throw",
        "try",
        "type",
        "typeof",
        "var",
        "void",
        "while",
        "with",
        "yield",
    ];

    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        // Comments
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            let end = scan_line_comment(bytes, i);
            out.push((Some(TokenKind::Com), text[i..end].to_owned()));
            i = end;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            let end = scan_block_comment(bytes, i);
            out.push((Some(TokenKind::Com), text[i..end].to_owned()));
            i = end;
            continue;
        }
        // Strings / templates
        if matches!(b, b'"' | b'\'' | b'`') {
            let end = scan_quoted(bytes, i, b, b == b'`');
            out.push((Some(TokenKind::Str), text[i..end].to_owned()));
            i = end;
            continue;
        }
        // Numbers
        if let Some(end) = scan_number_js_or_py(bytes, i, true, false) {
            out.push((Some(TokenKind::Num), text[i..end].to_owned()));
            i = end;
            continue;
        }
        // Identifiers / keywords / literals / calls
        if is_js_ident_start(b) && (i == 0 || !is_js_ident_cont(bytes[i - 1])) {
            let mut end = i + 1;
            while end < bytes.len() && is_js_ident_cont(bytes[end]) {
                end += 1;
            }
            let word = &text[i..end];
            let boundary_ok = (i == 0 || !is_word_byte(bytes[i - 1]))
                && (end == bytes.len() || !is_word_byte(bytes[end]));
            if boundary_ok && JS_LITS.contains(&word) {
                out.push((Some(TokenKind::Lit), word.to_owned()));
            } else if boundary_ok && JS_KWS.contains(&word) {
                out.push((Some(TokenKind::Kw), word.to_owned()));
            } else if next_non_ws_is(bytes, end, b'(') {
                out.push((Some(TokenKind::Fn), word.to_owned()));
            } else {
                push_plain(&mut out, word);
            }
            i = end;
            continue;
        }

        let ch = text[i..].chars().next().unwrap();
        push_plain(&mut out, &text[i..i + ch.len_utf8()]);
        i += ch.len_utf8();
    }

    out
}

fn tokenize_json(text: &str) -> Vec<(Option<TokenKind>, String)> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            let end = scan_line_comment(bytes, i);
            out.push((Some(TokenKind::Com), text[i..end].to_owned()));
            i = end;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            let end = scan_block_comment(bytes, i);
            out.push((Some(TokenKind::Com), text[i..end].to_owned()));
            i = end;
            continue;
        }
        if b == b'"' {
            let end = scan_quoted(bytes, i, b'"', false);
            let kind = if next_non_ws_is(bytes, end, b':') {
                TokenKind::Key
            } else {
                TokenKind::Str
            };
            out.push((Some(kind), text[i..end].to_owned()));
            i = end;
            continue;
        }
        // JSON number (optional leading `-`)
        let neg_num = b == b'-' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit();
        if neg_num || (b.is_ascii_digit() && (i == 0 || !is_word_byte(bytes[i - 1]))) {
            let mut end = if neg_num { i + 1 } else { i };
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end + 1 < bytes.len() && bytes[end] == b'.' && bytes[end + 1].is_ascii_digit() {
                end += 2;
                while end < bytes.len() && bytes[end].is_ascii_digit() {
                    end += 1;
                }
            }
            if end < bytes.len() && matches!(bytes[end], b'e' | b'E') {
                let mut k = end + 1;
                if k < bytes.len() && matches!(bytes[k], b'+' | b'-') {
                    k += 1;
                }
                if k < bytes.len() && bytes[k].is_ascii_digit() {
                    end = k + 1;
                    while end < bytes.len() && bytes[end].is_ascii_digit() {
                        end += 1;
                    }
                }
            }
            if end == bytes.len() || !is_word_byte(bytes[end]) {
                out.push((Some(TokenKind::Num), text[i..end].to_owned()));
                i = end;
                continue;
            }
        }
        if b.is_ascii_alphabetic() && (i == 0 || !is_word_byte(bytes[i - 1])) {
            let mut end = i + 1;
            while end < bytes.len() && is_word_byte(bytes[end]) {
                end += 1;
            }
            let word = &text[i..end];
            if matches!(word, "true" | "false" | "null") {
                out.push((Some(TokenKind::Lit), word.to_owned()));
            } else {
                push_plain(&mut out, word);
            }
            i = end;
            continue;
        }

        let ch = text[i..].chars().next().unwrap();
        push_plain(&mut out, &text[i..i + ch.len_utf8()]);
        i += ch.len_utf8();
    }

    out
}

fn is_bash_cmd_start(bytes: &[u8], pos: usize) -> bool {
    let mut k = pos;
    while k > 0 && matches!(bytes[k - 1], b' ' | b'\t') {
        k -= 1;
    }
    k == 0 || matches!(bytes[k - 1], b'\n' | b'|' | b';' | b'&' | b'(')
}

fn tokenize_bash(text: &str) -> Vec<(Option<TokenKind>, String)> {
    const BASH_KWS: &[&str] = &[
        "if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "until", "case",
        "esac", "function", "return", "export", "local", "readonly", "unset", "exit",
    ];
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        // Comment: # only when preceded by start, whitespace, ;, |, &, or (
        if b == b'#'
            && (i == 0
                || bytes[i - 1].is_ascii_whitespace()
                || matches!(bytes[i - 1], b';' | b'|' | b'&' | b'('))
        {
            let end = scan_line_comment(bytes, i);
            out.push((Some(TokenKind::Com), text[i..end].to_owned()));
            i = end;
            continue;
        }
        // Double-quoted (multiline, with escapes) or single-quoted (multiline, no escapes)
        if b == b'"' {
            let end = scan_quoted(bytes, i, b'"', true);
            out.push((Some(TokenKind::Str), text[i..end].to_owned()));
            i = end;
            continue;
        }
        if b == b'\'' {
            let mut end = i + 1;
            while end < bytes.len() && bytes[end] != b'\'' {
                end += 1;
            }
            if end < bytes.len() {
                end += 1;
            }
            out.push((Some(TokenKind::Str), text[i..end].to_owned()));
            i = end;
            continue;
        }
        // Variables: ${...}, $NAME, $0..$9/@/#/?/*/$!/ -
        if b == b'$' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            if next == b'{' {
                let mut end = i + 2;
                while end < bytes.len() && bytes[end] != b'}' && bytes[end] != b'\n' {
                    end += 1;
                }
                if end < bytes.len() && bytes[end] == b'}' {
                    end += 1;
                }
                out.push((Some(TokenKind::Var), text[i..end].to_owned()));
                i = end;
                continue;
            }
            if next.is_ascii_alphabetic() || next == b'_' {
                let mut end = i + 2;
                while end < bytes.len() && is_word_byte(bytes[end]) {
                    end += 1;
                }
                out.push((Some(TokenKind::Var), text[i..end].to_owned()));
                i = end;
                continue;
            }
            if next.is_ascii_digit()
                || matches!(next, b'@' | b'#' | b'?' | b'*' | b'$' | b'!' | b'-')
            {
                out.push((Some(TokenKind::Var), text[i..i + 2].to_owned()));
                i += 2;
                continue;
            }
        }
        // Keyword check
        if b.is_ascii_alphabetic() && (i == 0 || !is_word_byte(bytes[i - 1])) {
            let mut end = i + 1;
            while end < bytes.len() && is_word_byte(bytes[end]) {
                end += 1;
            }
            let word = &text[i..end];
            if BASH_KWS.contains(&word) {
                out.push((Some(TokenKind::Kw), word.to_owned()));
                i = end;
                continue;
            }
        }
        // Command name at line start or after |, ;, &, (
        let cmd_start_ch = b.is_ascii_alphabetic() || matches!(b, b'_' | b'.' | b'/' | b'~');
        if cmd_start_ch && is_bash_cmd_start(bytes, i) {
            let mut end = i + 1;
            while end < bytes.len()
                && (is_word_byte(bytes[end])
                    || matches!(bytes[end], b'.' | b'/' | b'~' | b'+' | b'-'))
            {
                end += 1;
            }
            if end == bytes.len() || !(is_word_byte(bytes[end]) || bytes[end] == b'=') {
                out.push((Some(TokenKind::Fn), text[i..end].to_owned()));
                i = end;
                continue;
            }
        }

        let ch = text[i..].chars().next().unwrap();
        push_plain(&mut out, &text[i..i + ch.len_utf8()]);
        i += ch.len_utf8();
    }

    out
}

fn tokenize_python(text: &str) -> Vec<(Option<TokenKind>, String)> {
    const PY_LITS: &[&str] = &["True", "False", "None", "self", "cls"];
    const PY_KWS: &[&str] = &[
        "and", "as", "assert", "async", "await", "break", "case", "class", "continue", "def",
        "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in",
        "is", "lambda", "match", "nonlocal", "not", "or", "pass", "raise", "return", "try",
        "while", "with", "yield",
    ];
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        // Comment
        if b == b'#' {
            let end = scan_line_comment(bytes, i);
            out.push((Some(TokenKind::Com), text[i..end].to_owned()));
            i = end;
            continue;
        }
        // String with optional 1-2 char prefix (rRbBuUfF)
        let mut str_q = None;
        if matches!(b, b'"' | b'\'') {
            str_q = Some((i, b));
        } else if (i == 0 || !is_word_byte(bytes[i - 1]))
            && matches!(b, b'r' | b'R' | b'b' | b'B' | b'u' | b'U' | b'f' | b'F')
        {
            if i + 1 < bytes.len() && matches!(bytes[i + 1], b'"' | b'\'') {
                str_q = Some((i + 1, bytes[i + 1]));
            } else if i + 2 < bytes.len()
                && matches!(
                    bytes[i + 1],
                    b'r' | b'R' | b'b' | b'B' | b'u' | b'U' | b'f' | b'F'
                )
                && matches!(bytes[i + 2], b'"' | b'\'')
            {
                str_q = Some((i + 2, bytes[i + 2]));
            }
        }
        if let Some((qpos, quote)) = str_q {
            let triple =
                qpos + 2 < bytes.len() && bytes[qpos + 1] == quote && bytes[qpos + 2] == quote;
            let end = if triple {
                let mut k = qpos + 3;
                let mut found = bytes.len();
                while k + 2 < bytes.len() {
                    if bytes[k] == b'\\' {
                        k = (k + 2).min(bytes.len());
                        continue;
                    }
                    if bytes[k] == quote && bytes[k + 1] == quote && bytes[k + 2] == quote {
                        found = k + 3;
                        break;
                    }
                    k += 1;
                }
                found
            } else {
                scan_quoted(bytes, qpos, quote, false)
            };
            out.push((Some(TokenKind::Str), text[i..end].to_owned()));
            i = end;
            continue;
        }
        // Decorator @foo.bar
        if b == b'@'
            && i + 1 < bytes.len()
            && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_')
        {
            let mut end = i + 2;
            while end < bytes.len() && (is_word_byte(bytes[end]) || bytes[end] == b'.') {
                end += 1;
            }
            out.push((Some(TokenKind::Fn), text[i..end].to_owned()));
            i = end;
            continue;
        }
        // Numbers
        if let Some(end) = scan_number_js_or_py(bytes, i, false, true) {
            out.push((Some(TokenKind::Num), text[i..end].to_owned()));
            i = end;
            continue;
        }
        // Identifiers / literals / keywords / calls
        if (b.is_ascii_alphabetic() || b == b'_') && (i == 0 || !is_word_byte(bytes[i - 1])) {
            let mut end = i + 1;
            while end < bytes.len() && is_word_byte(bytes[end]) {
                end += 1;
            }
            let word = &text[i..end];
            if PY_LITS.contains(&word) {
                out.push((Some(TokenKind::Lit), word.to_owned()));
            } else if PY_KWS.contains(&word) {
                out.push((Some(TokenKind::Kw), word.to_owned()));
            } else if next_non_ws_is(bytes, end, b'(') {
                out.push((Some(TokenKind::Fn), word.to_owned()));
            } else {
                push_plain(&mut out, word);
            }
            i = end;
            continue;
        }

        let ch = text[i..].chars().next().unwrap();
        push_plain(&mut out, &text[i..i + ch.len_utf8()]);
        i += ch.len_utf8();
    }

    out
}
