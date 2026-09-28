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
fn test_eval_inst() {
    let doc_body = "Inst { s => sine(198), }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));
    assert!(matches!(
        eval(node, doc_body, &0, &buffered_file_source_cache),
        Ok(Value::Instrument(_))
    ));
}

#[test]
fn test_eval_sine() {
    let doc_body = "sine(1000)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));
    let Ok(Value::Sine(sine)) = eval(node, doc_body, &0, &buffered_file_source_cache) else {
        panic!("is not Sine value")
    };
    assert_eq!(sine, 1000.0);
}

#[test]
fn test_eval_sine_zero_arg_error() {
    let doc_body = "sine(0.0)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));
    let Err(err) = eval(node, doc_body, &0, &buffered_file_source_cache) else {
        panic!("eval allows negative sine wave frequency")
    };
    assert!(err.iter().any(|(n, _)| n.start_position().column == 5));
}

#[test]
fn test_eval_sine_neg_arg_error() {
    let doc_body = "sine(-1)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));
    let Err(err) = eval(node, doc_body, &0, &buffered_file_source_cache) else {
        panic!("eval allows negative sine wave frequency")
    };
    assert!(err.iter().any(|(n, _)| n.start_position().column == 5));
}

#[test]
fn test_eval_float() {
    let doc_body = "0";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));
    let Ok(Value::Float(float)) = eval(node, doc_body, &0, &buffered_file_source_cache) else {
        panic!("is not Float value")
    };
    assert_eq!(float, 0.0);
}

#[test]
fn test_eval_float_decimal() {
    let doc_body = "15.2";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));
    let Ok(Value::Float(float)) = eval(node, doc_body, &0, &buffered_file_source_cache) else {
        panic!("is not Float value")
    };
    assert_eq!(float, 15.2);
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
        let Ok(Value::Play(_, key_hits)) =
            eval(node, doc_body, &g_beat, &buffered_file_source_cache)
        else {
            panic! {"should evaluate to Play value"}
        };
        let hit = key_hits
            .front()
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
        "Inst { k => sine(100), s => sine(200), x => sine(10), } ! Seq { |ks k|  s |, |x_ x|, }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));

    let mut actual = vec![];
    let mut g_beat = 0;
    while g_beat < 16 {
        let Ok(Value::Play(_, key_hits)) =
            eval(node, doc_body, &g_beat, &buffered_file_source_cache)
        else {
            panic! {"should evaluate to Play value"}
        };
        let hit1 = key_hits
            .front()
            .map(|h| (h.key, h.duration.get(), h.document_range.start_point.column));
        let hit2 = key_hits
            .iter()
            .nth(1)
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
                (Some(('k', 1, 65)), Some(('x', 2, 78))),
                (Some(('s', 1, 66)), None),
                (None, None),
                (Some(('k', 1, 68)), Some(('x', 1, 81))),
                (Some(('x', 2, 78)), None),
                (None, None),
                (Some(('s', 1, 72)), None),
                (Some(('x', 1, 81)), None),
                (Some(('k', 1, 65)), Some(('x', 2, 78))),
                (Some(('s', 1, 66)), None),
                (None, None),
                (Some(('k', 1, 68)), Some(('x', 1, 81))),
                (Some(('x', 2, 78)), None),
                (None, None),
                (Some(('s', 1, 72)), None),
                (Some(('x', 1, 81)), None),
            ]
        ),
        "{:?}",
        actual
    )
}

#[test]
fn test_eval_seq_application_with_playtime_error() {
    let doc_body = "Inst { x => sine(100), } ! |x  x|xxx|";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));

    let mut actual = vec![];
    let mut g_beat = 0;
    while g_beat < 8 {
        match eval(node, doc_body, &g_beat, &buffered_file_source_cache) {
            Ok(Value::Play(_, key_hits)) => {
                let hit = key_hits
                    .front()
                    .map(|h| Ok((h.key, h.duration.get(), h.document_range.start_point.column)));
                actual.push(hit);
            }
            Err(err) => actual.push(
                err.iter()
                    .next()
                    .map(|(n, _)| Err(n.start_position().column)),
            ),
            _ => panic!("should evaluate to Play value or error"),
        }
        g_beat += 1;
    }
    assert!(
        matches!(
            actual[..],
            [
                Some(Ok(('x', 1, 28))),
                None,
                None,
                Some(Ok(('x', 1, 31))),
                Some(Ok(('x', 1, 33))),
                Some(Ok(('x', 1, 34))),
                Some(Ok(('x', 1, 35))),
                Some(Err(27)),
            ]
        ),
        "{:?}",
        actual
    )
}

#[test]
fn test_eval_seq_application_sustain() {
    let doc_body = "Inst { x => sine(100), } ! |x x_|x__ |x___|";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let buffered_file_source_cache = Rc::new(RefCell::new(HashMap::new()));

    let Value::Play(_, firsts) = eval(node, doc_body, &0, &buffered_file_source_cache).unwrap()
    else {
        panic!("should evaluate to Play value");
    };
    assert_eq!(firsts.len(), 1);
    assert_eq!(
        firsts.front().unwrap().document_range.start_point.column,
        28
    );
    assert_eq!(firsts.front().unwrap().duration.get(), 1);
    let Value::Play(_, seconds) = eval(node, doc_body, &2, &buffered_file_source_cache).unwrap()
    else {
        panic!("should evaluate to Play value");
    };
    assert_eq!(seconds.len(), 1);
    assert_eq!(
        seconds.front().unwrap().document_range.start_point.column,
        30
    );
    assert_eq!(seconds.front().unwrap().duration.get(), 2);
    let Value::Play(_, thirds) = eval(node, doc_body, &4, &buffered_file_source_cache).unwrap()
    else {
        panic!("should evaluate to Play value");
    };
    assert_eq!(thirds.len(), 1);
    assert_eq!(
        thirds.front().unwrap().document_range.start_point.column,
        33
    );
    assert_eq!(thirds.front().unwrap().duration.get(), 3);
    let Value::Play(_, fourths) = eval(node, doc_body, &8, &buffered_file_source_cache).unwrap()
    else {
        panic!("should evaluate to Play value");
    };
    assert_eq!(fourths.len(), 1);
    assert_eq!(
        fourths.front().unwrap().document_range.start_point.column,
        38
    );
    assert_eq!(fourths.front().unwrap().duration.get(), 4);
}
