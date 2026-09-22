mod common;
use crate::common::parse_tree;
use language_server::{common::state::Doc, sound_engine::eval_playable::eval_playable};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[test]
fn test_eval_playable_not_playable() {
    let doc_body = "|ks k| hs |";
    let tree = parse_tree(doc_body);
    let doc = Doc {
        body: doc_body.to_owned(),
        tree,
    };
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));
    let mut errors = vec![];
    assert!(matches!(
        eval_playable(&doc, &0, buffered_file_source_cache, &mut errors),
        None
    ));
    assert!(errors.len() > 0);
}

#[test]
fn test_eval_playable() {
    let doc_body = "Inst { k => sine(100), s => sine(200), } ! |ks k|  s |";
    let tree = parse_tree(doc_body);
    let doc = Doc {
        body: doc_body.to_owned(),
        tree,
    };
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));
    let mut errors = vec![];
    assert!(matches!(
        eval_playable(
            &doc,
            &0,
            Rc::clone(&buffered_file_source_cache),
            &mut errors
        ),
        Some(_)
    ));
    assert!(errors.len() == 0);

    let mut actual = vec![];
    let mut g_beat = 0;
    while g_beat < 16 {
        let (_, hits) = eval_playable(
            &doc,
            &g_beat,
            Rc::clone(&buffered_file_source_cache),
            &mut errors,
        )
        .unwrap();
        let hit = hits
            .get(0)
            .map(|(key, dura, range)| (*key, dura.get(), range.start.character));
        actual.push(hit);
        g_beat += 1;
    }
    assert!(
        matches!(
            actual[..],
            [
                Some(('k', 1, 44)),
                Some(('s', 1, 45)),
                None,
                Some(('k', 1, 47)),
                None,
                None,
                Some(('s', 1, 51)),
                None,
                Some(('k', 1, 44)),
                Some(('s', 1, 45)),
                None,
                Some(('k', 1, 47)),
                None,
                None,
                Some(('s', 1, 51)),
                None,
            ]
        ),
        "{:?}",
        actual
    )
}

#[test]
fn test_eval_playable_seq_mix() {
    let doc_body =
        "Inst { k => sine(100), s => sine(200), x => sine(10), } ! Seq { |ks k|  s |, |xx x|, }";
    let tree = parse_tree(doc_body);
    let doc = Doc {
        body: doc_body.to_owned(),
        tree,
    };
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));
    let mut errors = vec![];

    let mut actual = vec![];
    let mut g_beat = 0;
    while g_beat < 16 {
        let (_, hits) = eval_playable(
            &doc,
            &g_beat,
            Rc::clone(&buffered_file_source_cache),
            &mut errors,
        )
        .unwrap();
        let hit1 = hits
            .get(0)
            .map(|(key, dura, range)| (*key, dura.get(), range.start.character));
        let hit2 = hits
            .get(1)
            .map(|(key, dura, range)| (*key, dura.get(), range.start.character));
        if let Some((key1, _, _)) = hit1
            && hit2.map_or(true, |(key2, _, _)| key1 < key2)
        {
            actual.push((hit1, hit2));
        } else {
            actual.push((hit2, hit1));
        }
        g_beat += 1;
    }
    assert!(
        matches!(
            actual[..],
            [
                (Some(('k', 1, 65)), Some(('x', 1, 78))),
                (Some(('s', 1, 66)), Some(('x', 1, 79))),
                (None, None),
                (Some(('k', 1, 68)), Some(('x', 1, 81))),
                (Some(('x', 1, 78)), None),
                (Some(('x', 1, 79)), None),
                (Some(('s', 1, 72)), None),
                (Some(('x', 1, 81)), None),
                (Some(('k', 1, 65)), Some(('x', 1, 78))),
                (Some(('s', 1, 66)), Some(('x', 1, 79))),
                (None, None),
                (Some(('k', 1, 68)), Some(('x', 1, 81))),
                (Some(('x', 1, 78)), None),
                (Some(('x', 1, 79)), None),
                (Some(('s', 1, 72)), None),
                (Some(('x', 1, 81)), None),
            ]
        ),
        "{:?}",
        actual
    )
}
