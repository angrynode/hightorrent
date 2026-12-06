use bt_bencode::Value as BencodeValue;
use fluent_uri::pct_enc::{
    encoder::{Data, Query},
    EStr, EString,
};
#[cfg(feature = "sea_orm")]
use sea_orm::prelude::*;
use serde::{Deserialize, Serialize};

use std::collections::HashMap;

use crate::{
    InfoHash, MagnetLink, MagnetLinkError, PieceLength, TorrentContent, TorrentID, Tracker,
};

mod error;
pub use error::*;
mod version;
pub use version::*;
mod hybrid;
pub use hybrid::*;
mod v1;
pub use v1::*;
mod v2;
pub use v2::*;

/// A v1/v2/hybrid torrent file info dict.
///
/// The only interesting part of the [TorrentFile], as far as hightorrent is concerned.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum MetaInfo {
    // Hybrid variant is declared before V1/V2 variants so a hybrid torrent
    // is not parsed as a V2 torrent.
    Hybrid(HybridMetaInfo),
    V1(V1MetaInfo),
    V2(V2MetaInfo),
}

impl MetaInfo {
    /// Computes the `InfoHash` of a torrent.
    ///
    /// This method cannot fail, because we construct an `InfoHash` from
    /// freshly-baked cryptographic hashes.
    // TODO: implement hash_v1 and hash_v2 methods
    pub fn hash(&self) -> InfoHash {
        match self {
            Self::V1(v1_meta) => v1_meta.hash(),
            Self::V2(v2_meta) => v2_meta.hash(),
            Self::Hybrid(hybrid_meta) => hybrid_meta.hash(),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::V1(v1_meta) => v1_meta.name(),
            Self::V2(v2_meta) => v2_meta.name(),
            Self::Hybrid(hybrid_meta) => hybrid_meta.name(),
        }
    }

    /// Lists the file in the meta infodict.
    ///
    /// This operation can fail when a path is invalid. See [UnsafeV1FileContent::to_torrent_content]
    /// and [UnsafeV2FlattenedFileContent] for detailed error information.
    pub fn files(&self) -> Result<Vec<TorrentContent>, TorrentFileError> {
        match self {
            Self::V1(v1_meta) => v1_meta.files(),
            Self::V2(v2_meta) => v2_meta.files(),
            Self::Hybrid(hybrid_meta) => hybrid_meta.files(),
        }
    }
}

/// A valid v1, v2, or hybrid torrent file.
///
/// The torrent file specification and related extensions are described on [Wikipedia](https://en.wikipedia.org/wiki/Torrent_file).
/// This structure can provide information about the torrent's
/// [`name`](crate::torrent_file::TorrentFile::name),
/// [`hash`](crate::torrent_file::TorrentFile::hash),
/// [`files`](crate::torrent_file::TorrentFile::files), and
/// [`trackers`](crate::torrent_file::TorrentFile::trackers).
/// Other information may be supported in the future.
///
/// ## Example
///
/// In this example, we parse a torrent from disk, making sure it's valid,
/// before saving it again to disk:
///
/// ```no_run
/// # use hightorrent::TorrentFile;
/// let torrent = TorrentFile::from_slice(
///   &std::fs::read("import.torrent").unwrap()
/// ).unwrap();
/// std::fs::write("export.torrent", &torrent.to_vec()).unwrap();
/// ```
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TorrentFile {
    pub hash: InfoHash,
    pub name: String,
    // Kept for further analysis
    pub decoded: DecodedTorrent,
}

impl TorrentFile {
    /// Serialize the torrent to a .torrent file byte slice, to send over the network or write to disk.
    pub fn to_vec(&self) -> Vec<u8> {
        // This should not fail
        bt_bencode::to_vec(&self.decoded).unwrap()
    }

    /// Deserialize (parse) from a .torrent file byte slice, to read a torrent file from the network or from disk.
    pub fn from_slice(s: &[u8]) -> Result<TorrentFile, TorrentFileError> {
        let torrent: DecodedTorrent =
            bt_bencode::from_slice(s).map_err(|e| TorrentFileError::NotATorrent { reason: e })?;

        Ok(Self::from(torrent))
    }

    /// A typed representation of the torrent's hash.
    pub fn hash(&self) -> &InfoHash {
        &self.hash
    }

    /// A stringy representation of the torrent's hash.
    pub fn hash_str(&self) -> &str {
        self.hash.as_str()
    }

    /// The torrent's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The torrent's libtorrent-compatible torrent ID.
    ///
    /// See [`TorrentID`] docs for more information about the difference
    /// between a hash and a torrent ID.
    pub fn id(&self) -> TorrentID {
        TorrentID::from_infohash(&self.hash)
    }

    /// List the trackers in the torrent, ensuring
    /// they're sorted and deduplicated.
    pub fn trackers(&self) -> Vec<Tracker> {
        let mut trackers = vec![];
        if let Some(tracker) = &self.decoded.announce {
            trackers.push(tracker.clone());
        }

        for tier in &self.decoded.announce_list {
            for tracker in tier {
                trackers.push(tracker.clone());
            }
        }

        trackers.sort_unstable();
        trackers.dedup();

        trackers
    }

    /// Lossy transformation into a [`MagnetLink`].
    ///
    /// This is a lossy operation because:
    ///
    /// - magnet links do not contain detailed pieces information,
    ///   so there is no reverse operation without network resolution
    /// - not all metadata about the torrent may be added to the magnet link
    ///
    /// What's added to the magnet link:
    ///
    /// - name
    /// - torrentID
    /// - trackers
    ///
    /// For the moment, this is a fallible operation because we make sure
    /// the produced MagnetLink can be parsed again. This operation may not
    /// produce errors in a future release.
    pub fn magnet_link(&self) -> Result<MagnetLink, MagnetLinkError> {
        // Not sure how to build a URI with `magnet:` and not `magnet://`
        // without the `Uri::builder`.
        let mut uri = match &self.hash {
            InfoHash::V1(h) => format!("magnet:?xt=urn:btih:{h}"),
            InfoHash::V2(h) => format!("magnet:?xt=urn:btmh:1220{h}"),
            InfoHash::Hybrid((h1, h2)) => format!("magnet:?xt=urn:btih:{h1}&xt=urn:btmh:1220{h2}"),
        };

        let mut buf = EString::<Query>::new();

        if !self.name.is_empty() {
            buf.push_estr(EStr::new_or_panic("&dn="));
            buf.encode_str::<Data>(&self.name);
        }

        // We use the helper to avoid duplicates or unsorted entries
        for tracker in self.trackers() {
            buf.push_estr(EStr::new_or_panic("&tr="));
            buf.encode_str::<Data>(tracker.url());
        }

        uri.push_str(buf.as_str());

        MagnetLink::new(&uri)
    }

    /// Lists the file in the torrent's meta infodict.
    ///
    /// This operation can fail when a path is invalid:
    ///
    /// - if a path component contains `/`
    /// - if a path compnent is `..`
    ///
    /// Additionally, the following rules are enforced:
    ///
    /// - padding files (`p` attr) are ignored
    /// - `.` path components are skipped when building the torretn content path
    pub fn files(&self) -> Result<Vec<TorrentContent>, TorrentFileError> {
        self.decoded.info.files()
    }
}

/// A parsed bencode-decoded value, to ensure torrent-like structure.
///
/// In its present form, DecodedTorrent mostly cares about the info dict, but preserves other fields
/// as [`BencodeValue`](bt_bencode::Value) in an `extra` mapping so you can implement
/// your own extra parsing.
///
/// For higher-level operations, use the [`TorrentFile`] type and its helper methods. You can turn
/// a [`DecodedTorrent`] into a [`TorrentFile`] using `From`/`Into`.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DecodedTorrent {
    /// Main tracker
    #[serde(skip_serializing_if = "Option::is_none")]
    announce: Option<Tracker>,

    /// Many alternative trackers.
    /// TODO: what is this about the tiers?
    #[serde(
        rename = "announce-list",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    announce_list: Vec<Vec<Tracker>>,

    info: MetaInfo,

    // Rest of torrent dict
    #[serde(flatten)]
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    extra: HashMap<String, BencodeValue>,
}

impl From<DecodedTorrent> for TorrentFile {
    fn from(torrent: DecodedTorrent) -> Self {
        let hash = torrent.info.hash();
        let name = torrent.info.name().to_string();

        TorrentFile {
            name,
            hash,
            decoded: torrent,
        }
    }
}

#[cfg(feature = "sea_orm")]
impl From<TorrentFile> for sea_orm::sea_query::Value {
    fn from(t: TorrentFile) -> Self {
        Value::Bytes(Some(t.to_vec()))
    }
}

#[cfg(feature = "sea_orm")]
impl sea_orm::TryGetable for TorrentFile {
    fn try_get_by<I: sea_orm::ColIdx>(
        res: &sea_orm::QueryResult,
        index: I,
    ) -> Result<Self, sea_orm::error::TryGetError> {
        let val = <Vec<u8> as sea_orm::TryGetable>::try_get_by(res, index)?;
        TorrentFile::from_slice(&val).map_err(|e| {
            sea_orm::error::TryGetError::DbErr(sea_orm::DbErr::TryIntoErr {
                from: "Bytes",
                into: "TorrentFile",
                source: std::sync::Arc::new(e),
            })
        })
    }
}

#[cfg(feature = "sea_orm")]
impl sea_orm::sea_query::ValueType for TorrentFile {
    fn try_from(v: sea_orm::Value) -> Result<Self, sea_orm::sea_query::ValueTypeErr> {
        match v {
            sea_orm::Value::Bytes(Some(s)) => {
                TorrentFile::from_slice(&s).map_err(|_e| sea_orm::sea_query::ValueTypeErr)
            }
            _ => Err(sea_orm::sea_query::ValueTypeErr),
        }
    }

    fn type_name() -> String {
        "TorrentFile".to_string()
    }

    fn array_type() -> sea_orm::sea_query::ArrayType {
        sea_orm::sea_query::ArrayType::Bytes
    }

    fn column_type() -> sea_orm::sea_query::ColumnType {
        sea_orm::sea_query::ColumnType::VarBinary(StringLen::None)
    }
}

#[cfg(feature = "sea_orm")]
impl sea_orm::sea_query::Nullable for TorrentFile {
    fn null() -> sea_orm::sea_query::Value {
        sea_orm::sea_query::Value::Bytes(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::assert_matches;
    use std::path::PathBuf;

    #[test]
    fn can_read_torrent_v1_multifile() {
        let slice = std::fs::read("tests/bittorrent-v1-emma-goldman.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        println!("{:?}", res);
        assert!(res.is_ok());
        let torrent = res.unwrap();
        assert_eq!(
            &torrent.name,
            "Goldman, Emma - Essential Works of Anarchism"
        );
        assert_eq!(
            torrent.hash,
            InfoHash::V1("c811b41641a09d192b8ed81b14064fff55d85ce3".to_string())
        );
        assert_eq!(torrent.decoded.info.files().unwrap().len(), 94);
    }

    #[test]
    #[cfg(not(feature = "unknown_tracker_scheme"))]
    fn fail_no_torrent_scheme() {
        let slice = std::fs::read("tests/libtorrent/good/sample.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        println!("{:?}", res);
        assert!(res.is_err());
        assert_matches!(
            res.unwrap_err(),
            TorrentFileError::NotATorrent {
                reason,
            } if reason.to_string() == "Invalid scheme: tracker.publicbt.com".to_string(),
        );
    }

    #[test]
    fn can_read_torrent_v1_wrongpath() {
        let slice = std::fs::read("tests/libtorrent/good/parent_path.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        println!("{:?}", res);
        assert!(res.is_ok());
        let torrent = res.unwrap();
        assert_eq!(&torrent.name, "temp");
        assert_eq!(
            torrent.hash,
            InfoHash::V1("9e1111f1ee4966f7d06d398f1d58e00ad150657a".to_string())
        );
        assert_matches!(
            torrent.decoded.info.files().unwrap_err(),
            TorrentFileError::InvalidContentPath {
                path,
            } if path == "..".to_string(),
        );
    }

    #[test]
    fn can_read_torrent_v1_singlepath() {
        let slice = std::fs::read("tests/libtorrent/good/base.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        println!("{:?}", res);
        assert!(res.is_ok());
        let torrent = res.unwrap();
        assert_eq!(&torrent.name, "temp");
        assert_eq!(
            torrent.hash,
            InfoHash::V1("c0fda1edafdbdbb96443424e0b3899af7159d10e".to_string())
        );
        assert_eq!(
            torrent.decoded.info.files().unwrap(),
            vec!(TorrentContent {
                path: PathBuf::from("temp"),
                size: 425,
            }),
        );
    }

    #[test]
    fn can_read_torrent_v2() {
        let slice = std::fs::read("tests/bittorrent-v2-test.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        assert!(res.is_ok());
        let torrent = res.unwrap();
        assert_eq!(&torrent.name, "bittorrent-v2-test");
        assert_eq!(
            torrent.hash,
            InfoHash::V2(
                "caf1e1c30e81cb361b9ee167c4aa64228a7fa4fa9f6105232b28ad099f3a302e".to_string()
            )
        );
    }

    #[test]
    fn can_read_torrent_hybrid() {
        let slice = std::fs::read("tests/bittorrent-v2-hybrid-test.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        assert!(res.is_ok());
        let torrent = res.unwrap();
        assert_eq!(&torrent.name, "bittorrent-v1-v2-hybrid-test");
        assert_eq!(
            torrent.hash,
            InfoHash::Hybrid((
                "631a31dd0a46257d5078c0dee4e66e26f73e42ac".to_string(),
                "d8dd32ac93357c368556af3ac1d95c9d76bd0dff6fa9833ecdac3d53134efabb".to_string()
            ))
        );
    }

    #[test]
    fn v1_piece_len() {
        let slice = std::fs::read("tests/libtorrent/bad/negative_piece_len.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        assert!(res.is_err());
    }

    #[test]
    fn v2_piece_len() {
        let slice = std::fs::read("tests/libtorrent/bad/v2_piece_size.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        assert!(res.is_err());
    }

    #[test]
    fn test_torrent_to_magnet_v2() {
        let slice = std::fs::read("tests/bittorrent-v2-test.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        let torrent = res.unwrap();

        let expected = std::fs::read_to_string("tests/bittorrent-v2-test.magnet").unwrap();
        let magnet = torrent.magnet_link().unwrap();
        assert_eq!(expected, magnet.to_string(),);
    }

    #[test]
    fn test_torrent_to_magnet_hybrid() {
        let slice = std::fs::read("tests/bittorrent-v2-hybrid-test.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        let torrent = res.unwrap();

        let expected = std::fs::read_to_string("tests/bittorrent-v2-hybrid-test.magnet").unwrap();
        let magnet = torrent.magnet_link().unwrap();
        assert_eq!(expected, magnet.to_string(),);
    }

    #[test]
    fn test_torrent_to_magnet_v1() {
        let slice = std::fs::read("tests/bittorrent-v1-emma-goldman.torrent").unwrap();
        let res = TorrentFile::from_slice(&slice);
        let torrent = res.unwrap();

        let expected = MagnetLink::new(
            &std::fs::read_to_string("tests/bittorrent-v1-emma-goldman.magnet").unwrap(),
        )
        .unwrap();
        let magnet = torrent.magnet_link().unwrap();

        assert_eq!(expected.name(), magnet.name(),);

        assert_eq!(expected.hash(), magnet.hash(),);

        // Check for duplicates. This is useful because the `announce` in a torrent
        // file may also be in the `announce_list` so we wanna make sure we don't have it twice.
        for tracker in magnet.trackers() {
            if magnet.trackers().iter().filter(|x| x == &tracker).count() > 1 {
                panic!("Duplicate tracker: {tracker:?}");
            }
        }

        // Check the trackers are actually equal
        assert_eq!(magnet.trackers(), expected.trackers());

        // Check for complete equality in this specific case (no information loss on the test)
        assert_eq!(expected, magnet);
    }
}
