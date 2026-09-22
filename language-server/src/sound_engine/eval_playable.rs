use core::panic;
use std::{num::NonZero, vec};
use lsp_types::Range;
use tree_sitter::Node;
use crate::{
    language::{
        language::Term,
        type_system::{Type, types},
    },
    common::{state::Doc, util::point_to_position},
    sound_engine::instrument::{BufferedFileCache, NodeInstrument},
};

// TODO: think about which terms are values? and how should the sound engine evaluate to these? partially every beat?
// The global beat (g_beat) has an effect on evaluation on terms but still all well typed terms should evaluate to a value
pub enum _Value {
    Play(NodeInstrument, Vec<(char, NonZero<u32>, Range)>),
    SeqSlice(Vec<(char, NonZero<u32>, Range)>), // the slice of a sequence which is playing at the global beat
    Instrument(NodeInstrument),
}

// TODO: replace with one big recursive eval function that returns a Value ^^ (considering the g_beat so it is partial)

pub fn eval_playable<'a>(
    doc: &'a Doc,
    g_beat: &u32,
    buffered_file_source_cache: BufferedFileCache,
    errors: &mut Vec<(Node<'a>, String)>,
) -> Option<(NodeInstrument, Vec<(char, NonZero<u32>, Range)>)> { // TODO: make struct for return vector, and return result not option
    let node = doc.tree.root_node().named_child(0)?;
    let Type::Playable = types(node, &mut vec![], &doc.body)? else { 
        errors.push((node, "can only play terms of type Playable".to_owned()));
        return None;
    };
    if let Term::SeqApp(seq_app) = Term::from(node) {
        let inst = NodeInstrument::try_make(
            seq_app.left(),
            &doc.body,
            buffered_file_source_cache,
            errors,
        )?;

        let mut plays = vec![];
        eval_seq(seq_app.right(), g_beat, &doc.body, &mut plays);
        Some((inst, plays))
    } else {
        errors.push((node, "playing is only implemented for Sequence Applications".to_owned()));
        None
    }
}

// takes seq nodewrap(or seq_mix) (right side) returns all keys (nodes) played and how long
fn eval_seq<'a>(node: Node<'a>, g_beat: &u32, doc_body: &str, plays: &mut Vec<(char, NonZero<u32>, Range)>) {
    match Term::from(node) {
        Term::Sequence(seq) => {
            if let Some(play) = seq.bar(0).and_then(|b| {
                let sig: u32 = b.beats().len().try_into().ok()?;
                let bars = seq.bars();
                let len: u32 = bars.len().try_into().ok()?;
                let bar = g_beat % (len * sig) / sig;
                let _beat = g_beat % sig;
                let beat = seq.bar(bar).and_then(|b| b.beat(_beat))?;

                let key = beat.hit(doc_body)?;
                Some((
                    key,
                    NonZero::new(1)?, // fraction of beat the node is played
                    Range::new(
                        point_to_position(beat.node.start_position()).ok()?,
                        point_to_position(beat.node.end_position()).ok()?,
                    ),
                ))
            }) {
                plays.push(play);
            }
        }
        Term::SeqMix(seq_mix) => {
            for s in seq_mix.seqs() {
                eval_seq(s, g_beat, doc_body, plays);
            }
        }
        _ => panic!("assuming well typed program this should never happen"),
    }
}