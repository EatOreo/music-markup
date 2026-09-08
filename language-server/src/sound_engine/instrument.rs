use rodio::{
    Decoder, Source,
    source::{Buffered, SineWave},
};
use std::{fs::File, io::BufReader};

type BufferedFile = Buffered<Decoder<BufReader<File>>>;
type SourceBox = Box<dyn Source + Send + 'static>;

pub trait Instrument {
    fn play_key(&self, key: &char) -> SourceBox;
}

pub struct DefaultKit {
    kick: BufferedFile,
    snare: BufferedFile,
    hihat: BufferedFile,
}

impl Instrument for DefaultKit {
    fn play_key(&self, key: &char) -> SourceBox {
        match key {
            'k' => Box::new(self.kick.clone()),
            's' => Box::new(self.snare.clone()),
            'h' => Box::new(self.hihat.clone()),
            _ => Box::new(SineWave::new(440.0)),
        }
    }
}

impl DefaultKit {
    pub fn new() -> DefaultKit {
        let kick_file = File::open("../samples/NY_PREKICK.wav").unwrap();
        let kick = Decoder::try_from(kick_file).unwrap().buffered();
        let snare_file = File::open("../samples/GSHS_SNR.wav").unwrap();
        let snare = Decoder::try_from(snare_file).unwrap().buffered();
        let hihat_file = File::open("../samples/AGSH_HAT_4.wav").unwrap();
        let hihat = Decoder::try_from(hihat_file).unwrap().buffered();

        DefaultKit { kick, snare, hihat }
    }
}
