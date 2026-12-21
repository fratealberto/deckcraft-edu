use super::*;

fn raw(text: &str, language: &str) -> Vec<(Class, String)> {
    lexer::lex(text, lang::find(language).unwrap())
}

/// The non-blank tokens, trimmed, as `(class, text)`.
fn tokens(text: &str, language: &str) -> Vec<(Class, String)> {
    raw(text, language).into_iter().map(|(c, t)| (c, t.trim().to_string())).filter(|(_, t)| !t.is_empty()).collect()
}

fn class_of(text: &str, language: &str, piece: &str) -> Option<Class> {
    tokens(text, language).into_iter().find(|(_, t)| t == piece).map(|(c, _)| c)
}

#[test]
fn python_tokens_get_their_classes_and_the_text_survives() {
    let code = "@cache\ndef f(x):\n    \"\"\"Doc\n    more\"\"\"\n    return len(x) + 0x1F  # one\nf'{x}'\n";
    assert_eq!(class_of(code, "py", "@cache"), Some(Class::Meta));
    assert_eq!(class_of(code, "py", "def"), Some(Class::Keyword));
    assert_eq!(class_of(code, "py", "f"), Some(Class::Function));
    assert_eq!(class_of(code, "py", "\"\"\"Doc\n    more\"\"\""), Some(Class::String), "a triple-quoted string spans lines");
    assert_eq!(class_of(code, "py", "len"), Some(Class::Type));
    assert_eq!(class_of(code, "py", "0x1F"), Some(Class::Number));
    assert_eq!(class_of(code, "py", "# one"), Some(Class::Comment));
    assert_eq!(class_of(code, "py", "f'{x}'"), Some(Class::String), "a prefix belongs to its string");
    let h = highlight(code, "Python", DEFAULT_THEME).unwrap();
    let back: Vec<String> = h.lines.iter().map(|l| l.iter().map(|s| s.text.as_str()).collect()).collect();
    assert_eq!(back.join("\n") + "\n", code);
}

#[test]
fn c_like_comments_directives_and_char_literals() {
    let code = "#include <stdio.h>\n/* a\n b */ int main() { char c = '\\n'; return 1.5e-3; }";
    assert_eq!(class_of(code, "c", "#include <stdio.h>"), Some(Class::Meta));
    assert_eq!(class_of(code, "c", "/* a\n b */"), Some(Class::Comment));
    assert_eq!(class_of(code, "c", "'\\n'"), Some(Class::String));
    assert_eq!(class_of(code, "c", "1.5e-3"), Some(Class::Number));
    assert_eq!(class_of(code, "c", "main"), Some(Class::Function));
}

#[test]
fn rust_lifetimes_are_not_strings_and_macros_are_calls() {
    let code = "#[derive(Debug)]\nfn f<'a>(x: &'a str) { println!(\"{x}\"); let c = 'z'; }";
    assert_eq!(class_of(code, "rs", "#[derive(Debug)]"), Some(Class::Meta));
    assert_eq!(class_of(code, "rs", "println"), Some(Class::Function));
    assert_eq!(class_of(code, "rs", "'z'"), Some(Class::String));
    assert!(tokens(code, "rs").iter().all(|(c, t)| *c != Class::String || !t.contains("a>")), "a lifetime opens no string");
}

#[test]
fn matlab_transpose_is_not_a_string() {
    let code = "y = x' * 2; s = 'text'; % note";
    assert_eq!(class_of(code, "m", "'text'"), Some(Class::String));
    assert_eq!(class_of(code, "m", "% note"), Some(Class::Comment));
    assert_eq!(tokens(code, "m").iter().filter(|(c, _)| *c == Class::String).count(), 1);
}

#[test]
fn bash_variables_options_and_mid_word_hashes() {
    let code = "for f in *.txt; do\n  grep -n --color \"$1\" ${f} | wc -l  # count\ndone\necho a#b";
    assert_eq!(class_of(code, "bash", "for"), Some(Class::Keyword));
    assert_eq!(class_of(code, "bash", "--color"), Some(Class::Meta));
    assert_eq!(class_of(code, "bash", "${f}"), Some(Class::Type));
    assert_eq!(class_of(code, "bash", "# count"), Some(Class::Comment));
    assert!(tokens(code, "bash").iter().all(|(c, t)| *c != Class::Comment || !t.contains("#b")), "a#b is no comment");
}

#[test]
fn powershell_cmdlets_parameters_paths_and_here_strings() {
    let code = "<# help #>\nParam([string]$Path = \"C:\\temp\\\")\nGet-ChildItem -Path $env:TEMP | ForEach-Object { $_.Name }\n$s = @\"\nline\n\"@";
    assert_eq!(class_of(code, "ps1", "<# help #>"), Some(Class::Comment));
    assert_eq!(class_of(code, "ps1", "Param"), Some(Class::Keyword), "keywords in any case");
    assert_eq!(class_of(code, "ps1", "string"), Some(Class::Type));
    assert_eq!(class_of(code, "ps1", "\"C:\\temp\\\""), Some(Class::String), "a backslash is no escape");
    assert_eq!(class_of(code, "ps1", "Get-ChildItem"), Some(Class::Function));
    assert_eq!(class_of(code, "ps1", "-Path"), Some(Class::Meta));
    assert_eq!(class_of(code, "ps1", "$env:TEMP"), Some(Class::Type));
    assert_eq!(class_of(code, "ps1", "@\"\nline\n\"@"), Some(Class::String));
}

#[test]
fn yaml_and_toml_keys_sections_and_values() {
    let yaml = "---\nname: demo  # c\nsteps:\n  - run-it: &a yes\n    url: http://x#y\n";
    assert_eq!(class_of(yaml, "yaml", "---"), Some(Class::Meta));
    assert_eq!(class_of(yaml, "yaml", "name"), Some(Class::Type));
    assert_eq!(class_of(yaml, "yaml", "run-it"), Some(Class::Type));
    assert_eq!(class_of(yaml, "yaml", "&a"), Some(Class::Meta));
    assert_eq!(class_of(yaml, "yaml", "yes"), Some(Class::Keyword));
    assert_eq!(class_of(yaml, "yaml", "# c"), Some(Class::Comment));
    assert_eq!(tokens(yaml, "yaml").iter().filter(|(c, _)| *c == Class::Comment).count(), 1, "x#y is no comment");
    let toml = "[env.devel]\npath = '/usr/bin'  # where\nversion = 3\n";
    assert_eq!(class_of(toml, "toml", "[env.devel]"), Some(Class::Meta));
    assert_eq!(class_of(toml, "toml", "path"), Some(Class::Type));
    assert_eq!(class_of(toml, "toml", "'/usr/bin'"), Some(Class::String));
    assert_eq!(class_of(toml, "toml", "3"), Some(Class::Number));
}

#[test]
fn css_selectors_properties_and_colours() {
    let css = "@media print {\n  .note, #main > p { font-size: 12px; color: #fff !important; }\n}";
    assert_eq!(class_of(css, "css", "@media"), Some(Class::Meta));
    assert_eq!(class_of(css, "css", ".note"), Some(Class::Function));
    assert_eq!(class_of(css, "css", "#main"), Some(Class::Function));
    assert_eq!(class_of(css, "css", "font-size"), Some(Class::Type));
    assert_eq!(class_of(css, "css", "12px"), Some(Class::Number));
    assert_eq!(class_of(css, "css", "#fff"), Some(Class::Number));
    assert_eq!(class_of(css, "css", "!important"), Some(Class::Meta));
}

#[test]
fn html_and_svg_tags_attributes_and_embedded_code() {
    let html = "<!DOCTYPE html>\n<!-- c -->\n<p class=\"x\" hidden>a &amp; b</p>\n<script>let n = 1;</script>\n<style>p { color: red; }</style>";
    assert_eq!(class_of(html, "html", "<!DOCTYPE html>"), Some(Class::Meta));
    assert_eq!(class_of(html, "html", "<!-- c -->"), Some(Class::Comment));
    assert_eq!(class_of(html, "html", "p"), Some(Class::Keyword));
    assert_eq!(class_of(html, "html", "class"), Some(Class::Type));
    assert_eq!(class_of(html, "html", "\"x\""), Some(Class::String));
    assert_eq!(class_of(html, "html", "&amp;"), Some(Class::Number));
    assert_eq!(class_of(html, "html", "let"), Some(Class::Keyword), "script body is JavaScript");
    assert_eq!(class_of(html, "html", "color"), Some(Class::Type), "style body is CSS");
    let svg = "<?xml version=\"1.0\"?>\n<svg viewBox=\"0 0 10 10\"><rect width='4'/></svg>";
    assert_eq!(class_of(svg, "svg", "<?xml version=\"1.0\"?>"), Some(Class::Meta));
    assert_eq!(class_of(svg, "svg", "rect"), Some(Class::Keyword));
    assert_eq!(class_of(svg, "svg", "viewBox"), Some(Class::Type));
}

#[test]
fn markdown_blocks_inline_marks_and_fenced_code() {
    let md = "# Title\n\nSome `code`, **bold** and [a link](http://x).\n\n> quote\n- item\n\n```python\ndef f(): pass\n```\n";
    assert_eq!(class_of(md, "md", "# Title"), Some(Class::Keyword));
    assert_eq!(class_of(md, "md", "`code`"), Some(Class::String));
    assert_eq!(class_of(md, "md", "**bold**"), Some(Class::Type));
    assert_eq!(class_of(md, "md", "[a link]"), Some(Class::Function));
    assert_eq!(class_of(md, "md", "(http://x)"), Some(Class::String));
    assert_eq!(class_of(md, "md", "> quote"), Some(Class::Comment));
    assert_eq!(class_of(md, "md", "-"), Some(Class::Meta));
    assert_eq!(class_of(md, "md", "```python"), Some(Class::Meta));
    assert_eq!(class_of(md, "md", "def"), Some(Class::Keyword), "the fence body is Python");
}

#[test]
fn asciidoc_structure_attributes_and_source_listings() {
    let adoc =
        "= Lesson\n:toc: left\n\nNOTE: see {url} and <<sec>>.\n\n[source,python]\n----\nimport os\n----\n\n////\nhidden\n////\n.Title\n* item `x`\n";
    assert_eq!(class_of(adoc, "adoc", "= Lesson"), Some(Class::Keyword));
    assert_eq!(class_of(adoc, "adoc", ":toc:"), Some(Class::Type));
    assert_eq!(class_of(adoc, "adoc", "NOTE:"), Some(Class::Keyword));
    assert_eq!(class_of(adoc, "adoc", "{url}"), Some(Class::Type));
    assert_eq!(class_of(adoc, "adoc", "<<sec>>"), Some(Class::Function));
    assert_eq!(class_of(adoc, "adoc", "[source,python]"), Some(Class::Meta));
    assert_eq!(class_of(adoc, "adoc", "import"), Some(Class::Keyword), "the listing body is Python");
    assert_eq!(class_of(adoc, "adoc", "////\nhidden\n////"), Some(Class::Comment));
    assert_eq!(class_of(adoc, "adoc", ".Title"), Some(Class::Function));
    assert_eq!(class_of(adoc, "adoc", "`x`"), Some(Class::String));
}

#[test]
fn every_language_gives_back_its_input_even_when_broken() {
    let samples = [
        "",
        "\n",
        "\"abc",
        "'",
        "'\\",
        "/* open",
        "'''open",
        "<# x",
        "@\"",
        "$",
        "${",
        "-",
        "#",
        "[",
        "[x",
        "0x",
        "1e+",
        "<",
        "<a",
        "<a b=",
        "<a b='",
        "<script>",
        "<style>x",
        "<!--",
        "<![CDATA[",
        "&",
        "&amp",
        "```",
        "```py\nx",
        "~~~~",
        "----\n",
        "////",
        "[source,",
        ":a",
        ".",
        "= ",
        "*",
        "**x",
        "`",
        "``a`",
        "[a](",
        "{",
        "<<",
        "http://",
        "é'ü\"ß`€",
        "\r\n\r\n",
        "\t#\t",
        "x: y: z",
        "a = = b",
    ];
    for l in lang::LANGS {
        for s in samples {
            let joined: String = lexer::lex(s, l).into_iter().map(|(_, t)| t).collect();
            assert_eq!(joined, s, "{} on {s:?}", l.name);
        }
    }
}

#[test]
fn nested_embedding_stops_at_the_depth_limit() {
    // A Markdown fence holding Markdown holding Markdown…: still lexed, text unchanged.
    let mut md = String::from("x");
    for _ in 0..8 {
        md = format!("````md\n{md}\n````");
    }
    let joined: String = raw(&md, "md").into_iter().map(|(_, t)| t).collect();
    assert_eq!(joined, md);
}

#[test]
fn unknown_languages_are_plain_text_and_unknown_themes_are_errors() {
    let plain = highlight("def x", "no-such-language", DEFAULT_THEME).unwrap();
    assert_eq!(plain.syntax, "Plain Text");
    assert_eq!(plain.lines.iter().flatten().map(|s| s.color).collect::<std::collections::HashSet<_>>().len(), 1);
    assert_eq!(highlight("x", ".PY", "dark").unwrap().syntax, "Python", "extensions match in any case");
    let e = highlight("x", "python", "Nope").err().map(|e| e.to_string()).unwrap_or_default();
    assert!(e.contains(DEFAULT_THEME), "{e}");
}

#[test]
fn every_palette_colour_is_readable_on_its_background_and_on_its_band() {
    let seeded: Vec<Palette> = SEEDS.iter().map(seeded).collect();
    for p in PALETTES.iter().chain(&seeded) {
        for (class, rgb) in p.colors {
            for (place, under) in [("background", p.background), ("band", p.band)] {
                assert!(contrast(rgb, under) >= 4.5, "{} {class:?} on {place}: {:.2}", p.name, contrast(rgb, under));
            }
        }
        assert!(p.band != p.background);
        // Keywords, strings and plain text stay told apart after the contrast pass.
        assert!(p.color(Class::Keyword) != p.color(Class::Plain) && p.color(Class::String) != p.color(Class::Keyword), "{}", p.name);
    }
}

#[test]
fn class_ranges_point_at_their_tokens() {
    let text = "π = 3  # pi\ndef f(x):\n    return 'é'\n";
    let found = classes(text, "python");
    let at = |piece: &str| found.iter().find(|(_, r)| &text[r.clone()] == piece).map(|(c, _)| *c);
    assert_eq!(at("# pi"), Some(Class::Comment), "ranges are bytes, after a multi-byte character");
    assert_eq!(at("def"), Some(Class::Keyword));
    assert_eq!(at("'é'"), Some(Class::String));
    assert!(found.iter().all(|(c, _)| *c != Class::Plain));
    assert!(classes(text, "no-such-language").is_empty());
}

#[test]
fn the_deck_palette_keeps_the_decks_colours_where_they_read_and_fixes_the_rest() {
    // A light theme whose accents include a pale yellow that doesn't read on white.
    let hex = |v: u32| [(v >> 16) as u8, (v >> 8) as u8, v as u8];
    let deck = [0x1f2328, 0xffffff, 0x2b3a55, 0xeeeeee, 0x0b5cad, 0xffe066, 0x2e7d32, 0xc2185b, 0x6a1b9a, 0x00838f, 0x0b5cad, 0x6a1b9a].map(hex);
    let p = deck_palette(&deck);
    assert_eq!(p.background, deck[1]);
    for (class, rgb) in p.colors {
        assert!(contrast(rgb, p.background) >= 4.5 && contrast(rgb, p.band) >= 4.5, "{class:?}");
    }
    assert_eq!(p.color(Class::Keyword), deck[4], "a readable accent is used as it is");
    assert_ne!(p.color(Class::Type), deck[5], "the pale accent is darkened");
    assert!(highlight("x", "py", DECK_THEME).is_err(), "no deck colours, no deck theme");
    assert_eq!(highlight_in("x", "py", DECK_THEME, Some(&deck)).unwrap().background, Some(deck[1]));
}
