mod common;
use crate::common::parse_tree;
use muma_server::language::language::{Beat, Term};

#[test]
fn lang_sequence() {
    let doc_body = "[ks k| h__]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();

    match term {
        Term::Sequence(seq) => {
            let bars: Vec<Beat> = seq
                .bars()
                .iter()
                .flat_map(|b| b.beats())
                .map(|b| b.hit(doc_body).unwrap())
                .collect();
            assert!(matches!(
                bars[..],
                [
                    Beat::Hit('k'),
                    Beat::Hit('s'),
                    Beat::Pause,
                    Beat::Hit('k'),
                    Beat::Pause,
                    Beat::Hit('h'),
                    Beat::Sustain,
                    Beat::Sustain
                ]
            ))
        }
        _ => assert!(matches!(term, Term::Sequence(_))),
    }
}
#[test]
fn lang_seq_mix() {
    let doc_body = "Seq { 
                // [ssss],
                [ks k| hs |  __],
                [hhhh],
            }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();

    match term {
        Term::SeqMix(seq_mix) => {
            let seq1: Term = seq_mix.seqs()[0].try_into().unwrap();
            match seq1 {
                Term::Sequence(seq1) => {
                    let bars: Vec<Beat> = seq1
                        .bars()
                        .iter()
                        .flat_map(|b| b.beats())
                        .map(|b| b.hit(doc_body).unwrap())
                        .collect();
                    assert!(matches!(
                        bars[..],
                        [
                            Beat::Hit('k'),
                            Beat::Hit('s'),
                            Beat::Pause,
                            Beat::Hit('k'),
                            Beat::Pause,
                            Beat::Hit('h'),
                            Beat::Hit('s'),
                            Beat::Pause,
                            Beat::Pause,
                            Beat::Pause,
                            Beat::Sustain,
                            Beat::Sustain,
                        ]
                    ))
                }
                _ => assert!(matches!(seq1, Term::Sequence(_))),
            }
            let seq2: Term = seq_mix.seqs()[1].try_into().unwrap();
            match seq2 {
                Term::Sequence(seq2) => {
                    let bars: Vec<Beat> = seq2
                        .bars()
                        .iter()
                        .flat_map(|b| b.beats())
                        .map(|b| b.hit(doc_body).unwrap())
                        .collect();
                    assert!(matches!(
                        bars[..],
                        [
                            Beat::Hit('h'),
                            Beat::Hit('h'),
                            Beat::Hit('h'),
                            Beat::Hit('h'),
                        ]
                    ))
                }
                _ => assert!(matches!(seq2, Term::Sequence(_))),
            }
        }
        _ => assert!(matches!(term, Term::Sequence(_))),
    }
}

#[test]
fn lang_inst() {
    let doc_body = "Inst { 
                k => file(@../samples/kick.wav)
                // c => file(@../samples/clap.wav)
                s => sine(440.0)
            }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();

    match term {
        Term::Instrument(inst) => {
            let kick = inst
                .keys()
                .into_iter()
                .find(|k| k.key(doc_body).unwrap() == 'k')
                .unwrap();
            assert_eq!(kick.key(doc_body).unwrap(), 'k');
            match Term::try_from(kick.source().unwrap()) {
                Ok(Term::FunctionApp(fun_app)) => match Term::try_from(fun_app.args().unwrap().all().pop().unwrap()).unwrap() {
                    Term::FilePath(file_path) => {
                        assert_eq!(file_path.path(doc_body).unwrap(), "../samples/kick.wav");
                    }
                    _ => assert!(false)
                },
                _ => assert!(false),
            }
            let snare = inst
                .keys()
                .into_iter()
                .find(|k| k.key(doc_body).unwrap() == 's')
                .unwrap();
            assert_eq!(snare.key(doc_body).unwrap(), 's');
            match Term::try_from(snare.source().unwrap()) {
                Ok(Term::FunctionApp(fun_app)) => match Term::try_from(fun_app.args().unwrap().all().pop().unwrap()) {
                    Ok(Term::Float(float)) => assert_eq!(float.value(doc_body).unwrap(), 440.0),
                    _ => assert!(false),
                },
                _ => assert!(false),
            }
        }
        _ => assert!(matches!(term, Term::Sequence(_))),
    }
}
#[test]
fn lang_seq_app_1() {
    let doc_body = "Inst { k => file(@kick.mp3), } ! [k   ]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();

    match term {
        Term::SeqApp(seq_app) => {
            assert!(matches!(
                seq_app.left().unwrap().try_into().unwrap(),
                Term::Instrument(_)
            ));
            assert!(matches!(
                seq_app.right().unwrap().try_into().unwrap(),
                Term::Sequence(_)
            ));
        }
        _ => assert!(matches!(term, Term::SeqApp(_))),
    }
}
#[test]
fn lang_seq_app_2() {
    let doc_body = "Inst {
                k => file(@kick.mp3)
                s => sine(440.0)
            }
            // apply sequence below
            ! Seq {
                [k   ],
                [hhhh|hhh ],
            }";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();

    match term {
        Term::SeqApp(seq_app) => {
            assert!(matches!(
                seq_app.left().unwrap().try_into().unwrap(),
                Term::Instrument(_)
            ));
            assert!(matches!(
                seq_app.right().unwrap().try_into().unwrap(),
                Term::SeqMix(_)
            ));
        }
        _ => assert!(matches!(term, Term::SeqApp(_))),
    }
}

#[test]
fn lang_file() {
    let doc_body = "file(@kick.mp3)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::FunctionApp(fun_app) => match Term::try_from(fun_app.args().unwrap().all().pop().unwrap()).unwrap() {
            Term::FilePath(file_path) => {
                assert_eq!(file_path.path(doc_body).unwrap(), "kick.mp3");
            }
            _ => assert!(false),
        },
        _ => assert!(matches!(term, Term::FunctionApp(_))),
    }
}

#[test]
fn lang_sine() {
    let doc_body = "sine(456.998)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::FunctionApp(fun_app) => match Term::try_from(fun_app.args().unwrap().all().pop().unwrap()) {
            Ok(Term::Float(float)) => assert_eq!(float.value(doc_body).unwrap(), 456.998),
            _ => assert!(false),
        },
        _ => assert!(matches!(term, Term::FunctionApp(_))),
    }
}

#[test]
fn lang_float() {
    let doc_body = "4";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 4.0),
        _ => assert!(false),
    }
}

#[test]
fn lang_float_decimal() {
    let doc_body = "400.1232";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 400.1232),
        _ => assert!(false),
    }
}

#[test]
fn lang_float_zero() {
    let doc_body = "0";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 0.0),
        _ => assert!(false),
    }
}

#[test]
fn lang_float_negative() {
    let doc_body = "-1.2";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), -1.2),
        _ => assert!(false),
    }
}

#[test]
fn lang_ext() {
    let doc_body = "file(@x).amplify(1.9)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::ExtApp(ext_app) => {
            assert!(matches!(
                Term::try_from(ext_app.caller().unwrap()).unwrap(),
                Term::FunctionApp(_)
            ));
            assert_eq!(ext_app.args().unwrap().all().len(), 1);
            match Term::try_from(ext_app.args().unwrap().at(0).unwrap()).unwrap() {
                Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 1.9),
                _ => assert!(false),
            }
        }
        _ => assert!(false),
    }
}

#[test]
fn lang_ext_weird_caller_and_argument() {
    let doc_body = "Inst {}.amplify(Seq {})";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::ExtApp(ext_app) => {
            assert!(matches!(
                Term::try_from(ext_app.caller().unwrap()).unwrap(),
                Term::Instrument(_)
            ));
            assert_eq!(ext_app.args().unwrap().all().len(), 1);
            assert!(matches!(
                Term::try_from(ext_app.args().unwrap().at(0).unwrap()).unwrap(),
                Term::SeqMix(_)
            ));
        }
        _ => assert!(false),
    }
}

#[test]
fn lang_ext_weird_caller_and_argument_2() {
    let doc_body = "1.1.amplify(1.2)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::ExtApp(ext_app) => {
            match Term::try_from(ext_app.caller().unwrap()).unwrap() {
                Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 1.1),
                _ => assert!(false),
            }
            assert_eq!(ext_app.args().unwrap().all().len(), 1);
            match Term::try_from(ext_app.args().unwrap().at(0).unwrap()).unwrap() {
                Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 1.2),
                _ => assert!(false),
            }
        }
        _ => assert!(false),
    }
}

#[test]
fn lang_ext_empty_args() {
    let doc_body = "sine(1).amplify()";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::ExtApp(ext_app) => {
            assert!(matches!(
                Term::try_from(ext_app.caller().unwrap()).unwrap(),
                Term::FunctionApp(_)
            ));
            assert!(matches!(ext_app.args(), None));
        }
        _ => assert!(false),
    }
}

#[test]
fn lang_ext_multiple_args() {
    let doc_body = "sine(1).amplify(1.0, 2000.01, Inst {})";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::ExtApp(ext_app) => {
            assert!(matches!(
                Term::try_from(ext_app.caller().unwrap()).unwrap(),
                Term::FunctionApp(_)
            ));
            assert_eq!(ext_app.args().unwrap().all().len(), 3);
            match Term::try_from(ext_app.args().unwrap().at(0).unwrap()).unwrap() {
                Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 1.0),
                _ => assert!(false),
            }
            match Term::try_from(ext_app.args().unwrap().at(1).unwrap()).unwrap() {
                Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 2000.01),
                _ => assert!(false),
            }
            match Term::try_from(ext_app.args().unwrap().at(2).unwrap()).unwrap() {
                Term::Instrument(inst) => assert_eq!(inst.keys().len(), 0),
                _ => assert!(false),
            }
        }
        _ => assert!(false),
    }
}

#[test]
fn lang_ext_chained() {
    let doc_body = "file(@x).amplify(1.9).reverb(1,2)";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::ExtApp(ext_app) => {
            match Term::try_from(ext_app.caller().unwrap()).unwrap() {
                Term::ExtApp(ext_app) => {
                    assert!(matches!(
                        Term::try_from(ext_app.caller().unwrap()).unwrap(),
                        Term::FunctionApp(_)
                    ));
                    assert_eq!(ext_app.args().unwrap().all().len(), 1);
                    match Term::try_from(ext_app.args().unwrap().at(0).unwrap()).unwrap() {
                        Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 1.9),
                        _ => assert!(false),
                    }
                }
                _ => assert!(false),
            }
            assert_eq!(ext_app.args().unwrap().all().len(), 2);
            match Term::try_from(ext_app.args().unwrap().at(0).unwrap()).unwrap() {
                Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 1.0),
                _ => assert!(false),
            }
            match Term::try_from(ext_app.args().unwrap().at(1).unwrap()).unwrap() {
                Term::Float(float) => assert_eq!(float.value(doc_body).unwrap(), 2.0),
                _ => assert!(false),
            }
        }
        _ => assert!(false),
    }
}

#[test]
fn lang_file_path2() {
    let doc_body = "@/path_to/file.txt";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::FilePath(file_path) => assert_eq!(file_path.path(doc_body).unwrap(), "/path_to/file.txt"),
        _ => assert!(false),
    }
}

#[test]
fn lang_file_path() {
    let doc_body = "@file.txt";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();
    match term {
        Term::FilePath(file_path) => assert_eq!(file_path.path(doc_body).unwrap(), "file.txt"),
        _ => assert!(false),
    }
}

#[test]
fn lang_plus_op_1() {
    let doc_body = "1.0 + 2";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();

    match term {
        Term::PlusOp(plus) => {
            assert!(matches!(
                plus.left().unwrap().try_into().unwrap(),
                Term::Float(_)
            ));
            assert!(matches!(
                plus.right().unwrap().try_into().unwrap(),
                Term::Float(_)
            ));
        }
        _ => assert!(matches!(term, Term::SeqApp(_))),
    }
}

#[test]
fn lang_plus_op_2() {
    let doc_body = "[000|111] + [a__]";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();

    match term {
        Term::PlusOp(plus) => {
            assert!(matches!(
                plus.left().unwrap().try_into().unwrap(),
                Term::Sequence(_)
            ));
            assert!(matches!(
                plus.right().unwrap().try_into().unwrap(),
                Term::Sequence(_)
            ));
        }
        _ => assert!(matches!(term, Term::SeqApp(_))),
    }
}

#[test]
fn lang_mult_op_1() {
    let doc_body = "1.0 * 2";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();

    match term {
        Term::MultOp(mult) => {
            assert!(matches!(
                mult.left().unwrap().try_into().unwrap(),
                Term::Float(_)
            ));
            assert!(matches!(
                mult.right().unwrap().try_into().unwrap(),
                Term::Float(_)
            ));
        }
        _ => assert!(matches!(term, Term::SeqApp(_))),
    }
}

#[test]
fn lang_mult_op_2() {
    let doc_body = "[bob] * 2";
    let tree = parse_tree(doc_body);
    let node = tree.root_node().named_child(0).unwrap();
    let term: Term = node.try_into().unwrap();

    match term {
        Term::MultOp(mult) => {
            assert!(matches!(
                mult.left().unwrap().try_into().unwrap(),
                Term::Sequence(_)
            ));
            assert!(matches!(
                mult.right().unwrap().try_into().unwrap(),
                Term::Float(_)
            ));
        }
        _ => assert!(matches!(term, Term::SeqApp(_))),
    }
}