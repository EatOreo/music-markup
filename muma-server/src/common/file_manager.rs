use color_eyre::eyre::eyre;
use lsp_types::Uri;
use rodio::{Decoder, Source, source::Buffered};
use std::{
    collections::HashMap,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub type BufferedFile = Buffered<Decoder<BufReader<File>>>;
pub type FileManager = Arc<Mutex<FileManagerCore>>;

pub struct FileManagerCore {
    buffered_file_cache: HashMap<PathBuf, BufferedFile>,
}
impl FileManagerCore {
    pub fn new() -> Self {
        FileManagerCore {
            buffered_file_cache: HashMap::new(),
        }
    }
    
    pub fn load_source(
        &mut self,
        relative_to_uri: &Uri,
        source_path: &str,
    ) -> color_eyre::Result<BufferedFile> {
        let relative_to = Some(relative_to_uri)
            .filter(|u| u.scheme() == "file")
            .and_then(|u| u.to_file_path().ok())
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
            .ok_or_else(|| {
                eyre!(
                    "relative_to_uri is not a valid file path: {}",
                    relative_to_uri
                )
            })?;
        let path = relative_to.join(Path::new(&source_path));

        let src = if let Some(source) = self.buffered_file_cache.get(&path) {
            Buffered::clone(source)
        } else {
            let file = match File::open(&path) {
                Ok(file) => file,
                Err(err) => return Err(eyre!("{:#?}, {}", path, err)),
            };
            let source = match Decoder::try_from(file) {
                Ok(source) => source.buffered(),
                Err(err) => return Err(eyre!("{:#?}, {}", path, err)),
            };
            self.buffered_file_cache.insert(path.to_owned(), Buffered::clone(&source));
            source
        };
        Ok(src)
    }
}
