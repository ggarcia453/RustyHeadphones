enum SongExtension {
    Mp3,
    Wav,
    Flac,
    NotSupported,
}

pub struct Song{
    // This is the absolute path to the song file
    full_filepath: String,
    // This is the name of the song without the extension
    song_name:String,
    // The file extension (e.g., mp3, wav)
    extension: SongExtension,
}

impl Song {
    pub fn from_path<P: Into<String>>(p: P) -> Self {
        let full = p.into();
        let path = Path::new(&full);
        let file_name = path.file_name()
            .and_then(|os| os.to_str())
            .unwrap_or("")
            .to_string();
        let ext = path.extension()
            .and_then(|os| os.to_str())
            .unwrap_or("")
            .to_string();
        Song {
            full_filepath: full,
            song_name: file_name,
            extension: ext,
        }
    }
}

impl fmt::Display for Song {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.song_name)
    }
}
