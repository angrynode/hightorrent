use bt_bencode::Value as BencodeValue;
use rustc_hex::ToHex;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use super::{InfoHash, MetaVersion, PieceLength, TorrentFileError, V1MetaInfoFiles};
use crate::TorrentContent;

/// A Bittorrent hybrid v1/v2 torrent file.
///
/// Little sanitation is applied, so be careful. Only the info dict is parsed, to list files
/// and calculate infohash. Other parts are kept in the extra map so you can implement your own
/// extra parsing.
///
/// TODO: Currently, a hybrid torrent does not ensure consistency of metadata between the V1
/// and V2 representations.
///
/// TODO: A hybrid torrent currently cannot be parsed as a V1 or V2 torrent specifically.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HybridTorrentFile {
    /// Meta `info` dict containing hash/files information.
    pub info: HybridMetaInfo,

    /// Extra non-parsed information contained in the torrent.
    ///
    /// Kept for infohash calculation and for further deserialization back to a torrent file.
    #[serde(flatten)]
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub extra: HashMap<String, BencodeValue>,
}

impl HybridTorrentFile {
    /// Load from a byte slice.
    ///
    /// ```rust
    /// use hightorrent::HybridTorrentFile;
    /// let slice = std::fs::read("tests/libtorrent/good/v2.torrent").unwrap();
    /// let torrent = HybridTorrentFile::from_slice(&slice).unwrap();
    /// ```
    pub fn from_slice(s: &[u8]) -> Result<Self, TorrentFileError> {
        let torrent: Self =
            bt_bencode::from_slice(s).map_err(|e| TorrentFileError::NotATorrent { reason: e })?;

        Ok(torrent)
    }

    /// Query the name of the torrent.
    ///
    /// ```rust
    /// # use hightorrent::HybridTorrentFile;
    /// # let slice = std::fs::read("tests/libtorrent/good/v2.torrent").unwrap();
    /// # let torrent = HybridTorrentFile::from_slice(&slice).unwrap();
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
    /// # use hightorrent::HybridTorrentFile;
    /// # let slice = std::fs::read("tests/libtorrent/good/v2.torrent").unwrap();
    /// # let torrent = HybridTorrentFile::from_slice(&slice).unwrap();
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
    /// # use hightorrent::HybridTorrentFile;
    /// let slice = std::fs::read("tests/libtorrent/good/v2.torrent").unwrap();
    /// let torrent = HybridTorrentFile::from_slice(&slice).unwrap();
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
    /// # use hightorrent::HybridTorrentFile;
    /// let slice = std::fs::read("tests/bittorrent-v2-hybrid-test.torrent").unwrap();
    /// let torrent = HybridTorrentFile::from_slice(&slice).unwrap();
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
    /// # use hightorrent::HybridTorrentFile;
    /// # use std::path::PathBuf;
    /// let slice = std::fs::read("tests/libtorrent/good/v2.torrent").unwrap();
    /// let torrent = HybridTorrentFile::from_slice(&slice).unwrap();
    /// let mut file_names: Vec<PathBuf> = torrent.files().unwrap().into_iter().map(|f| f.path).collect();
    /// file_names.sort();
    /// assert_eq!(
    ///     file_names,
    ///     vec!(
    ///         PathBuf::from("test64K"),
    ///     )
    /// );
    /// ```
    pub fn files(&self) -> Result<Vec<TorrentContent>, TorrentFileError> {
        self.info.files()
    }
}

/// Meta `info` dict containing hash/files information.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct HybridMetaInfo {
    /// The Bittorrent version. Version 2 is explicitly mentioned.
    #[serde(rename = "meta version")]
    pub version: MetaVersion<2>,

    /// Torrent name.
    ///
    /// In case of a single-file torrent, this is the path where the content
    /// should be saved. In case of a multi-file torrent, this is the folder
    /// relative to which content files should be saved.
    ///
    /// TODO: is this true for Hybrid torrents?
    pub name: String,

    /// Torrent `piece length`.
    ///
    /// Field unused in hightorrent, only parsed to make sure we support the same piece lengths as libtorrent.
    #[serde(rename = "piece length")]
    pub piece_length: PieceLength,

    /// Basic information about files contained in the torrent.
    #[serde(rename = "file tree")]
    // pub file_tree: HybridMetaInfoFiles,
    pub file_tree: UnsafeHybridFileTree,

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

impl HybridMetaInfo {
    /// Load from a byte slice.
    ///
    /// ```rust
    /// use hightorrent::HybridMetaInfo;
    /// # use hightorrent::HybridTorrentFile;
    /// # let slice = std::fs::read("tests/libtorrent/good/v2.torrent").unwrap();
    /// # let torrent = HybridTorrentFile::from_slice(&slice).unwrap();
    /// // If you have an arbitrary bencoded value you'd like to parse as a v2 info dict...
    /// let bencode_value = bt_bencode::to_value(&torrent.info).unwrap();
    /// let info: HybridMetaInfo = bt_bencode::from_value(bencode_value).unwrap();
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
        let digest = sha256::digest(info_bytes.as_slice());
        let infohash = InfoHash::new(&digest).unwrap();
        let digest = Sha1::digest(&info_bytes).to_vec().to_hex::<String>();
        infohash.hybrid(&InfoHash::new(&digest).unwrap()).unwrap()
    }

    pub fn is_single_file(&self) -> bool {
        self.file_tree.is_single_file()
    }

    pub fn is_multi_files(&self) -> bool {
        self.file_tree.is_multi_files()
    }

    /// Raw file information as saved in the torrent file.
    ///
    /// This information is non-sanitized and should only be used if you really
    /// know what you are doing. Otherwise, you may end up overwriting critical
    /// parts of your system such as `/etc/passwd`.
    ///
    /// The raw files are exposed as `UnsafeHybridFileContent`, which expose extra
    /// file attributes and other non-parsed information but has not been
    /// stabilized yet. Padding files defined
    /// in [BEP-0047](https://www.bittorrent.org/beps/bep_0047.html) are
    /// included in the list produced.
    ///
    /// ```rust
    /// # use hightorrent::HybridTorrentFile;
    /// let slice = std::fs::read("tests/bittorrent-v2-hybrid-test.torrent").unwrap();
    /// let torrent = HybridTorrentFile::from_slice(&slice).unwrap();
    /// let mut file_names: Vec<Vec<String>> = torrent.info.unsafe_raw_files().to_vec().into_iter().map(|f| f.path).collect();
    /// file_names.sort();
    /// assert_eq!(
    ///     file_names,
    ///     vec!(
    ///         vec!("Darkroom (Stellar, 1994, Amiga ECS) HQ.mp4"),
    ///         vec!("Spaceballs-StateOfTheArt.avi"),
    ///         vec!("cncd_fairlight-ceasefire_(all_falls_down)-1080p.mp4"),
    ///         vec!("eld-dust.mkv"),
    ///         vec!("fairlight_cncd-agenda_circling_forth-1080p30lq.mp4"),
    ///         vec!("meet the deadline - Still _ Evoke 2014.mp4"),
    ///         vec!("readme.txt"),
    ///         vec!("tbl-goa.avi"),
    ///         vec!("tbl-tint.mpg"),
    ///     )
    /// );
    /// ```
    pub fn unsafe_raw_files(&self) -> &UnsafeHybridFileTree {
        &self.file_tree
    }

    pub fn files(&self) -> Result<Vec<TorrentContent>, TorrentFileError> {
        let mut files: Vec<TorrentContent> = vec![];

        for raw_file in self.unsafe_raw_files().clone().into_vec() {
            if let Some(parsed_file) = raw_file.to_torrent_content()? {
                files.push(parsed_file);
            }
        }

        // Sort files by alphabetical order
        files.sort();

        Ok(files)
    }
}

/// Final path node in the file tree.
///
/// Complete path can be built from its outer parts, and the contained node
/// is only useful for additional file information (attrs, pieces).
#[derive(Deserialize, Serialize, Debug, PartialEq, Clone)]
pub struct UnsafeHybridTerminalNode {
    #[serde(rename = "")]
    file_content: UnsafeHybridFileContent,
}

/// File tree of the Bittorrent v2 torrent file.
///
/// Paths are recursively evaluated, until one has an empty string
/// key containing a [UnsafeHybridFileContent].
#[derive(Deserialize, Serialize, Debug, PartialEq, Clone)]
#[serde(untagged)]
pub enum UnsafeHybridFileTree {
    File {
        #[serde(flatten)]
        terminal_node: UnsafeHybridTerminalNode,
    },
    Directory {
        #[serde(flatten)]
        subtree: BTreeMap<String, UnsafeHybridFileTree>,
    },
}

impl UnsafeHybridFileTree {
    pub fn is_file(&self) -> bool {
        matches!(self, Self::File { .. })
    }

    pub fn is_directory(&self) -> bool {
        matches!(self, Self::Directory { .. })
    }

    pub fn is_single_file(&self) -> bool {
        match self {
            Self::File { .. } => true,
            Self::Directory { subtree } => subtree.len() == 1,
        }
    }

    pub fn is_multi_files(&self) -> bool {
        !self.is_single_file()
    }

    /// Cloning  variant of [Self::into_vec].
    pub fn to_vec(&self) -> Vec<UnsafeHybridFlattenedFileContent> {
        self.clone().into_vec()
    }

    pub fn into_vec(self) -> Vec<UnsafeHybridFlattenedFileContent> {
        match self {
            Self::File { .. } => {
                // If you have reached this point, i have failed to contain the dragons.
                //
                // The Bittorrent v2 files are contained in a recursive structure
                // called UnsafeHybridFileTree. The variant `File` is only valid in the context of
                // a `Directory` (which is actually not always a directory, it may be
                // a simple file name), and does not contain by itself the path information.
                //
                // Therefore, it cannot be flattened to a UnsafeHybridFlattenedFileContent
                // which requires the path information contained in the upper nodes.
                unreachable!("Only a complete file tree should be flattened.");
            }
            Self::Directory { subtree } => {
                // Here we have a typed guarantee that key is not `""` (empty string),
                // which would be a File variant of the enum.
                // Furthermore, we only allocate two vecs instead of extending with new
                // allocations recursively.
                let mut flattened: Vec<UnsafeHybridFlattenedFileContent> = vec![];
                let mut paths: Vec<String> = vec![];
                for (key, value) in subtree {
                    paths.push(key.to_string());
                    value.into_vec_recurse(&mut flattened, &mut paths);
                    paths.clear();
                }

                flattened
            }
        }
    }

    fn into_vec_recurse(
        self,
        flattened: &mut Vec<UnsafeHybridFlattenedFileContent>,
        paths: &mut Vec<String>,
    ) {
        match self {
            Self::File { terminal_node } => {
                flattened.push(terminal_node.file_content.with_paths(paths));
            }
            Self::Directory { subtree } => {
                let current_length = paths.len();
                for (key, value) in subtree {
                    paths.push(key.to_string());
                    value.into_vec_recurse(flattened, paths);
                    paths.truncate(current_length);
                }
            }
        }
    }
}

/// Raw file paths described within a Bittorrent v2 torrent file.
///
/// They have not been sanitized, for example to prevent path traversal attacks.
/// You should not be using this in your API; use [TorrentContent] instead.
///
/// In Bittorrent v2, the contained files are recursive, so that common path
/// parts (a big folder) are deduplicated.
#[derive(Deserialize, Serialize, Debug, PartialEq, Clone)]
pub struct UnsafeHybridFileContent {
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

impl UnsafeHybridFileContent {
    pub fn with_paths(&self, paths: &[String]) -> UnsafeHybridFlattenedFileContent {
        UnsafeHybridFlattenedFileContent {
            path: paths.to_vec(),
            file_content: self.clone(),
        }
    }
}

/// A flattened representation of the [UnsafeHybridFileTree].
///
/// The recursive file tree is turned into a list by using [UnsafeHybridFileTree::to_vec].
pub struct UnsafeHybridFlattenedFileContent {
    /// The flattened paths gathered from tree traversal.
    pub path: Vec<String>,
    /// Raw file information from the terminal node.
    pub file_content: UnsafeHybridFileContent,
}

impl UnsafeHybridFlattenedFileContent {
    /// Tries to parse/validate a file path to a sanitized [TorrentContent].
    ///
    /// Fails if the data is invalid (eg. path traversal), produces
    /// Ok(None) when the file is a padding file, which should be ignored if you want to only display
    /// user-meaningful files.
    pub fn to_torrent_content(&self) -> Result<Option<TorrentContent>, TorrentFileError> {
        if self.file_content.attr.contains('p') {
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
            size: self.file_content.length,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    #[test]
    fn can_read_v2() {
        let slice = std::fs::read("tests/libtorrent/good/v2.torrent").unwrap();
        let res = HybridTorrentFile::from_slice(&slice);
        println!("{:#?}", res);
        assert!(res.is_ok());

        let torrent = res.unwrap();
        assert_eq!(torrent.name(), "test64K");
        assert_eq!(
            torrent.hash(),
            InfoHash::Hybrid((
                "c14199bbec64d0e9e439aa3b6b7639e666b86eca".to_string(),
                "597b180c1a170a585dfc5e85d834d69013ceda174b8f357d5bb1a0ca509faf0a".to_string()
            ))
        );

        assert!(torrent.is_single_file());
        assert_eq!(torrent.info.unsafe_raw_files().to_vec().len(), 1);

        let files = torrent.files().unwrap();
        assert_eq!(files.len(), 1);

        assert_eq!(
            files,
            vec!(TorrentContent {
                path: PathBuf::from("test64K"),
                size: 64 * 1024,
            },),
        );
    }

    #[test]
    fn cannot_read_v2_only() {
        let slice = std::fs::read("tests/libtorrent/good/v2_only.torrent").unwrap();
        let res = HybridTorrentFile::from_slice(&slice);
        println!("{:#?}", res);
        assert!(res.is_err());
    }

    #[test]
    fn cannot_read_v2_multiple_files() {
        let slice = std::fs::read("tests/libtorrent/good/v2_multiple_files.torrent").unwrap();
        let res = HybridTorrentFile::from_slice(&slice);
        println!("{:#?}", res);
        assert!(res.is_err());
    }

    #[test]
    fn cannot_read_torrent_v1() {
        let slice = std::fs::read("tests/bittorrent-v1-emma-goldman.torrent").unwrap();
        let res = HybridTorrentFile::from_slice(&slice);
        println!("{:?}", res);
        assert!(res.is_err());
    }

    #[test]
    fn cannot_read_torrent_v2() {
        let slice = std::fs::read("tests/bittorrent-v2-test.torrent").unwrap();
        let res = HybridTorrentFile::from_slice(&slice);
        println!("{:?}", res);
        assert!(res.is_err());
    }

    #[test]
    fn can_read_torrent_hybrid() {
        // In this test, we check that a hybrid torrent can be interpreted as a v2 torrent.
        // In most cases, though, we'd like it to be interpreted as a hybrid torrent.
        let slice = std::fs::read("tests/bittorrent-v2-hybrid-test.torrent").unwrap();
        let res = HybridTorrentFile::from_slice(&slice);
        println!("{:?}", res);
        assert!(res.is_ok());
        let torrent = res.unwrap();
        assert_eq!(torrent.name(), "bittorrent-v1-v2-hybrid-test");
        assert_eq!(
            torrent.hash(),
            InfoHash::Hybrid((
                "631a31dd0a46257d5078c0dee4e66e26f73e42ac".to_string(),
                "d8dd32ac93357c368556af3ac1d95c9d76bd0dff6fa9833ecdac3d53134efabb".to_string()
            )),
        );
    }

    #[test]
    fn v2_piece_len() {
        let slice = std::fs::read("tests/libtorrent/bad/v2_piece_size.torrent").unwrap();
        let res = HybridTorrentFile::from_slice(&slice);
        assert!(res.is_err());
    }
}
