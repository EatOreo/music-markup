mod common;
use crate::common::{gentle_sine, parse_tree};
use lsp_types::Uri;
use muma_server::{
    common::file_manager::FileManagerCore,
    language::{
        type_context::TypeContext,
        type_system::{Type, types},
    },
    sound_engine::{
        semantics::{Value, eval},
        value_store::ValueStore,
    },
};
use std::sync::{Arc, Mutex};

// tests that programs that are well typed also eval to a value

#[test]
fn playable_with_sequence_arithmetic() {
    let doc_body = "
Inst {
    a => sine(100.0)
    b => sine(200.0)
    z => sine(10)
}
! Seq {
  [a |b_]*2 + [  ]*(2+2)
  [zz|zz]*4
}
    ";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let typ = types(node, doc_body, &TypeContext::new()).unwrap();
    let playable_beats = match typ {
        Type::Playable(sig, len) => {
            assert_eq!(sig.0.get(), 2);
            assert_eq!(len.get(), 8);
            sig.0.get() * len.get()
        }
        _ => panic!("should be Playable: {typ}"),
    };
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    const A: f32 = 0.015607226;
    assert_eq!(gentle_sine(100.).nth(15).unwrap(), A);
    const B: f32 = 0.030614676;
    assert_eq!(gentle_sine(200.).nth(15).unwrap(), B);
    const Z: f32 = 0.0015706955;
    assert_eq!(gentle_sine(10.).nth(15).unwrap(), Z);
    let expected = [
        vec![(A, 7, 3, 1), (Z, 8, 3, 1)],
        vec![(Z, 8, 4, 1)],
        vec![(B, 7, 6, 2), (Z, 8, 6, 1)],
        vec![(Z, 8, 7, 1)],
        vec![(A, 7, 3, 1), (Z, 8, 3, 1)],
        vec![(Z, 8, 4, 1)],
        vec![(B, 7, 6, 2), (Z, 8, 6, 1)],
        vec![(Z, 8, 7, 1)],
        vec![(Z, 8, 3, 1)],
        vec![(Z, 8, 4, 1)],
        vec![(Z, 8, 6, 1)],
        vec![(Z, 8, 7, 1)],
        vec![(Z, 8, 3, 1)],
        vec![(Z, 8, 4, 1)],
        vec![(Z, 8, 6, 1)],
        vec![(Z, 8, 7, 1)],
    ];
    assert_eq!(playable_beats, 16);
    assert_eq!(expected.len(), playable_beats as usize);
    for i in 0..playable_beats {
        let Ok(Value::PlaySources(plays)) = eval(
            node,
            doc_body,
            &i,
            &ValueStore::new(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
        ) else {
            panic!("does not eval to PlaySources")
        };
        assert_eq!(plays.len(), expected[i as usize].len());
        for (s, row, col, dur) in &expected[i as usize] {
            assert!(
                plays
                    .iter()
                    .any(|p| p.document_range.start_point.row == *row
                        && p.document_range.start_point.column == *col
                        && p.duration.get() == *dur
                        && p.source.clone().nth(15).unwrap() == *s),
                "expected play not found at g_beat {i}"
            );
        }
    }
    assert!(matches!(
        eval(
            node,
            doc_body,
            &playable_beats,
            &ValueStore::new(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap()
        ),
        Ok(Value::PlayOvershoot)
    ))
}
