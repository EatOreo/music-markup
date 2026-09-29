use rodio::{
    Decoder, Source,
    source::{Buffered, SineWave},
};
use std::{collections::HashMap, fs::File, io::BufReader};

pub type BufferedFile = Buffered<Decoder<BufReader<File>>>;
pub type BufferedFileCache = HashMap<String, BufferedFile>;
pub type SourceBox = Box<dyn Source + Send + 'static>;
pub type SourceProducer = Box<dyn Fn() -> SourceBox>; // TODO: fight with this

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
    key_source_map: HashMap<char, SourceProducer>,
}

impl<'a> NodeInstrument {
    pub fn new(key_source_map: HashMap<char, SourceProducer>) -> Self {
        NodeInstrument { key_source_map }
    }
}

impl Instrument for NodeInstrument {
    fn play_key(&self, key: &char) -> SourceBox {
        if let Some(source_producer) = self.key_source_map.get(key) {
            return source_producer();
        }
        Box::new(SineWave::new(440.0))
    }
}
