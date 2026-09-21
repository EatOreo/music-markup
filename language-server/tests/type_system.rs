mod common;
use crate::common::parse_tree;
use language_server::language::type_system::{Type, types};
use std::matches;

#[test]
fn test_sequence() {
    let doc_body = "|ks k| hs |";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut errors = vec![];

    if let Some(Type::Sequence(sig, keys)) = types(node, &mut errors, doc_body) {
        assert_eq!(sig, 4);
        assert_eq!(keys.iter().len(), 3);
        assert!(keys.contains(&'k'));
        assert!(keys.contains(&'s'));
        assert!(keys.contains(&'h'));
    } else {
        assert!(false);
    }
    assert!(errors.len() == 0);
}

#[test]
fn test_sequence_error() {
    let doc_body = "|ks k| hs|";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut errors = vec![];
    assert!(matches!(types(node, &mut errors, doc_body), None));
    assert!(errors.len() > 0);
}

#[test]
fn test_seq_mix() {
    let doc_body = "Seq {|ks kx| hs x|, |xxxxx|,}";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut errors = vec![];

    if let Some(Type::Sequence(sig, keys)) = types(node, &mut errors, doc_body) {
        assert_eq!(sig, 5);
        assert_eq!(keys.iter().len(), 4);
        assert!(keys.contains(&'k'));
        assert!(keys.contains(&'s'));
        assert!(keys.contains(&'h'));
        assert!(keys.contains(&'x'));
    } else {
        assert!(false);
    }
    assert!(errors.len() == 0);
}

#[test]
fn test_seq_mix_error() {
    let doc_body = "Seq {|ks kx|sx|, |xxxxx|,}";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut errors = vec![];
    assert!(matches!(types(node, &mut errors, doc_body), None));
    assert!(errors.len() > 0);
}

#[test]
fn test_instrument() {
    let doc_body = "Inst { x => sine(100), y => sine(200), }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut errors = vec![];

    if let Some(Type::Instrument(keys)) = types(node, &mut errors, doc_body) {
        assert_eq!(keys.iter().len(), 2);
        assert!(keys.contains(&'x'));
        assert!(keys.contains(&'y'));
    } else {
        assert!(false);
    }
    assert!(errors.len() == 0);
}

#[test]
fn test_instrument_error() {
    let doc_body = "Inst { x => sine(100), x => sine(200), }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut errors = vec![];
    assert!(matches!(types(node, &mut errors, doc_body), None));
    assert!(errors.len() > 0);
}

#[test]
fn test_playable() {
    let doc_body = "Inst { x => sine(100), y => sine(200), } ! |xxxx|";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut errors = vec![];
    assert!(matches!(
        types(node, &mut errors, doc_body),
        Some(Type::Playable)
    ));
    assert!(errors.len() == 0);
}

#[test]
fn test_playable_error() {
    let doc_body = "|xxxx| ! |yyyy|";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut errors = vec![];
    assert!(matches!(types(node, &mut errors, doc_body), None));
    assert!(errors.len() > 0);
}
