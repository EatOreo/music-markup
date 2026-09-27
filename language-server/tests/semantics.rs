mod common;
use crate::common::parse_tree;
use language_server::sound_engine::semantics::{Value, eval};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

#[test]
fn test_eval_sequence() {
    let doc_body = "|ks k| hs |";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));

    assert!(matches!(
        eval(node, doc_body, &0, &buffered_file_source_cache),
        Ok(Value::SeqSlice(_))
    ));
}

#[test]
fn test_eval_seq_application() {
    let doc_body = "Inst { k => sine(100), s => sine(200), } ! |ks k|  s |";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));

    let mut actual = vec![];
    let mut g_beat = 0;
    while g_beat < 16 {
        let Ok(Value::Play(_, key_hits)) = eval(
            node,
            doc_body,
            &g_beat,
            &buffered_file_source_cache,
        ) else {panic!{"should evaluate to Play value"}};
        let hit = key_hits.front()
            .map(|h| (h.key, h.duration.get(), h.document_range.start_point.column));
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
fn test_eval_seq_mix_application() {
    let doc_body =
        "Inst { k => sine(100), s => sine(200), x => sine(10), } ! Seq { |ks k|  s |, |xx x|, }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));

    let mut actual = vec![];
    let mut g_beat = 0;
    while g_beat < 16 {
        let Ok(Value::Play(_, key_hits)) = eval(
            node,
            doc_body,
            &g_beat,
            &buffered_file_source_cache,
        ) else {panic!{"should evaluate to Play value"}};
        let hit1 = key_hits.front()
            .map(|h| (h.key, h.duration.get(), h.document_range.start_point.column));
        let hit2 = key_hits.iter().nth(1)
            .map(|h| (h.key, h.duration.get(), h.document_range.start_point.column));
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
