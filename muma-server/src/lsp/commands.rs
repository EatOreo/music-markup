use std::cell::RefCell;
use std::rc::Rc;
use crate::NotifyTUI;
use crate::common::state::ServerState;
use crate::common::util::position_to_point;
use crate::sound_engine::file_manager::FileManagerCore;
use crate::sound_engine::semantics::Value;
use crate::sound_engine::semantics::eval;
use crate::sound_engine::value_store::ValueStore;
use color_eyre::eyre::{self, eyre};
use crossbeam_channel::Sender;
use lsp_types::ExecuteCommandParams;
use lsp_types::Position;
use lsp_types::Uri;
use strum::EnumIter;

#[derive(EnumIter, Clone, Copy, Debug, PartialEq)]
pub enum Commands {
    PlayInstrument,
}

pub fn execute_command(
    server_state: &ServerState,
    params: ExecuteCommandParams,
    tui_sender: &Sender<NotifyTUI>,
) -> color_eyre::Result<()> {
    // TODO: returning an error crashes the whole server, it should just log
    match Commands::try_from(params.command.as_str())? {
        Commands::PlayInstrument => {
            let mut args = params
                .arguments
                .ok_or_else(|| eyre!("no arguments given!"))?.into_iter();
            let uri: Uri = args
                .next()
                .ok_or_else(|| eyre!("missing uri argument!"))
                .and_then(|p| serde_json::from_value(p).map_err(color_eyre::Report::from))?;
            let pos: Position = args
                .next()
                .ok_or_else(|| eyre!("missing position argument!"))
                .and_then(|p| {
                    serde_json::from_value(p).map_err(color_eyre::Report::from)
                })?;
            let point = position_to_point(pos)?;
            let doc = server_state
                .docs
                .get(&uri)
                .ok_or_else(|| eyre!("doc with uri {} not in language server", uri))?;
            let play_node = doc
                .tree
                .root_node()
                .descendant_for_point_range(point, point)
                .ok_or_else(|| eyre!("nothing at position {}", point))?;
            // TODO: get the actual shared filemanager
            if let Ok(Value::Instrument(inst)) = eval(
                play_node,
                &doc.body,
                &0,
                &ValueStore::default(&Rc::new(RefCell::new(FileManagerCore::new()))),
                &mut vec![],
            ) {
                let _ = tui_sender.send(NotifyTUI::PlayInstrument(inst));
            } else {
                let _ = tui_sender.send(NotifyTUI::Log(
                    crate::Module::LSP,
                    format!("term is not an instrument"),
                ));
            };
        }
    }
    Ok(())
}

impl Into<String> for Commands {
    fn into(self) -> String {
        match self {
            Commands::PlayInstrument => "muma.play_instrument",
        }
        .to_owned()
    }
}
impl TryFrom<&str> for Commands {
    type Error = eyre::Report;
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value {
            "muma.play_instrument" => Ok(Commands::PlayInstrument),
            _ => Err(eyre!("\"{}\" is not an existing command", value)),
        }
    }
}

#[test]
fn command_to_and_from_string_correct() {
    for c in Commands::iter() {
        let str_rep: String = c.into();
        let back_to_c = Commands::try_from(str_rep.as_str()).unwrap();
        assert_eq!(back_to_c, c);
    }
}
