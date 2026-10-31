use dyn_clone::DynClone;
use rodio::{
    Source, source::SawtoothWave,
};
use std::{
    collections::HashMap,
    time::Duration,
};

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

#[derive(Clone)]
pub struct Instrument {
    key_source_map: HashMap<char, SourceBox>,
}

impl<'a> Instrument {
    pub fn new(key_source_map: HashMap<char, SourceBox>) -> Self {
        Instrument { key_source_map }
    }

    pub fn play_key(&self, key: &char) -> SourceBox {
        if let Some(src) = self.key_source_map.get(key) {
            return Box::new(src.clone());
        }
        Box::new(SawtoothWave::new(120.0).amplify(0.01))
        // TODO: find nice error tone, it could be an argument whether it is silent
        // Box::new(Zero::new(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap()))
    }

    pub fn has_key(&self, key: &char) -> bool {
        self.key_source_map.contains_key(key)
    }
}
