# HighTorrent

<!-- cargo-rdme start -->

HighTorrent is a high-level library for reading Bittorrent v1, v2 and hybrid torrents.

## Features

**Note: this library does not provide network features to query the DHT and/or download torrents.**

The goal is not to have most features or be the fastest, but to be easy to use
and hard to misuse:

- a torrent which is valid according to [libtorrent](https://libtorrent.org/) but is not accepted by
  hightorrent is considered a bug
- a function/method which crashes (due to `unwrap`) is considered a bug
- a high-level operation which is not easy to perform is considered a bug

The currently supported features are:

- [x] parse a v1, v2 or hybrid torrent file
  - [x] a generic [`TorrentFile`](https://docs.rs/hightorrent/latest/hightorrent/torrent_file/struct.TorrentFile.html)
  - [x] a specific variant [`torrent_file::V1TorrentFile`](https://docs.rs/hightorrent/latest/hightorrent/torrent_file/v1/struct.V1TorrentFile.html), [`torrent_file::V2TorrentFile`](https://docs.rs/hightorrent/latest/hightorrent/torrent_file/v2/struct.V2TorrentFile.html), or [`torrent_file::HybridTorrentFile`](https://docs.rs/hightorrent/latest/hightorrent/torrent_file/hybrid/struct.HybridTorrentFile.html)
  - [ ] a specific combination `V1OrHybridTorrentFile` or `V2OrHybridTorrentFile`
- [x] parse a v1, v2 or hybrid magnet link
  - [x] a generic [`MagnetLink`](https://docs.rs/hightorrent/latest/hightorrent/magnet/struct.MagnetLink.html)
  - [ ] a specific variant `V1MagnetLink`, `V2MagnetLink`, or `HybridMagnetLink`
  - [ ] a specific combination `V1OrHybridMagnetLink` or `V2OrHybridMagnetLink`
- [x] extract name, infohash and tracker information from a magnet/torrent
- [x] extract files from a torrent file
- [x] convert a torrent file to a magnet

Pull requests are welcome for:

- adding features, especially for modifying torrents
- adding tests, for example with non-unicode paths
- fixing bugs and handling corner-cases
- improving the developer experience to make high-level operations easier

## Basic types

HighTorrent provides utilities to extract information from
torrents/magnets, using the [`MagnetLink`](https://docs.rs/hightorrent/latest/hightorrent/magnet/struct.MagnetLink.html) and
[`TorrentFile`](https://docs.rs/hightorrent/latest/hightorrent/torrent_file/struct.TorrentFile.html) structures. Another useful
structure is [`InfoHash`](https://docs.rs/hightorrent/latest/hightorrent/hash/enum.InfoHash.html) to parse torrent hashes.

### Examples

Print trackers in a magnet link:

```rust
let magnet = MagnetLink::new(&magnet_url).unwrap();
assert_eq!(
  magnet.trackers()[0].as_str(),
  "http://tracker.tfile.co:80/announce",
);
```

List files in a torrent file:

```rust
let torrent = TorrentFile::from_slice(&torrent_file).unwrap();
assert_eq!(
  torrent.files().unwrap()[0].path.display().to_string(),
 "Anarchism and Other Essays/Goldman, Emma - Anarchism and Other Essays (Dover, 1969).JPG",
);
```

## Interoperability with torrent clients

HighTorrent provides types which are not directly related to managing torrents,
but can be useful for interacting with other torrent software:

- the [`Torrent`](https://docs.rs/hightorrent/latest/hightorrent/torrent/struct.Torrent.html) struct and the [`ToTorrent`](https://docs.rs/hightorrent/latest/hightorrent/torrent/trait.ToTorrent.html) to represent
  torrent state from a real Bittorrent client, such as in the [hightorrent_api](https://docs.rs/hightorrent_api/) crate
- the [`SingleTarget`](https://docs.rs/hightorrent/latest/hightorrent/target/struct.SingleTarget.html) and [`MultiTarget`](https://docs.rs/hightorrent/latest/hightorrent/target/enum.MultiTarget.html) structures
  to represent one or more torrents you wish to interact with; the contained stringy value is ambiguous, and can represent
  either a precise [`InfoHash`](https://docs.rs/hightorrent/latest/hightorrent/hash/enum.InfoHash.html) or a libtorrent-compatible [`TorrentID`](https://docs.rs/hightorrent/latest/hightorrent/id/struct.TorrentID.html) (truncated hash).

<!-- cargo-rdme end -->

# Related projects

- [intermodal](https://github.com/casey/intermodal): CLI program for managing torrents, but does not expose a library crate

Do you know other related Rust projects? Please let us know.

This library was developed as part of the TorrentManager project, because there was no high-level library to read magnet links and torrent files that would support Bittorrent v2 torrents. New features will be added as they are required by the larger project, but suggestions are welcome if this library can benefit other people and projects as well.

# Contribution

Contributions are welcome. Here are the steps to make sure your contribution gets merged:

- open a PR on [Github angrynode/hightorrent](https://github.com/angrynode/hightorrent/).
- make sure tests pass with `just check`; it's running more steps than just `cargo test`
- if you changed the Rust crate docs, don't forget to run `cargo rdme` to update the README

If you don't have those dependencies (`just`, `cargo-rdme`), you can setup a temporary development environment with [Nix](https://nixos.org/) by running `nix develop`.

# Running tests

From the repository root, run `cargo test`. To run advanced tests using rust nightly as used in CI, run `scripts/pre-commit.sh`. To run the test verifying that error cases from libtorrent are properly handled (which is normally ignored), run `cargo test -- --ignored`.

# Possible improvements for v1

- [x] hand-implement errors to remove snafu dependency
- [ ] provide one-off methods to read name/hash from torrent/magnet
- [ ] store hashes as integers (not strings) for optimization
- [ ] make Tracker differentiate HTTP/HTTPS trackers
- [ ] implement MultiTarget filtering, including boolean logic (AND/OR/XOR)
- [x] provide more information for TorrentFile (eg. files list)
- [ ] consider replacing Torrent with a trait
- [ ] implement more libtorrent tests (28/41 wrongful successes as of 03/28/2025)

# License

GNU AGPL v3
