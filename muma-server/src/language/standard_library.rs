use strum::EnumIter;

#[derive(EnumIter)]
pub enum StdLibExtensions {
    SourceAmplify,
    SourceSkipSecs,
    SourceReverb,
    SourceMix,
    SourceLowPass,
    SourceFadeOut,
}

impl StdLibExtensions {
    pub fn name(&self) -> &'static str {
        match self {
            StdLibExtensions::SourceAmplify => "amplify",
            StdLibExtensions::SourceSkipSecs => "skip_secs",
            StdLibExtensions::SourceReverb => "reverb",
            StdLibExtensions::SourceMix => "mix",
            StdLibExtensions::SourceLowPass => "low_pass",
            StdLibExtensions::SourceFadeOut => "fade_out",
        }
    }
}

#[derive(EnumIter)]
pub enum StdLibFunctions {
    SourceFromFile,
    SourceFromSineWave,
    SourceFromTriangleWave,
}

impl StdLibFunctions {
    pub fn name(&self) -> &'static str {
        match self {
            StdLibFunctions::SourceFromFile => "file",
            StdLibFunctions::SourceFromSineWave => "sine",
            StdLibFunctions::SourceFromTriangleWave => "triangle",
        }
    }
}
