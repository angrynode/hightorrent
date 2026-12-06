use bt_bencode::Value as BencodeValue;
use rustc_hex::ToHex;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use std::collections::HashMap;
use std::path::PathBuf;

use super::{InfoHash, MetaVersion, PieceLength, TorrentFileError};
use crate::TorrentContent;

/// A parsed Bittorrent v1 torrent file.
///
/// Little sanitation is applied, so be careful. Only the info dict is parsed, to list files
/// and calculate infohash. Other parts are kept in the extra map so you can implement your own
/// extra parsing.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct V1TorrentFile {
    /// Meta `info` dict containing hash/files information.
    pub info: V1MetaInfo,

    /// Extra non-parsed information contained in the torrent.
    ///
    /// Kept for infohash calculation and for further deserialization back to a torrent file.
    #[serde(flatten)]
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub extra: HashMap<String, BencodeValue>,
}

impl V1TorrentFile {
    /// Load from a byte slice.
    ///
    /// ```rust
    /// use hightorrent::V1TorrentFile;
    /// let slice = std::fs::read("tests/libtorrent/good/sample.torrent").unwrap();
    /// let torrent = V1TorrentFile::from_slice(&slice).unwrap();
    /// ```
    pub fn from_slice(s: &[u8]) -> Result<Self, TorrentFileError> {
        let torrent: Self =
            bt_bencode::from_slice(s).map_err(|e| TorrentFileError::NotATorrent { reason: e })?;

        Ok(torrent)
    }

    /// Query the name of the torrent.
    ///
    /// ```rust
    /// # use hightorrent::V1TorrentFile;
    /// # let slice = std::fs::read("tests/libtorrent/good/sample.torrent").unwrap();
    /// # let torrent = V1TorrentFile::from_slice(&slice).unwrap();
    /// println!("Loaded torrent: {}", torrent.name());
    /// ```
    pub fn name(&self) -> &str {
        self.info.name()
    }

    /// Compute the infohash of the torrent.
    ///
    /// This is an expensive operation. Don't hesitate to cache the results.
    ///
    /// ```rust
    /// # use hightorrent::V1TorrentFile;
    /// # let slice = std::fs::read("tests/libtorrent/good/sample.torrent").unwrap();
    /// # let torrent = V1TorrentFile::from_slice(&slice).unwrap();
    /// println!("Loaded torrent hash: {}", torrent.hash());
    /// ```
    pub fn hash(&self) -> InfoHash {
        self.info.hash()
    }

    /// Determines whether the torrent contains a single file.
    ///
    /// In that case, the file name is equal to the torrent name.
    ///
    /// ```rust
    /// # use hightorrent::V1TorrentFile;
    /// let slice = std::fs::read("tests/libtorrent/good/base.torrent").unwrap();
    /// let torrent = V1TorrentFile::from_slice(&slice).unwrap();
    /// assert_eq!(true, torrent.is_single_file());
    /// ```
    pub fn is_single_file(&self) -> bool {
        self.info.is_single_file()
    }

    /// Determines whether the torrent contains multiple files.
    ///
    /// In that case, the torrent name is the folder relative to which those
    /// contained files should be saved.
    ///
    /// ```rust
    /// # use hightorrent::V1TorrentFile;
    /// let slice = std::fs::read("tests/libtorrent/good/sample.torrent").unwrap();
    /// let torrent = V1TorrentFile::from_slice(&slice).unwrap();
    /// assert_eq!(true, torrent.is_multi_files());
    /// ```
    pub fn is_multi_files(&self) -> bool {
        self.info.is_multi_files()
    }

    /// Parsed file information from the torrent file.
    ///
    /// Some reasonable validation is applied to the contained file paths
    /// to avoid path traversal attacks. However, please be careful as the
    /// test suite is not complete yet. You should not rely on this
    /// for security purposes when parsing untrusted torrent files.
    ///
    /// Padding files defined in [BEP-0047](https://www.bittorrent.org/beps/bep_0047.html)
    /// are excluded in the list produced.
    ///
    /// ```rust
    /// # use hightorrent::V1TorrentFile;
    /// # use std::path::PathBuf;
    /// let slice = std::fs::read("tests/libtorrent/good/sample.torrent").unwrap();
    /// let torrent = V1TorrentFile::from_slice(&slice).unwrap();
    /// let mut file_names: Vec<PathBuf> = torrent.files().unwrap().into_iter().map(|f| f.path).collect();
    /// file_names.sort();
    /// assert_eq!(
    ///     file_names,
    ///     vec!(
    ///         PathBuf::from("text_file.txt"),
    ///         PathBuf::from("text_file2.txt"),
    ///     )
    /// );
    /// ```
    pub fn files(&self) -> Result<Vec<TorrentContent>, TorrentFileError> {
        self.info.files()
    }
}

/// Meta `info` dict containing hash/files information.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct V1MetaInfo {
    /// The Bittorrent version. Version 1 is implied when the field is omitted.
    #[serde(rename = "meta version")]
    #[serde(skip_serializing)]
    pub version: Option<MetaVersion<1>>,

    /// Torrent name.
    ///
    /// In case of a single-file torrent, this is the path where the content
    /// should be saved. In case of a multi-file torrent, this is the folder
    /// relative to which content files should be saved.
    pub name: String,

    /// Torrent `piece length`.
    ///
    /// Field unused in hightorrent, only parsed to make sure we support the same piece lengths as libtorrent.
    #[serde(rename = "piece length")]
    pub piece_length: PieceLength,

    /// Basic information about files contained in the torrent.
    #[serde(flatten)]
    pub files: V1MetaInfoFiles,

    /// Extra non-parsed information contained in the torrent info.
    ///
    /// Kept for infohash calculation and for further deserialization back to a torrent file.
    #[serde(flatten)]
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub extra: HashMap<String, BencodeValue>,
}

impl V1MetaInfo {
    /// Load from a byte slice.
    ///
    /// ```rust
    /// use hightorrent::V1MetaInfo;
    /// # use hightorrent::V1TorrentFile;
    /// # let slice = std::fs::read("tests/libtorrent/good/sample.torrent").unwrap();
    /// # let torrent = V1TorrentFile::from_slice(&slice).unwrap();
    /// // If you have an arbitrary bencoded value you'd like to parse as a v1 info dict...
    /// let bencode_value = bt_bencode::to_value(&torrent.info).unwrap();
    /// let info: V1MetaInfo = bt_bencode::from_value(bencode_value).unwrap();
    /// ```
    pub fn from_slice(s: &[u8]) -> Result<Self, TorrentFileError> {
        let metainfo: Self =
            bt_bencode::from_slice(s).map_err(|e| TorrentFileError::NotATorrent { reason: e })?;

        Ok(metainfo)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn hash(&self) -> InfoHash {
        // We previously deserialized successfully so this is a safe unwrap
        // Unless we added an Option/HashMap and forgot to skip serialization when empty
        let info_bytes = bt_bencode::to_vec(&self).unwrap();

        let digest = Sha1::digest(&info_bytes).to_vec().to_hex::<String>();
        InfoHash::new(&digest).unwrap()
    }

    pub fn is_single_file(&self) -> bool {
        self.files.is_single_file()
    }

    pub fn is_multi_files(&self) -> bool {
        self.files.is_multi_files()
    }

    /// Raw file information as saved in the torrent file.
    ///
    /// This information is non-sanitized and should only be used if you really
    /// know what you are doing. Otherwise, you may end up overwriting critical
    /// parts of your system such as `/etc/passwd`.
    ///
    /// The raw files are exposed as `UnsafeV1FileContent`, which expose extra
    /// file attributes and other non-parsed information but has not
    /// been stabilized yet. Padding files defined
    /// in [BEP-0047](https://www.bittorrent.org/beps/bep_0047.html) are
    /// included in the list produced.
    ///
    /// ```rust
    /// # use hightorrent::V1TorrentFile;
    /// let slice = std::fs::read("tests/libtorrent/good/sample.torrent").unwrap();
    /// let torrent = V1TorrentFile::from_slice(&slice).unwrap();
    /// let mut file_names: Vec<Vec<String>> = torrent.info.unsafe_raw_files().into_iter().map(|f| f.path).collect();
    /// file_names.sort();
    /// assert_eq!(
    ///     file_names,
    ///     vec!(
    ///         vec!(".____padding_file", "0"),
    ///         vec!("text_file.txt"),
    ///         vec!("text_file2.txt"),
    ///     )
    /// );
    /// ```
    pub fn unsafe_raw_files(&self) -> Vec<UnsafeV1FileContent> {
        match &self.files {
            V1MetaInfoFiles::SingleFile(single_file) => {
                vec![UnsafeV1FileContent {
                    path: vec![self.name().to_string()],
                    length: single_file.length,
                    attr: String::new(),
                    extra: HashMap::new(),
                }]
            }
            V1MetaInfoFiles::MultiFiles(multi_files) => multi_files.files.clone(),
        }
    }

    pub fn files(&self) -> Result<Vec<TorrentContent>, TorrentFileError> {
        let mut files: Vec<TorrentContent> = vec![];

        for raw_file in self.unsafe_raw_files() {
            if let Some(parsed_file) = raw_file.to_torrent_content()? {
                files.push(parsed_file);
            }
        }

        // Sort files by alphabetical order
        files.sort();

        Ok(files)
    }
}

/// Basic information about files contained in a Bittorrent v1 torrent file.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum V1MetaInfoFiles {
    SingleFile(V1MetaInfoFilesSingle),
    MultiFiles(V1MetaInfoFilesMulti),
}

impl V1MetaInfoFiles {
    pub fn is_single_file(&self) -> bool {
        matches!(self, Self::SingleFile(_))
    }

    pub fn is_multi_files(&self) -> bool {
        matches!(self, Self::MultiFiles(_))
    }
}

/// Basic metadata about file length in a single-file Bittorrent v1 torrent.
///
/// The name of the file is not advertised, because in a single-file v1 torrent, it's actually
/// the torrent's name. Use [V1MetaInfo::raw_files] or [V1MetaInfo::files] if you need more information.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct V1MetaInfoFilesSingle {
    /// Length of the file, in bytes.
    pub length: u64,
}

/// Basic metadata about file paths, length and extra attributes in a multi-file Bittorrent v1 torrent.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct V1MetaInfoFilesMulti {
    // TODO: does it error when files is empty? write test
    pub files: Vec<UnsafeV1FileContent>,
}

/// Raw file path described within a Bittorrent v1 torrent file.
///
/// It has not been sanitized, for example to prevent path traversal attacks. You should not be using this in your API;
/// use [TorrentContent] instead.
#[derive(Deserialize, Serialize, Debug, PartialEq, Clone)]
pub struct UnsafeV1FileContent {
    /// Raw path segments from the torrent, may contain directory escapes (like `..`)
    pub path: Vec<String>,
    /// File length in bytes
    pub length: u64,
    /// Extended file attributes as defined in [BEP-0047](https://www.bittorrent.org/beps/bep_0047.html)
    ///
    /// Can contain several characters:
    ///
    /// - p for padding files
    /// - l for symlinks
    /// - x for executables
    /// - h for hidden files
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub attr: String,
    /// Extra non-parsed information contained in the file description.
    ///
    /// Kept for infohash calculation and for further deserialization back to a torrent file.
    #[serde(flatten)]
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub extra: HashMap<String, BencodeValue>,
}

impl UnsafeV1FileContent {
    /// Tries to parse/validate a file path to a sanitized [TorrentContent].
    ///
    /// Fails if the data is invalid (eg. path traversal), produces
    /// Ok(None) when the file is a padding file, which should be ignored if you want to only display
    /// user-meaningful files.
    pub fn to_torrent_content(&self) -> Result<Option<TorrentContent>, TorrentFileError> {
        if self.attr.contains('p') {
            return Ok(None);
        }

        // Parse the raw path parts omitting weird directory shenanigans
        let mut path = PathBuf::new();
        for p in &self.path {
            if p.contains('/') {
                return Err(TorrentFileError::InvalidContentPath {
                    path: p.to_string(),
                });
            }

            if p == ".." {
                return Err(TorrentFileError::InvalidContentPath {
                    path: p.to_string(),
                });
            }

            if p == "." {
                continue;
            }

            path.push(p);
        }

        Ok(Some(TorrentContent {
            path,
            size: self.length,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    use std::assert_matches;

    #[test]
    fn can_read_torrent_v1() {
        let slice = std::fs::read("tests/bittorrent-v1-emma-goldman.torrent").unwrap();
        let res = V1TorrentFile::from_slice(&slice);
        println!("{:?}", res);

        assert!(res.is_ok());
        let torrent = res.unwrap();

        assert_eq!(
            torrent.name(),
            "Goldman, Emma - Essential Works of Anarchism"
        );
        assert_eq!(
            torrent.hash(),
            InfoHash::V1("c811b41641a09d192b8ed81b14064fff55d85ce3".to_string())
        );

        // Check that it survives serialization roundtrip
        let value = bt_bencode::to_value(&torrent).unwrap();
        let torrent: V1TorrentFile = bt_bencode::from_value(value).unwrap();

        assert_eq!(
            torrent.name(),
            "Goldman, Emma - Essential Works of Anarchism"
        );
        assert_eq!(
            torrent.hash(),
            InfoHash::V1("c811b41641a09d192b8ed81b14064fff55d85ce3".to_string())
        );
        assert!(torrent.is_multi_files());
        assert_eq!(torrent.info.unsafe_raw_files().len(), 94);

        let files = torrent.files().unwrap();
        assert_eq!(files.len(), 94);
    }

    #[test]
    fn can_read_torrent_v1_multifile() {
        let slice = std::fs::read("tests/libtorrent/good/sample.torrent").unwrap();
        let res = V1TorrentFile::from_slice(&slice);
        println!("{:?}", res);

        assert!(res.is_ok());
        let torrent = res.unwrap();

        assert_eq!(torrent.name(), "sample");
        assert_eq!(
            torrent.hash(),
            InfoHash::V1("58d8d15a4eb3bd9afabc9cee2564f78192777edb".to_string())
        );

        // Check that it survives serialization roundtrip
        let value = bt_bencode::to_value(&torrent).unwrap();
        let torrent: V1TorrentFile = bt_bencode::from_value(value).unwrap();

        assert_eq!(torrent.name(), "sample");
        assert_eq!(
            torrent.hash(),
            InfoHash::V1("58d8d15a4eb3bd9afabc9cee2564f78192777edb".to_string())
        );

        assert!(torrent.is_multi_files());
        // There is a padding file in this one!
        assert_eq!(torrent.info.unsafe_raw_files().to_vec().len(), 3);

        let files = torrent.files().unwrap();
        assert_eq!(files.len(), 2);

        assert_eq!(
            files,
            vec!(
                TorrentContent {
                    path: PathBuf::from("text_file.txt"),
                    size: 20,
                },
                TorrentContent {
                    path: PathBuf::from("text_file2.txt"),
                    size: 25,
                }
            ),
        );
    }

    #[test]
    fn can_read_torrent_v1_wrongpath() {
        let slice = std::fs::read("tests/libtorrent/good/parent_path.torrent").unwrap();
        let res = V1TorrentFile::from_slice(&slice);
        println!("{:?}", res);
        assert!(res.is_ok());
        let torrent = res.unwrap();
        assert_eq!(torrent.name(), "temp");
        assert_eq!(
            torrent.hash(),
            InfoHash::V1("9e1111f1ee4966f7d06d398f1d58e00ad150657a".to_string())
        );
        assert_matches!(
            torrent.info.files().unwrap_err(),
            TorrentFileError::InvalidContentPath {
                path
            } if path == "..".to_string(),
        );
    }

    #[test]
    fn can_read_torrent_v1_singlepath() {
        let slice = std::fs::read("tests/libtorrent/good/base.torrent").unwrap();
        let res = V1TorrentFile::from_slice(&slice);
        println!("{:?}", res);
        assert!(res.is_ok());
        let torrent = res.unwrap();
        assert_eq!(torrent.name(), "temp");
        assert_eq!(
            torrent.hash(),
            InfoHash::V1("c0fda1edafdbdbb96443424e0b3899af7159d10e".to_string())
        );
        assert_eq!(
            torrent.info.files().unwrap(),
            vec!(TorrentContent {
                path: PathBuf::from("temp"),
                size: 425,
            }),
        );
    }

    #[test]
    fn cannot_read_torrent_v2() {
        let slice = std::fs::read("tests/bittorrent-v2-test.torrent").unwrap();
        let res = V1TorrentFile::from_slice(&slice);
        assert!(res.is_err());
    }

    #[test]
    fn cannot_read_torrent_hybrid() {
        let slice = std::fs::read("tests/bittorrent-v2-hybrid-test.torrent").unwrap();
        let res = V1TorrentFile::from_slice(&slice);
        assert!(res.is_err());
    }

    // #[test]
    // fn can_read_torrent_hybrid() {
    //     let slice = std::fs::read("tests/bittorrent-v2-hybrid-test.torrent").unwrap();
    //     let res = V1TorrentFile::from_slice(&slice);
    //     println!("{:?}", res);
    //     assert!(res.is_ok());
    //     let torrent = res.unwrap();
    //     assert_eq!(torrent.name(), "bittorrent-v1-v2-hybrid-test");
    //     // Here the hybrid hash is dropped because we explicitly parse as a V1 torrent
    //     assert_eq!(
    //         torrent.hash(),
    //         InfoHash::V1("631a31dd0a46257d5078c0dee4e66e26f73e42ac".to_string())
    //     );
    // }

    #[test]
    fn v1_piece_len() {
        let slice = std::fs::read("tests/libtorrent/bad/negative_piece_len.torrent").unwrap();
        let res = V1TorrentFile::from_slice(&slice);
        assert!(res.is_err());
    }

    #[test]
    fn v2_piece_len() {
        let slice = std::fs::read("tests/libtorrent/bad/v2_piece_size.torrent").unwrap();
        let res = V1TorrentFile::from_slice(&slice);
        assert!(res.is_err());
    }
}
