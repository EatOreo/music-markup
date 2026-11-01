mod common;
use crate::common::parse_tree;
use lsp_types::Uri;
use muma_server::{
    common::file_manager::FileManagerCore,
    sound_engine::{
        instrument::SourceBox,
        semantics::{Value, eval},
        value_store::ValueStore,
    },
};
use rodio::{Source, source::SineWave};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

fn gentle_sine(freq: f32) -> SourceBox {
    Box::new(SineWave::new(freq).amplify(0.08))
}

#[test]
fn eval_sequence() {
    let doc_body = "[ks k| hs ]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    assert!(matches!(
        eval(
            node,
            doc_body,
            &0,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap()
        ),
        Ok(Value::SeqSlice(_))
    ));
}

#[test]
fn eval_inst() {
    let doc_body = "Inst { s => sine(198) }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    assert!(matches!(
        eval(
            node,
            doc_body,
            &0,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap()
        ),
        Ok(Value::Instrument(_))
    ));
}

#[test]
fn eval_sine() {
    let doc_body = "sine(1000)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let Ok(Value::Source(_)) = eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic!("is not Sine value")
    };
}

#[test]
fn eval_sine_zero_arg_error() {
    let doc_body = "sine(0.0)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let Err(err) = eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic!("eval allows negative sine wave frequency")
    };
    assert!(err.iter().any(|(n, _)| n.start_position().column == 0));
}

#[test]
fn eval_sine_neg_arg_error() {
    let doc_body = "sine(-1)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let Err(err) = eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic!("eval allows negative sine wave frequency")
    };
    assert!(err.iter().any(|(n, _)| n.start_position().column == 0));
}

#[test]
fn eval_float() {
    let doc_body = "0";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let Ok(Value::Float(float)) = eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic!("is not Float value")
    };
    assert_eq!(float, 0.0);
}

#[test]
fn eval_float_decimal() {
    let doc_body = "15.2";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let Ok(Value::Float(float)) = eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic!("is not Float value")
    };
    assert_eq!(float, 15.2);
}

#[test]
fn eval_seq_application() {
    let doc_body = "Inst { k => sine(100) s => sine(200) } ! [ks k|  s ]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));

    const K: f32 = 0.015607226;
    assert_eq!(gentle_sine(100.).nth(15).unwrap(), K);
    const S: f32 = 0.030614676;
    assert_eq!(gentle_sine(200.).nth(15).unwrap(), S);

    let mut actual = vec![];
    let mut g_beat = 0;
    while g_beat < 8 {
        let Ok(Value::PlaySources(mut plays)) = eval(
            node,
            doc_body,
            &g_beat,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
        ) else {
            panic! {"should evaluate to Play value"}
        };
        let hit = plays.pop_front().map(|mut p| {
            (
                p.source.nth(15).unwrap(),
                p.duration.get(),
                p.document_range.start_point.column,
            )
        });
        actual.push(hit);
        g_beat += 1;
    }
    let Ok(Value::EmptyPlay) = eval(
        node,
        doc_body,
        &9,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic! {"should evaluate to EmptyPlay value"}
    };
    const EMPTY_PLAY: Option<(f32, u32, usize)> = Some((0.0, 0, 0)); // special value signaling EmptyPlay value
    actual.push(EMPTY_PLAY);
    assert!(
        matches!(
            actual[..],
            [
                Some((K, 1, 42)),
                Some((S, 1, 43)),
                None,
                Some((K, 1, 45)),
                None,
                None,
                Some((S, 1, 49)),
                None,
                EMPTY_PLAY
            ]
        ),
        "{:?}",
        actual
    )
}

#[test]
fn eval_seq_mix_application() {
    let doc_body =
        "Inst { k => sine(100), s => sine(200), x => sine(10) } ! Seq { [ks k|  s ]  [x_ x], }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));

    const K: f32 = 0.015607226;
    assert_eq!(gentle_sine(100.).nth(15).unwrap(), K);
    const S: f32 = 0.030614676;
    assert_eq!(gentle_sine(200.).nth(15).unwrap(), S);
    const X: f32 = 0.0015706955;
    assert_eq!(gentle_sine(10.).nth(15).unwrap(), X);

    let mut actual = vec![];
    let mut g_beat = 0;
    while g_beat < 8 {
        let Ok(Value::PlaySources(mut plays)) = eval(
            node,
            doc_body,
            &g_beat,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
        ) else {
            panic! {"should evaluate to Play value"}
        };
        let hit1 = plays.pop_front().map(|mut p| {
            (
                p.source.nth(15).unwrap(),
                p.duration.get(),
                p.document_range.start_point.column,
            )
        });
        let hit2 = plays.pop_front().map(|mut p| {
            (
                p.source.nth(15).unwrap(),
                p.duration.get(),
                p.document_range.start_point.column,
            )
        });
        if let Some((_, _, col1)) = hit1
            && hit2.map_or(true, |(_, _, col2)| col1 < col2)
        {
            actual.push((hit1, hit2));
        } else {
            actual.push((hit2, hit1));
        }
        g_beat += 1;
    }
    let Ok(Value::EmptyPlay) = eval(
        node,
        doc_body,
        &9,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic! {"should evaluate to Play value"}
    };
    const EMPTY_PLAY: Option<(f32, u32, usize)> = Some((0.0, 0, 0)); // special value signaling EmptyPlay value
    actual.push((EMPTY_PLAY, EMPTY_PLAY));
    assert!(
        matches!(
            actual[..],
            [
                (Some((K, 1, 64)), Some((X, 2, 77))),
                (Some((S, 1, 65)), None),
                (None, None),
                (Some((K, 1, 67)), Some((X, 1, 80))),
                (None, None),
                (None, None),
                (Some((S, 1, 71)), None),
                (None, None),
                (EMPTY_PLAY, EMPTY_PLAY)
            ]
        ),
        "{:?}",
        actual
    )
}

#[test]
fn eval_seq_application_with_playtime_error() {
    let doc_body = "Inst { x => sine(10) } ! [x  x|xxx]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));

    const X: f32 = 0.0015706955;
    assert_eq!(gentle_sine(10.).nth(15).unwrap(), X);

    let mut actual = vec![];
    let mut g_beat = 0;
    while g_beat < 8 {
        match eval(
            node,
            doc_body,
            &g_beat,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
        ) {
            Ok(Value::PlaySources(mut plays)) => {
                let hit = plays.pop_front().map(|mut p| {
                    Ok((
                        p.source.nth(15).unwrap(),
                        p.duration.get(),
                        p.document_range.start_point.column,
                    ))
                });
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
                Some(Ok((X, 1, 26))),
                None,
                None,
                Some(Ok((X, 1, 29))),
                Some(Ok((X, 1, 31))),
                Some(Ok((X, 1, 32))),
                Some(Ok((X, 1, 33))),
                Some(Err(25)),
            ]
        ),
        "{:?}",
        actual
    )
}

#[test]
fn eval_seq_application_sustain() {
    let doc_body = "Inst { x => sine(100), } ! [x x_|x__ |x___]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));

    let Value::PlaySources(firsts) = eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    )
    .unwrap() else {
        panic!("should evaluate to Play value");
    };
    assert_eq!(firsts.len(), 1);
    assert_eq!(
        firsts.front().unwrap().document_range.start_point.column,
        28
    );
    assert_eq!(firsts.front().unwrap().duration.get(), 1);
    let Value::PlaySources(seconds) = eval(
        node,
        doc_body,
        &2,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    )
    .unwrap() else {
        panic!("should evaluate to Play value");
    };
    assert_eq!(seconds.len(), 1);
    assert_eq!(
        seconds.front().unwrap().document_range.start_point.column,
        30
    );
    assert_eq!(seconds.front().unwrap().duration.get(), 2);
    let Value::PlaySources(thirds) = eval(
        node,
        doc_body,
        &4,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    )
    .unwrap() else {
        panic!("should evaluate to Play value");
    };
    assert_eq!(thirds.len(), 1);
    assert_eq!(
        thirds.front().unwrap().document_range.start_point.column,
        33
    );
    assert_eq!(thirds.front().unwrap().duration.get(), 3);
    let Value::PlaySources(fourths) = eval(
        node,
        doc_body,
        &8,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    )
    .unwrap() else {
        panic!("should evaluate to Play value");
    };
    assert_eq!(fourths.len(), 1);
    assert_eq!(
        fourths.front().unwrap().document_range.start_point.column,
        38
    );
    assert_eq!(fourths.front().unwrap().duration.get(), 4);
}

#[test]
fn eval_sine_playtime_err() {
    let doc_body = "sine(0)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    assert!(matches!(
        eval(
            node,
            doc_body,
            &0,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap()
        ),
        Err(_)
    ));
}

#[test]
fn eval_sine_playtime_err_() {
    let doc_body = "sine(-1.0)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    assert!(matches!(
        eval(
            node,
            doc_body,
            &0,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap()
        ),
        Err(_)
    ));
}

#[test]
fn eval_sine_with_ext() {
    let doc_body = "sine(100.0).amplify(0.5)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    assert!(matches!(
        eval(
            node,
            doc_body,
            &0,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap()
        ),
        Ok(Value::Source(_))
    ));
}

#[test]
fn eval_sine_with_multi_ext() {
    let doc_body = "sine(100.0).amplify(0.05).skip_secs(1)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    assert!(matches!(
        eval(
            node,
            doc_body,
            &0,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap()
        ),
        Ok(Value::Source(_))
    ));
}

#[test]
fn eval_sine_source() {
    let doc_body = "sine(67.67)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    match eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) {
        Ok(Value::Source(src)) => {
            let mut src = src;
            let mut exp_src = gentle_sine(67.67);
            assert_eq!(src.nth(0).unwrap(), exp_src.nth(0).unwrap());
            assert_eq!(src.nth(1).unwrap(), exp_src.nth(1).unwrap());
            assert_eq!(src.nth(100).unwrap(), exp_src.nth(100).unwrap());
            assert_eq!(src.nth(1283).unwrap(), exp_src.nth(1283).unwrap());
            assert_eq!(src.nth(1892).unwrap(), exp_src.nth(1892).unwrap());
        }
        _ => assert!(false),
    }
}

#[test]
fn eval_amplify_source() {
    let doc_body = "sine(67.67).amplify(1.06)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    match eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) {
        Ok(Value::Source(src)) => {
            let mut src = src;
            let mut exp_src = gentle_sine(67.67).amplify(1.06);
            assert_eq!(src.nth(0).unwrap(), exp_src.nth(0).unwrap());
            assert_eq!(src.nth(1).unwrap(), exp_src.nth(1).unwrap());
            assert_eq!(src.nth(689).unwrap(), exp_src.nth(689).unwrap());
            assert_eq!(src.nth(1112).unwrap(), exp_src.nth(1112).unwrap());
        }
        _ => assert!(false),
    }
}

#[test]
fn eval_skip_secs_source() {
    let doc_body = "sine(10).skip_secs(1.06)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    match eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) {
        Ok(Value::Source(src)) => {
            let mut src = src;
            let mut exp_src = gentle_sine(10.).skip_duration(Duration::from_secs_f32(1.06));
            assert_eq!(src.nth(0).unwrap(), exp_src.nth(0).unwrap());
            assert_eq!(src.nth(1).unwrap(), exp_src.nth(1).unwrap());
            assert_eq!(src.nth(689).unwrap(), exp_src.nth(689).unwrap());
            assert_eq!(src.nth(1112).unwrap(), exp_src.nth(1112).unwrap());
        }
        _ => assert!(false),
    }
}

#[test]
fn eval_reverb_source() {
    let doc_body = "sine(99.98).reverb(0.06, 1.2)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    match eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) {
        Ok(Value::Source(src)) => {
            let mut src = src;
            let mut exp_src = gentle_sine(99.98).reverb(Duration::from_secs_f32(0.06), 1.2);
            assert_eq!(src.nth(0).unwrap(), exp_src.nth(0).unwrap());
            assert_eq!(src.nth(1).unwrap(), exp_src.nth(1).unwrap());
            assert_eq!(src.nth(489).unwrap(), exp_src.nth(489).unwrap());
            assert_eq!(src.nth(1012).unwrap(), exp_src.nth(1012).unwrap());
        }
        _ => assert!(false),
    }
}

#[test]
fn eval_mix_source() {
    let doc_body = "sine(678).mix(sine(677))";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    match eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) {
        Ok(Value::Source(src)) => {
            let mut src = src;
            let mut exp_src = gentle_sine(678.).mix(gentle_sine(677.));
            assert_eq!(src.nth(0).unwrap(), exp_src.nth(0).unwrap());
            assert_eq!(src.nth(1).unwrap(), exp_src.nth(1).unwrap());
            assert_eq!(src.nth(489).unwrap(), exp_src.nth(489).unwrap());
            assert_eq!(src.nth(1012).unwrap(), exp_src.nth(1012).unwrap());
        }
        _ => assert!(false),
    }
}

#[test]
fn eval_mix_source_chained() {
    let doc_body = "sine(67).mix(sine(67)).mix(sine(120))";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    match eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) {
        Ok(Value::Source(src)) => {
            let mut src = src;
            let mut exp_src = gentle_sine(67.0)
                .mix(gentle_sine(67.))
                .mix(gentle_sine(120.));
            assert_eq!(src.nth(0).unwrap(), exp_src.nth(0).unwrap());
            assert_eq!(src.nth(1).unwrap(), exp_src.nth(1).unwrap());
            assert_eq!(src.nth(489).unwrap(), exp_src.nth(489).unwrap());
            assert_eq!(src.nth(1012).unwrap(), exp_src.nth(1012).unwrap());
        }
        _ => assert!(false),
    }
}

#[test]
fn eval_file_path() {
    let doc_body = "@bob_file.mp3";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let Ok(Value::FilePath(source_file_uri, file_path)) = eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic!("is not FilePath value")
    };
    assert_eq!(file_path, "bob_file.mp3");
    assert_eq!(
        source_file_uri.to_file_path().unwrap().file_name().unwrap(),
        "a.muma"
    );
}

#[test]
fn eval_plus_numbers() {
    let doc_body = "20 + 43.5";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let Ok(Value::Float(value)) = eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic!("is not FilePath value")
    };
    assert_eq!(value, 63.5);
}

#[test]
fn eval_mult_numbers() {
    let doc_body = "20.5 * 4 * 0.5";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let Ok(Value::Float(value)) = eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic!("is not FilePath value")
    };
    assert_eq!(value, 41.);
}

#[test]
fn eval_plus_mult_numbers() {
    let doc_body = "0.5 * 4 + 8";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let Ok(Value::Float(value)) = eval(
        node,
        doc_body,
        &0,
        &ValueStore::default(&mut file_manager),
        &mut vec![],
        &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
    ) else {
        panic!("is not FilePath value")
    };
    assert_eq!(value, 10.);
}

#[test]
fn eval_plus_sequence() {
    let doc_body = "[ab] + [cd] + [l_|f_]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let mut actual = vec![];
    for i in 0..8 {
        if let Ok(Value::SeqSlice(mut hits)) = eval(
            node,
            doc_body,
            &i,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
        ) {
            if let Some(hit) = hits.pop_back() {
                actual.push((
                    hit.key,
                    hit.document_range.start_point.column,
                    hit.duration.get(),
                ));
            }
        }
    }
    assert!(
        matches!(
            actual[..],
            [
                ('a', 1, 1),
                ('b', 2, 1),
                ('c', 8, 1),
                ('d', 9, 1),
                ('l', 15, 2),
                ('f', 18, 2),
            ]
        ),
        "{:?}",
        actual
    );
    assert!(matches!(
        eval(
            node,
            doc_body,
            &8,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap()
        ),
        Ok(Value::SeqOvershoot(8))
    ))
}

#[test]
fn eval_mult_sequence() {
    let doc_body = "[ab] * 2";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let mut file_manager = Arc::new(Mutex::new(FileManagerCore::new()));
    let mut actual = vec![];
    for i in 0..4 {
        if let Ok(Value::SeqSlice(mut hits)) = eval(
            node,
            doc_body,
            &i,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap(),
        ) {
            if let Some(hit) = hits.pop_back() {
                actual.push((
                    hit.key,
                    hit.document_range.start_point.column,
                    hit.duration.get(),
                ));
            }
        }
    }
    assert!(
        matches!(
            actual[..],
            [('a', 1, 1), ('b', 2, 1), ('a', 1, 1), ('b', 2, 1),]
        ),
        "{:?}",
        actual
    );
    assert!(matches!(
        eval(
            node,
            doc_body,
            &4,
            &ValueStore::default(&mut file_manager),
            &mut vec![],
            &"file:///tmp/a.muma".parse::<Uri>().unwrap()
        ),
        Ok(Value::SeqOvershoot(4))
    ))
}
