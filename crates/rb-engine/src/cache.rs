//! JSON-based `blake3` incremental parse cache (`<out>/.rb-cache.json`).

use crate::parser::{RawCall, RawImport};
use rb_core::{Diagnostic, RbError, SymbolNode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Default filename for the incremental parse cache stored in `--out`.
pub const CACHE_FILE_NAME: &str = ".rb-cache.json";

/// Schema version for `.rb-cache.json`. Mismatched versions trigger a clean reparse.
pub const CACHE_SCHEMA_VERSION: u32 = 2;

/// Cached per-file parse artifacts keyed by `blake3` content hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedFileEntry {
    pub blake3_hash: String,
    pub symbols: Vec<SymbolNode>,
    pub raw_imports: Vec<RawImport>,
    pub raw_calls: Vec<RawCall>,
    pub diagnostics: Vec<Diagnostic>,
}

/// On-disk JSON cache mapping canonical relative POSIX `file_path` -> [`CachedFileEntry`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParseCache {
    pub version: u32,
    pub entries: BTreeMap<String, CachedFileEntry>,
}

impl Default for ParseCache {
    fn default() -> Self {
        Self::empty()
    }
}

impl ParseCache {
    /// Creates an empty cache with the current schema version.
    pub fn empty() -> Self {
        Self {
            version: CACHE_SCHEMA_VERSION,
            entries: BTreeMap::new(),
        }
    }

    /// Loads `.rb-cache.json` safely, falling back to an empty cache if missing,
    /// unreadable, corrupt, or from a different schema version.
    pub fn load(path: &Path) -> Self {
        let Ok(contents) = fs::read_to_string(path) else {
            return Self::empty();
        };
        let Ok(parsed) = serde_json::from_str::<Self>(&contents) else {
            return Self::empty();
        };
        if parsed.version != CACHE_SCHEMA_VERSION {
            return Self::empty();
        }
        parsed
    }

    /// Persists the cache deterministically as pretty-printed JSON.
    pub fn save(&self, path: &Path) -> Result<(), RbError> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|err| RbError::Io {
                    context: format!("creating cache directory `{}`", parent.display()),
                    message: err.to_string(),
                })?;
            }
        }
        let mut json =
            serde_json::to_string_pretty(self).map_err(|err| RbError::Serialization {
                message: err.to_string(),
            })?;
        json.push('\n');
        fs::write(path, json).map_err(|err| RbError::Io {
            context: format!("writing cache file `{}`", path.display()),
            message: err.to_string(),
        })
    }
}
