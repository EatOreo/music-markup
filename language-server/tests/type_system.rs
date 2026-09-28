mod common;
use crate::common::parse_tree;
use language_server::language::type_system::{Type, types};
use std::matches;

#[test]
fn test_sequence() {
    let doc_body = "|ks k| hs_|";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();

    if let Ok(Type::Sequence(sig, keys)) = types(node, doc_body) {
        assert_eq!(sig, 4);
        assert_eq!(keys.iter().len(), 3);
        assert!(keys.contains(&'k'));
        assert!(keys.contains(&'s'));
        assert!(keys.contains(&'h'));
    } else {
        assert!(false);
    }
}

#[test]
fn test_sequence_time_signature_error() {
    let doc_body = "|ks k| hs|";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 6));
    } else {
        assert!(false);
    }
}

#[test]
fn test_sequence_floating_sustain_error() {
    let doc_body = "|x___| __ |";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 7));
    } else {
        assert!(false);
    }
}

#[test]
fn test_seq_mix() {
    let doc_body = "Seq {|ks kx| hs x|, |xxxxx|,}";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();

    if let Ok(Type::Sequence(sig, keys)) = types(node, doc_body) {
        assert_eq!(sig, 5);
        assert_eq!(keys.iter().len(), 4);
        assert!(keys.contains(&'k'));
        assert!(keys.contains(&'s'));
        assert!(keys.contains(&'h'));
        assert!(keys.contains(&'x'));
    } else {
        assert!(false);
    }
}

#[test]
fn test_seq_mix_error_time_signature_error() {
    let doc_body = "Seq {|ks kx|sx___|, |xxxx|,}";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 20));
    } else {
        assert!(false);
    }
}

#[test]
fn test_instrument() {
    let doc_body = "Inst { x => sine(100), y => sine(200), }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();

    if let Ok(Type::Instrument(keys)) = types(node, doc_body) {
        assert_eq!(keys.iter().len(), 2);
        assert!(keys.contains(&'x'));
        assert!(keys.contains(&'y'));
    } else {
        assert!(false);
    }
}

#[test]
fn test_instrument_error() {
    let doc_body = "Inst { x => sine(100), x => sine(200), }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 23));
    } else {
        assert!(false);
    }
}

#[test]
fn test_playable() {
    let doc_body = "Inst { x => sine(100), y => sine(200), } ! |xxxx|";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body),
        Ok(Type::Playable)
    ));
}

#[test]
fn test_playable_error() {
    let doc_body = "|xxxx| ! |yyyy|";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 0));
    } else {
        assert!(false);
    }
}

#[test]
fn test_playable_hit_key_not_in_inst_error() {
    let doc_body = "Inst { x => sine(100), } ! |x y |";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 30));
    } else {
        assert!(false);
    }
}

#[test]
fn test_file() {
    let doc_body = "file(../files/bob.mp3)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body),
        Ok(Type::Source)
    ));
}

#[test]
fn test_sine() {
    let doc_body = "sine(199)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body),
        Ok(Type::Source)
    ));
}

#[test]
fn test_float() {
    let doc_body = "67";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body),
        Ok(Type::Float)
    ));
}