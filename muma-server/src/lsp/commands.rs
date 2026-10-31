use std::sync::Arc;
use crate::NotifyTUI;
use crate::common::file_manager::FileManager;
use crate::common::state::ServerState;
use crate::common::util::position_to_point;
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
    file_manager: &FileManager,
    tui_sender: &Sender<NotifyTUI>,
) -> color_eyre::Result<()> {
    // TODO: returning an error crashes the whole server, it should just log
    match Commands::try_from(params.command.as_str())? {
        Commands::PlayInstrument => {
            let mut args = params
                .arguments
                .ok_or_else(|| eyre!("no arguments given!"))?.into_iter();
            let uri: Uri = next_arg(&mut args, "uri")?;
            let start_pos: Position = next_arg(&mut args, "start position")?;
            let end_pos: Position = next_arg(&mut args, "end position")?;

            let start = position_to_point(start_pos)?;
            let end = position_to_point(end_pos)?;
            let doc = server_state
                .docs
                .get(&uri)
                .ok_or_else(|| eyre!("doc with uri {} not in language server", uri))?;
            let play_node = doc
                .tree
                .root_node()
                .descendant_for_point_range(start, end)
                .ok_or_else(|| eyre!("nothing at position {}", start))?;
            if let Ok(Value::Instrument(inst)) = eval(
                play_node,
                &doc.body,
                &0,
                &ValueStore::default(&Arc::clone(file_manager)),
                &mut vec![],
                &uri
            ) {
                let _ = tui_sender.send(NotifyTUI::PlayInstrument(inst));
            } else {
                let _ = tui_sender.send(NotifyTUI::Log(
                    crate::Module::LSP,
                    format!("term at {} - {} is not an instrument", start, end),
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

fn next_arg<T: serde::de::DeserializeOwned>(
    args: &mut impl Iterator<Item = serde_json::Value>,
    name: &str,
) -> eyre::Result<T> {
    let value = args
        .next()
        .ok_or_else(|| eyre!("missing {name} argument"))?;
    Ok(serde_json::from_value(value)?)
}

#[test]
fn command_to_and_from_string_correct() {
    for c in <Commands as strum::IntoEnumIterator>::iter() {
        let str_rep: String = c.into();
        let back_to_c = Commands::try_from(str_rep.as_str()).unwrap();
        assert_eq!(back_to_c, c);
    }
}
