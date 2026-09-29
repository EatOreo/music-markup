use dyn_clone::DynClone;
use rodio::{
    Decoder, Source,
    source::{Buffered, SineWave},
};
use std::{collections::HashMap, fs::File, io::BufReader};

pub type BufferedFile = Buffered<Decoder<BufReader<File>>>;
pub type BufferedFileCache = HashMap<String, BufferedFile>;
pub type SourceBox = Box<dyn Source + Send + 'static>;

pub trait DynCloneSource: DynClone + Source + Send + 'static {}
dyn_clone::clone_trait_object!(DynCloneSource);
impl<T> DynCloneSource for T where T: Clone + Source + Send + 'static{}

#[derive(Clone)]
pub struct DynSourceContainer { // TODO: can this be achieved without the struct (and dyn-clone dependency) deriving Clone directly for Box<dyn DynSource>?
    source: Box<dyn DynCloneSource>,
}
impl DynSourceContainer {
    pub fn new(source: Box<dyn DynCloneSource>) -> Self {
        DynSourceContainer { source }
    }
}
impl Iterator for DynSourceContainer {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        self.source.next()
    }
}
impl Source for DynSourceContainer {
    fn current_span_len(&self) -> Option<usize> {
        self.source.current_span_len()
    }
    fn channels(&self) -> rodio::ChannelCount {
        self.source.channels()
    }
    fn sample_rate(&self) -> rodio::SampleRate {
        self.source.sample_rate()
    }
    fn total_duration(&self) -> Option<std::time::Duration> {
        self.source.total_duration()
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

pub struct NodeInstrument {
    key_source_map: HashMap<char, DynSourceContainer>,
}

impl<'a> NodeInstrument {
    pub fn new(key_source_map: HashMap<char, DynSourceContainer>) -> Self {
        NodeInstrument { key_source_map }
    }
}

impl Instrument for NodeInstrument {
    fn play_key(&self, key: &char) -> SourceBox {
        if let Some(src_container) = self.key_source_map.get(key) {
            return Box::new(src_container.clone());
        }
        Box::new(SineWave::new(440.0))
    }
}
