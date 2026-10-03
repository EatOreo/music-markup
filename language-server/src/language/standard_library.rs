use strum::EnumIter;

#[derive(EnumIter)]
pub enum StdLibExtensions {
    SourceAmplify,
    SourceSkipSecs,
    SourceReverb,
}

impl StdLibExtensions {
    pub fn name(&self) -> &'static str {
        match self {
            StdLibExtensions::SourceAmplify => "amplify",
            StdLibExtensions::SourceSkipSecs => "skip_secs",
            StdLibExtensions::SourceReverb => "reverb",
        }
    }
}
