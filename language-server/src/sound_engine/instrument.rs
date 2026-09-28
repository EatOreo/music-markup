use rodio::{
    Decoder, Source,
    source::{Buffered, SineWave},
};
use std::{cell::RefCell, collections::HashMap, fs::File, io::BufReader, rc::Rc};

pub type BufferedFile = Buffered<Decoder<BufReader<File>>>;
pub type BufferedFileCache = Rc<RefCell<HashMap<String, BufferedFile>>>;
pub type SourceBox = Box<dyn Source + Send + 'static>;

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
    key_file_map: HashMap<char, String>,
    key_sine_map: HashMap<char, f32>,
    buffered_file_source_cache: BufferedFileCache,
}

impl<'a> NodeInstrument {
    pub fn new(
        key_file_map: HashMap<char, String>,
        key_sine_map: HashMap<char, f32>,
        buffered_file_source_cache: BufferedFileCache,
    ) -> Self {
        NodeInstrument {
            key_file_map,
            key_sine_map,
            buffered_file_source_cache,
        }
    }
}

impl Instrument for NodeInstrument {
    fn play_key(&self, key: &char) -> SourceBox {
        if let Some(source) = self.key_file_map.get(key).and_then(|p| {
            self.buffered_file_source_cache
                .borrow()
                .get(p)
                .map(|s| s.clone())
        }) {
            return Box::new(source);
        }
        if let Some(sine) = self.key_sine_map.get(key) {
            return Box::new(SineWave::new(*sine).amplify(0.08));
        }
        Box::new(SineWave::new(440.0))
    }
}
