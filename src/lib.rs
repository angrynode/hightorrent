//! HighTorrent is a high-level library for reading Bittorrent v1, v2 and hybrid torrents.
//!
//! # Features
//!
//! **Note: this library does not provide network features to query the DHT and/or download torrents.**
//!
//! The goal is not to have most features or be the fastest, but to be easy to use
//! and hard to misuse:
//!
//! - a torrent which is valid according to [libtorrent](https://libtorrent.org/) but is not accepted by
//!   hightorrent is considered a bug
//! - a function/method which crashes (due to `unwrap`) is considered a bug
//! - a high-level operation which is not easy to perform is considered a bug
//!
//! The currently supported features are:
//!
//! - [x] parse a v1, v2 or hybrid torrent file
//!   - [x] a generic [`TorrentFile`]
//!   - [x] a specific variant [`torrent_file::V1TorrentFile`], [`torrent_file::V2TorrentFile`], or [`torrent_file::HybridTorrentFile`]
//!   - [ ] a specific combination `V1OrHybridTorrentFile` or `V2OrHybridTorrentFile`
//! - [x] parse a v1, v2 or hybrid magnet link
//!   - [x] a generic [`MagnetLink`]
//!   - [ ] a specific variant `V1MagnetLink`, `V2MagnetLink`, or `HybridMagnetLink`
//!   - [ ] a specific combination `V1OrHybridMagnetLink` or `V2OrHybridMagnetLink`
//! - [x] extract name, infohash and tracker information from a magnet/torrent
//! - [x] extract files from a torrent file
//! - [x] convert a torrent file to a magnet
//!
//! Pull requests are welcome for:
//!
//! - adding features, especially for modifying torrents
//! - adding tests, for example with non-unicode paths
//! - fixing bugs and handling corner-cases
//! - improving the developer experience to make high-level operations easier
//!
//! # Basic types
//!
//! HighTorrent provides utilities to extract information from
//! torrents/magnets, using the [`MagnetLink`](crate::magnet::MagnetLink) and
//! [`TorrentFile`](crate::torrent_file::TorrentFile) structures. Another useful
//! structure is [`InfoHash`](crate::hash::InfoHash) to parse torrent hashes.
//!
//! ## Examples
//!
//! Print trackers in a magnet link:
//!
//! ```rust
//! # use hightorrent::MagnetLink;
//! # let magnet_url = std::fs::read_to_string("tests/bittorrent-v1-emma-goldman.magnet").unwrap();
//! let magnet = MagnetLink::new(&magnet_url).unwrap();
//! assert_eq!(
//!   magnet.trackers()[0].as_str(),
//!   "http://tracker.tfile.co:80/announce",
//! );
//! ```
//!
//! List files in a torrent file:
//!
//! ```rust
//! # use hightorrent::TorrentFile;
//! # let torrent_file = std::fs::read("tests/bittorrent-v1-emma-goldman.torrent").unwrap();
//! let torrent = TorrentFile::from_slice(&torrent_file).unwrap();
//! assert_eq!(
//!   torrent.files().unwrap()[0].path.display().to_string(),
//!  "Anarchism and Other Essays/Goldman, Emma - Anarchism and Other Essays (Dover, 1969).JPG",
//! );
//! ```
//!
//! # Interoperability with torrent clients
//!
//! HighTorrent provides types which are not directly related to managing torrents,
//! but can be useful for interacting with other torrent software:
//!
//! - the [`Torrent`](crate::torrent::Torrent) struct and the [`ToTorrent`](crate::torrent::ToTorrent) to represent
//!   torrent state from a real Bittorrent client, such as in the [hightorrent_api](https://docs.rs/hightorrent_api/) crate
//! - the [`SingleTarget`](crate::target::SingleTarget) and [`MultiTarget`](crate::target::MultiTarget) structures
//!   to represent one or more torrents you wish to interact with; the contained stringy value is ambiguous, and can represent
//!   either a precise [`InfoHash`](crate::hash::InfoHash) or a libtorrent-compatible [`TorrentID`](crate::id::TorrentID) (truncated hash).

#![cfg_attr(docsrs, feature(doc_cfg))]
#![allow(rustdoc::redundant_explicit_links)]

#[macro_use]
extern crate serde;

mod hash;
pub use hash::{InfoHash, InfoHashError, TryInfoHash};

mod id;
pub use id::TorrentID;

mod list;
pub use list::TorrentList;

mod magnet;
pub use magnet::{MagnetLink, MagnetLinkError};

mod piece_length;
pub use piece_length::{PieceLength, PIECE_LENGTH_MAXIMUM};

mod torrent;
pub use torrent::{ToTorrent, ToTorrentContent, Torrent, TorrentContent};

mod torrent_file;
pub use torrent_file::{
    HybridMetaInfo, HybridTorrentFile, TorrentFile, TorrentFileError, V1MetaInfo, V1TorrentFile,
    V2MetaInfo, V2TorrentFile,
};

mod target;
pub use target::{MultiTarget, SingleTarget, ToSingleTarget};

mod tracker;
pub use tracker::{PeerSource, Tracker, TrackerError, TrackerScheme, TryIntoTracker};
