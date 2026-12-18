use aval_desktop_core::conversation::markdown::{Block, Span, parse};

fn text(s: &str) -> Span {
    Span::Text(s.into())
}

fn paragraph(spans: Vec<Span>) -> Block {
    Block::Paragraph(spans)
}

#[test]
fn paragraphs_split_on_blank_lines_and_join_their_lines() {
    assert_eq!(
        parse("one\ntwo\n\nthree"),
        [
            paragraph(vec![text("one two")]),
            paragraph(vec![text("three")])
        ]
    );
}

#[test]
fn bold_and_inline_code_sit_inside_a_paragraph() {
    assert_eq!(
        parse("Un `Backoff` con **tope** de 8 s."),
        [paragraph(vec![
            text("Un "),
            Span::Code("Backoff".into()),
            text(" con "),
            Span::Bold("tope".into()),
            text(" de 8 s."),
        ])]
    );
}

#[test]
fn a_link_reads_as_its_label_and_unclosed_marks_stay_as_typed() {
    assert_eq!(
        parse("mira [la guía](https://x.dev) y **abierto `y"),
        [paragraph(vec![text("mira la guía y **abierto `y")])]
    );
}

#[test]
fn a_fenced_block_keeps_its_text_and_language_and_stays_open_while_streaming() {
    let done = parse("antes\n```rust\nfn a() {}\n\nfn b() {}\n```\ndespués");
    assert_eq!(
        done,
        [
            paragraph(vec![text("antes")]),
            Block::Code {
                lang: Some("rust".into()),
                text: "fn a() {}\n\nfn b() {}".into()
            },
            paragraph(vec![text("después")]),
        ]
    );
    assert_eq!(
        parse("```\nlet x"),
        [Block::Code {
            lang: None,
            text: "let x".into()
        }]
    );
}

#[test]
fn bullet_and_numbered_lists_are_blocks_of_items() {
    assert_eq!(
        parse("- uno\n- dos con **b**\n  sigue\n\n1. a\n2. b"),
        [
            Block::List {
                ordered: false,
                items: vec![
                    vec![text("uno")],
                    vec![text("dos con "), Span::Bold("b".into()), text(" sigue")]
                ]
            },
            Block::List {
                ordered: true,
                items: vec![vec![text("a")], vec![text("b")]]
            },
        ]
    );
}

#[test]
fn a_list_ends_a_paragraph_without_a_blank_line() {
    assert_eq!(
        parse("Pasos:\n- uno"),
        [
            paragraph(vec![text("Pasos:")]),
            Block::List {
                ordered: false,
                items: vec![vec![text("uno")]]
            }
        ]
    );
}

#[test]
fn empty_text_has_no_blocks() {
    assert!(parse("").is_empty());
    assert!(parse("\n\n").is_empty());
}

#[test]
fn an_answer_holds_the_blocks_of_the_text_so_far() {
    use aval_desktop_core::conversation::{Item, Transcript, Update};
    let mut t = Transcript::default();
    t.apply(Update::Answer("Un `a`\n\n```rs\nlet".into()), 0);
    t.apply(Update::Answer(" x;\n```".into()), 1);
    let [Item::Answer(a)] = t.items() else {
        panic!("one answer");
    };
    assert_eq!(a.text, "Un `a`\n\n```rs\nlet x;\n```");
    assert_eq!(a.blocks, parse(&a.text));
    assert_eq!(a.blocks.len(), 2);
}

#[test]
fn unclosed_marks_cost_one_search_each_not_one_per_mark() {
    let started = std::time::Instant::now();
    for unit in ["[a", "[a](b", "[a]("] {
        let src = unit.repeat(60_000);
        // Nothing closes, so the text stays as typed.
        assert_eq!(parse(&src), [paragraph(vec![text(&src)])], "{unit}");
    }
    let src = format!("`{} `a **b", "[x ".repeat(60_000));
    assert_eq!(parse(&src).len(), 1);
    assert!(started.elapsed().as_secs() < 5, "{:?}", started.elapsed());
}
