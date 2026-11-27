use weirdnet_media::pcm::Join;
use weirdnet_media::speak::{ScriptTurn, SpeechText, TextLimits, TextPlan, UNSET_LIMIT_REFUSAL};

const STORY: &str = "The harbor was quiet that morning. Gulls circled the masts, and the tide was turning.\n\n\
Mara walked to the end of the pier. She had a letter, unopened, in her coat; she had carried it for a week.\n\n\
\"Read it,\" said the old man beside her. \"Or throw it in the sea.\"";

#[test]
fn short_text_is_one_piece() {
    let plan = TextPlan::text(STORY, Some(1000)).unwrap();
    assert_eq!(plan.pieces.len(), 1);
    assert!(plan.pieces[0].text.contains("\n\n"));
    assert!(plan.default_joins().is_empty());
}

#[test]
fn every_piece_fits_and_no_word_is_split() {
    for max in [30usize, 45, 60, 90, 140, 200] {
        let plan = TextPlan::text(STORY, Some(max)).unwrap();
        let words: Vec<&str> = STORY.split_whitespace().collect();
        let mut got: Vec<String> = Vec::new();
        for p in &plan.pieces {
            assert!(p.chars <= max, "max {max}: {:?}", p.text);
            assert_eq!(p.chars, p.text.chars().count());
            got.extend(p.text.split_whitespace().map(str::to_string));
        }
        assert_eq!(got, words, "max {max}: words lost, reordered or split");
    }
}

#[test]
fn splits_at_the_coarsest_boundary() {
    // At 90 characters each paragraph needs splitting, but sentences fit.
    let plan = TextPlan::text(STORY, Some(90)).unwrap();
    assert_eq!(plan.pieces[0].text, "The harbor was quiet that morning. Gulls circled the masts, and the tide was turning.");
    assert!(plan.pieces[0].starts_paragraph);
    // Sentence boundaries inside paragraph 2.
    let p2: Vec<_> = plan.pieces.iter().filter(|p| p.paragraph == 1).collect();
    assert!(p2.len() >= 2);
    assert!(p2[0].starts_paragraph && !p2[1].starts_paragraph);
    // Clause split when a sentence is too long.
    let plan = TextPlan::text("one two three four five, six seven eight nine ten; eleven twelve.", Some(30)).unwrap();
    let texts: Vec<_> = plan.pieces.iter().map(|p| p.text.as_str()).collect();
    assert_eq!(texts, ["one two three four five,", "six seven eight nine ten;", "eleven twelve."]);
}

#[test]
fn joins_crossfade_inside_and_pause_between_paragraphs() {
    let plan = TextPlan::text(STORY, Some(60)).unwrap();
    let joins = plan.joins(10, 300);
    assert_eq!(joins.len(), plan.pieces.len() - 1);
    for (j, p) in joins.iter().zip(plan.pieces.iter().skip(1)) {
        let expect = if p.starts_paragraph { Join::Pause { ms: 300 } } else { Join::Crossfade { ms: 10 } };
        assert_eq!(*j, expect);
    }
    assert!(joins.contains(&Join::Pause { ms: 300 }) && joins.contains(&Join::Crossfade { ms: 10 }));
}

#[test]
fn deterministic() {
    let a = TextPlan::text(STORY, Some(50)).unwrap();
    let b = TextPlan::text(STORY, Some(50)).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.chars_done(a.pieces.len()), a.total_chars());
}

#[test]
fn scripts_keep_turns_and_speakers() {
    let turns = vec![
        ScriptTurn::new(0, "Did you hear that? Something is moving in the hold."),
        ScriptTurn::new(1, "It's the cargo shifting. Go back to sleep."),
        ScriptTurn::new(0, "Cargo doesn't knock."),
    ];
    let plan = TextPlan::script(&turns, Some(30)).unwrap();
    for p in &plan.pieces {
        assert!(p.chars <= 30);
        let turn = p.turn.unwrap();
        assert_eq!(p.speaker, Some(turns[turn].speaker));
        assert!(turns[turn].text.contains(&p.text), "{:?} not inside its turn", p.text);
    }
    // A long turn splits at sentences and keeps its speaker; each turn starts with a pause.
    let first: Vec<_> = plan.pieces.iter().filter(|p| p.turn == Some(0)).collect();
    assert_eq!(first.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["Did you hear that?", "Something is moving in the", "hold."]);
    assert!(plan.pieces.iter().filter(|p| p.starts_paragraph).count() >= 3);
    let whole = TextPlan::new(&SpeechText::Script(turns.clone()), TextLimits::new(Some(500))).unwrap();
    assert_eq!(whole.pieces.len(), 3, "a piece never mixes turns");
}

#[test]
fn refuses_without_limit_over_threshold_and_impossible_words() {
    let long = "word ".repeat(UNSET_LIMIT_REFUSAL / 5 + 10);
    let err = TextPlan::text(&long, None).unwrap_err().to_string();
    assert!(err.contains("max_input_chars"), "{err}");
    assert_eq!(TextPlan::text("short and sweet", None).unwrap().pieces.len(), 1);
    assert!(TextPlan::text("supercalifragilistic", Some(5)).is_err());
    assert!(TextPlan::text("   \n\n  ", Some(100)).is_err());
    assert!(TextPlan::text("hi", Some(0)).is_err());
}

#[test]
fn decimals_and_cjk() {
    let plan = TextPlan::text("Pi is 3.14159 roughly. That is all.", Some(25)).unwrap();
    assert_eq!(plan.pieces[0].text, "Pi is 3.14159 roughly.");
    let plan = TextPlan::text("今日は晴れです。明日は雨でしょう。週末は分かりません。", Some(10)).unwrap();
    assert!(plan.pieces.iter().all(|p| p.chars <= 10));
    assert_eq!(plan.pieces[0].text, "今日は晴れです。");
}
