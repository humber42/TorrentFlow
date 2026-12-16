// Modified by TorrentFlow contributors, 2026. SPDX-License-Identifier: Apache-2.0
mod fs;
mod opened_file;
mod sparse;

pub use fs::{SelectedStorageFactory, FilesystemStorage, FilesystemStorageFactory};
pub use opened_file::OurFileExt;
