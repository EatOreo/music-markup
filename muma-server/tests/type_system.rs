mod common;
use crate::common::parse_tree;
use muma_server::language::{
    type_context::TypeContext,
    type_system::{Sig, Type, types},
};
use std::{matches, num::NonZero};

#[test]
fn type_sequence() {
    let doc_body = "[ks k| hs_|    ]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();

    if let Ok(Type::Sequence(sig, len, keys)) = types(node, doc_body, &TypeContext::new()) {
        assert_eq!(sig, Sig(NonZero::new(4).unwrap()));
        assert_eq!(len.get(), 3);
        assert_eq!(keys.iter().len(), 3);
        assert!(keys.contains(&'k'));
        assert!(keys.contains(&'s'));
        assert!(keys.contains(&'h'));
    } else {
        assert!(false);
    }
}

#[test]
fn type_sequence_time_signature_error() {
    let doc_body = "[ks k| hs]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body, &TypeContext::new()) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 6));
    } else {
        assert!(false);
    }
}

#[test]
fn type_sequence_floating_sustain_error() {
    let doc_body = "[x___| __ ]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body, &TypeContext::new()) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 7));
    } else {
        assert!(false);
    }
}

#[test]
fn type_seq_mix() {
    let doc_body = "Seq {[ks kx| hs x] [xxxxx] * 2}";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();

    if let Ok(Type::Sequence(sig, len, keys)) = types(node, doc_body, &TypeContext::new()) {
        assert_eq!(sig, Sig(NonZero::new(5).unwrap()));
        assert_eq!(len.get(), 2);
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
fn type_seq_mix_error_time_signature_error() {
    let doc_body = "Seq {[ks kx|sx___]  [xxxx]}";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body, &TypeContext::new()) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 20));
    } else {
        assert!(false);
    }
}

#[test]
fn type_instrument() {
    let doc_body = "Inst { x => sine(100), y => sine(200) }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();

    if let Ok(Type::Instrument(keys)) = types(node, doc_body, &TypeContext::new()) {
        assert_eq!(keys.iter().len(), 2);
        assert!(keys.contains(&'x'));
        assert!(keys.contains(&'y'));
    } else {
        assert!(false);
    }
}

#[test]
fn type_instrument_error() {
    let doc_body = "Inst { x => sine(100) x => sine(200) }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body, &TypeContext::new()) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 22));
    } else {
        assert!(false);
    }
}

#[test]
fn type_playable() {
    let doc_body = "Inst { x => sine(100), y => sine(200) } ! [xxxx]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::Playable(Sig(sig), len)) if sig.get() == 4 && len.get() == 1
    ));
}

#[test]
fn type_playable_error() {
    let doc_body = "[xxxx] ! [yyyy]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body, &TypeContext::new()) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 0));
    } else {
        assert!(false);
    }
}

#[test]
fn type_playable_hit_key_not_in_inst_error() {
    let doc_body = "Inst { x => sine(100) } ! [x y ]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body, &TypeContext::new()) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 29));
    } else {
        assert!(false);
    }
}

#[test]
fn type_file() {
    let doc_body = "file(@../files/bob.mp3)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::Source)
    ));
}

#[test]
fn type_sine() {
    let doc_body = "sine(199)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::Source)
    ));
}

#[test]
fn type_float() {
    let doc_body = "67";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::ConstFloat(67.0))
    ));
}

#[test]
fn type_ext() {
    let doc_body = "sine(100).amplify(10)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::Source)
    ));
}

#[test]
fn type_ext_err_missing_args() {
    let doc_body = "sine(100).amplify()";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Err(_)
    ));
}

#[test]
fn type_ext_err_too_many_args() {
    let doc_body = "sine(100).amplify(1, 2)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Err(err) = types(node, doc_body, &TypeContext::new()) {
        assert!(err.iter().any(|(n, _)| n.start_position().column == 21));
    } else {
        assert!(false);
    }
}

#[test]
fn type_ext_err_non_existing() {
    let doc_body = "1.0.amplify(sine(100.0))";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Err(_)
    ));
}

#[test]
fn type_ext_chained() {
    let doc_body = "sine(100).amplify(10.0).skip_secs(0.01).reverb(0.1, 19)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::Source)
    ));
}

#[test]
fn type_big() {
    let doc_body = "
        Inst { 
            x => sine(100)
                .reverb(10, 6.3)
                .amplify(0.1)
            y => sine(200.9).skip_secs(5.31)
            // y => sine(300)
        } 
        ! Seq {
            [x__| y ]
            [   |x_x]
            [  y] * 2
        }
    ";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::Playable(Sig(sig), len)) if sig.get() == 3 && len.get() == 2 
    ));
}

#[test]
fn type_inst_with_exts() {
    let doc_body = "
        Inst { 
            x => sine(100).reverb(10, 6.3).amplify(0.1)
            y => sine(200.9).skip_secs(5.31)
            z => sine(300)
        } 
    ";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    if let Ok(Type::Instrument(keys)) = types(node, doc_body, &TypeContext::new()) {
        assert_eq!(keys.iter().len(), 3);
        assert!(keys.contains(&'x'));
        assert!(keys.contains(&'y'));
        assert!(keys.contains(&'z'));
    } else {
        assert!(false);
    }
}

#[test]
fn type_file_path() {
    let doc_body = "@./bob.mp3";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::FilePath)
    ));
}

#[test]
fn type_number_plus() {
    let doc_body = "1 + 2 + 3.0";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::ConstFloat(6.))
    ));
}

#[test]
fn type_number_mult() {
    let doc_body = "1 * 1";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::ConstFloat(1.))
    ));
}

#[test]
fn type_number_plus_mult() {
    let doc_body = "2 * 2 + 5";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::ConstFloat(9.))
    ));
}

#[test]
fn type_seq_plus() {
    let doc_body = "[2 ] + [3 |2_]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::Sequence(Sig(sig), len, _)) if sig.get() == 2 && len.get() == 3
    ));
}

#[test]
fn type_seq_mix_plus() {
    let doc_body = "[2 ] + Seq{ [3 ] [2_] } ";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::Sequence(Sig(sig), len, _)) if sig.get() == 2 && len.get() == 2 
    ));
}

#[test]
fn type_seq_plus_sig_error() {
    let doc_body = "[1 ] + [2]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Err(_)
    ));
}

#[test]
fn type_seq_mult() {
    let doc_body = "[2  |a_ ] * 9";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::Sequence(Sig(sig), len, _)) if sig.get() == 3 && len.get() == 18
    ));
}

#[test]
fn type_seq_mult_2() {
    let doc_body = "2 * [2| | ]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    assert!(matches!(
        types(node, doc_body, &TypeContext::new()),
        Ok(Type::Sequence(Sig(sig), len, _)) if sig.get() == 1 && len.get() == 6 
    ));
}
