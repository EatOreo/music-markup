use strum::EnumIter;

#[derive(EnumIter)]
pub enum StdLibExtensions {
    // TODO: use Strum library to embed some documentation for these enums, also to use for testing
    SourceAmplify,
    SourceSkipSecs,
    SourceReverb,
    SourceMix,
    SourceLowPass,
}

impl StdLibExtensions {
    pub fn name(&self) -> &'static str {
        match self {
            StdLibExtensions::SourceAmplify => "amplify",
            StdLibExtensions::SourceSkipSecs => "skip_secs",
            StdLibExtensions::SourceReverb => "reverb",
            StdLibExtensions::SourceMix => "mix",
            StdLibExtensions::SourceLowPass => "low_pass",
        }
    }
}

#[derive(EnumIter)]
pub enum StdLibFunctions {
    // TODO: use Strum library to embed some documentation for these enums, also to use for testing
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
