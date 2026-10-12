use dyn_clone::DynClone;
use rodio::{
    Decoder, Source, source::{SawtoothWave, SineWave},
};
use std::{
    collections::HashMap,
    fs::File,
    time::Duration,
};
use crate::sound_engine::file_manager::BufferedFile;


pub type SourceBox = Box<dyn CloneSource>;
pub trait CloneSource: DynClone + Source + Send + Sync + 'static {}
dyn_clone::clone_trait_object!(CloneSource); // TODO: without this dependency?
impl<T> CloneSource for T where T: Clone + Source + Send + Sync + 'static {}

impl Source for Box<dyn CloneSource> {
    fn current_span_len(&self) -> Option<usize> {
        (**self).current_span_len()
    }
    fn channels(&self) -> rodio::ChannelCount {
        (**self).channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        (**self).sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        (**self).total_duration()
    }
}

pub trait Instrument {
    fn play_key(&self, key: &char) -> SourceBox;
}

pub struct _DefaultKit {
    kick: BufferedFile,
    snare: BufferedFile,
    hihat: BufferedFile,
}

impl Instrument for _DefaultKit {
    fn play_key(&self, key: &char) -> SourceBox {
        match key {
            'k' => Box::new(self.kick.clone()),
            's' => Box::new(self.snare.clone()),
            'h' => Box::new(self.hihat.clone()),
            _ => Box::new(SineWave::new(440.0)),
        }
    }
}

impl _DefaultKit {
    pub fn _new() -> _DefaultKit {
        let kick_file = File::open("../samples/NY_PREKICK.wav").unwrap();
        let kick = Decoder::try_from(kick_file).unwrap().buffered();
        let snare_file = File::open("../samples/GSHS_SNR.wav").unwrap();
        let snare = Decoder::try_from(snare_file).unwrap().buffered();
        let hihat_file = File::open("../samples/AGSH_HAT_4.wav").unwrap();
        let hihat = Decoder::try_from(hihat_file).unwrap().buffered();

        _DefaultKit { kick, snare, hihat }
    }
}

#[derive(Clone)]
pub struct NodeInstrument {
    key_source_map: HashMap<char, SourceBox>,
}

impl<'a> NodeInstrument {
    pub fn new(key_source_map: HashMap<char, SourceBox>) -> Self {
        NodeInstrument { key_source_map }
    }
}

impl Instrument for NodeInstrument {
    fn play_key(&self, key: &char) -> SourceBox {
        if let Some(src) = self.key_source_map.get(key) {
            return Box::new(src.clone());
        }
        Box::new(SawtoothWave::new(120.0).amplify(0.01))
        // TODO: find nice error tone, it could be an argument whether it is silent
        // Box::new(Zero::new(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap()))
    }
}
