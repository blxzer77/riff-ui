use super::CodeBlock;
use super::highlight::{
    Lang, TokenKind, language_name, normalize_source, resolve_lang, to_lines, tokenize,
};

#[test]
fn language_aliases_and_names_match_spec() {
    assert_eq!(resolve_lang(Some("ts")), Some(Lang::Js));
    assert_eq!(resolve_lang(Some("TSX")), Some(Lang::Js));
    assert_eq!(resolve_lang(Some("jsonc")), Some(Lang::Json));
    assert_eq!(resolve_lang(Some("zsh")), Some(Lang::Bash));
    assert_eq!(resolve_lang(Some("py")), Some(Lang::Python));
    assert_eq!(resolve_lang(Some("rust")), None);

    assert_eq!(language_name(Some("ts")).as_deref(), Some("TypeScript"));
    assert_eq!(language_name(Some("tsx")).as_deref(), Some("TSX"));
    assert_eq!(language_name(Some("sh")).as_deref(), Some("Shell"));
    assert_eq!(language_name(Some("console")).as_deref(), Some("Terminal"));
    assert_eq!(language_name(Some("rust")).as_deref(), Some("rust"));
    assert_eq!(language_name(None), None);
}

#[test]
fn normalize_source_strips_single_trailing_newline_and_crlf() {
    assert_eq!(normalize_source("a\r\nb\r\n"), "a\nb");
    assert_eq!(normalize_source("a\n\n"), "a\n");
    assert_eq!(normalize_source("single"), "single");
}

#[test]
fn tokenizes_js_json_bash_and_python() {
    let js = tokenize("const x = defineAgent(42, true); // hi", Some(Lang::Js));
    assert!(
        js.iter()
            .any(|(k, t)| *k == Some(TokenKind::Kw) && t == "const")
    );
    assert!(
        js.iter()
            .any(|(k, t)| *k == Some(TokenKind::Fn) && t == "defineAgent")
    );
    assert!(
        js.iter()
            .any(|(k, t)| *k == Some(TokenKind::Num) && t == "42")
    );
    assert!(
        js.iter()
            .any(|(k, t)| *k == Some(TokenKind::Lit) && t == "true")
    );
    assert!(
        js.iter()
            .any(|(k, t)| *k == Some(TokenKind::Com) && t == "// hi")
    );

    let json = tokenize(
        r#"{"name": "riff", "count": -3, "ok": false}"#,
        Some(Lang::Json),
    );
    assert!(
        json.iter()
            .any(|(k, t)| *k == Some(TokenKind::Key) && t == "\"name\"")
    );
    assert!(
        json.iter()
            .any(|(k, t)| *k == Some(TokenKind::Str) && t == "\"riff\"")
    );
    assert!(
        json.iter()
            .any(|(k, t)| *k == Some(TokenKind::Num) && t == "-3")
    );
    assert!(
        json.iter()
            .any(|(k, t)| *k == Some(TokenKind::Lit) && t == "false")
    );

    let bash = tokenize("export FOO=1\nnpm install $HOME # done", Some(Lang::Bash));
    assert!(
        bash.iter()
            .any(|(k, t)| *k == Some(TokenKind::Kw) && t == "export")
    );
    assert!(
        bash.iter()
            .any(|(k, t)| *k == Some(TokenKind::Fn) && t == "npm")
    );
    assert!(
        bash.iter()
            .any(|(k, t)| *k == Some(TokenKind::Var) && t == "$HOME")
    );
    assert!(
        bash.iter()
            .any(|(k, t)| *k == Some(TokenKind::Com) && t == "# done")
    );

    let py = tokenize("@cache\ndef run(self):\n  return None", Some(Lang::Python));
    assert!(
        py.iter()
            .any(|(k, t)| *k == Some(TokenKind::Fn) && t == "@cache")
    );
    assert!(
        py.iter()
            .any(|(k, t)| *k == Some(TokenKind::Kw) && t == "def")
    );
    assert!(
        py.iter()
            .any(|(k, t)| *k == Some(TokenKind::Fn) && t == "run")
    );
    assert!(
        py.iter()
            .any(|(k, t)| *k == Some(TokenKind::Lit) && t == "self")
    );
    assert!(
        py.iter()
            .any(|(k, t)| *k == Some(TokenKind::Lit) && t == "None")
    );
}

#[test]
fn multiline_comment_keeps_kind_on_every_line() {
    let lines = to_lines(tokenize("/* line 1\nline 2 */", Some(Lang::Js)));
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0][0].0, Some(TokenKind::Com));
    assert_eq!(lines[1][0].0, Some(TokenKind::Com));
}

#[test]
fn builder_defaults_are_clean() {
    let cb = CodeBlock::new("cb", "const a = 1;")
        .language("ts")
        .filename("index.ts")
        .show_line_numbers(true)
        .highlight_lines([1])
        .wrap(true);
    assert_eq!(cb.language.as_deref(), Some("ts"));
    assert_eq!(cb.filename.as_deref(), Some("index.ts"));
    assert!(cb.show_line_numbers);
    assert_eq!(cb.highlight_lines, vec![1]);
    assert!(cb.wrap);
    assert!(cb.copyable);
}
