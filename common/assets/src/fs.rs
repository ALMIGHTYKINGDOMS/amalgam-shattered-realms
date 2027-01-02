use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use assets_manager::{
    BoxedError,
    hot_reloading::{EventSender, FsWatcherBuilder},
    source::{DirEntry, FileContent, FileSystem as RawFs, Source},
};
use hashbrown::HashSet;

/// Ordered list of extra asset folders (for example downloaded optional asset
/// packs). The first folder that has a file wins. Pack installation and
/// removal update this list at runtime; the asset cache holds a shared handle,
/// so new files are picked up on the next load.
#[derive(Debug, Default)]
pub struct AssetOverrides {
    dirs: RwLock<Vec<(PathBuf, RawFs)>>,
}

impl AssetOverrides {
    pub fn set(&self, paths: Vec<PathBuf>) {
        let mut dirs = Vec::new();
        for path in paths {
            match RawFs::new(&path) {
                Ok(raw) => dirs.push((path, raw)),
                Err(err) => tracing::warn!(
                    "Ignoring asset override folder {}: {}",
                    path.display(),
                    err
                ),
            }
        }
        *self.dirs.write().unwrap() = dirs;
    }

    pub fn add(&self, path: PathBuf) {
        let Ok(raw) = RawFs::new(&path) else {
            tracing::warn!("Ignoring asset override folder {}", path.display());
            return;
        };
        let mut dirs = self.dirs.write().unwrap();
        if !dirs.iter().any(|(existing, _)| existing == &path) {
            dirs.push((path, raw));
        }
    }

    pub fn remove(&self, path: &Path) {
        self.dirs.write().unwrap().retain(|(existing, _)| existing != path);
    }

    /// Resolve a file in the installed override folders. The first folder that
    /// has the file wins. Used for file streaming (music) that must read the
    /// file directly instead of going through the asset cache.
    pub fn resolve(&self, id: &str, ext: &str) -> Option<PathBuf> {
        let dirs = self.dirs.read().unwrap();
        for (_, raw) in dirs.iter() {
            if raw.exists(DirEntry::File(id, ext)) {
                return Some(raw.path_of(DirEntry::File(id, ext)));
            }
        }
        None
    }

    fn snapshot(&self) -> Vec<RawFs> {
        self.dirs
            .read()
            .unwrap()
            .iter()
            .map(|(_, raw)| raw.clone())
            .collect()
    }
}

/// Loads assets from the default path, then from `VELOREN_ASSETS_OVERRIDE` if it
/// is set, then from any installed optional asset packs.
#[derive(Debug, Clone)]
pub struct FileSystem {
    default: RawFs,
    overrides: Arc<AssetOverrides>,
}

impl FileSystem {
    pub fn new() -> io::Result<Self> {
        let default = RawFs::new(&*super::ASSETS_PATH)?;
        let overrides = super::overrides_handle().clone();
        if let Some(path) = std::env::var_os("VELOREN_ASSETS_OVERRIDE") {
            overrides.add(PathBuf::from(path));
        }

        let canary = fs::read_to_string(super::ASSETS_PATH.join("common").join("canary.canary"))
            .map_err(|e| io::Error::other(format!("failed to load canary asset: {}", e)))?;

        if !canary.starts_with("VELOREN_CANARY_MAGIC") {
            panic!("Canary asset `canary.canary` was present but did not contain the expected data. This *heavily* implies that you've not correctly set up Git LFS (Large File Storage). Visit `https://book.veloren.net/contributors/development-tools.html#git-lfs` for more information about setting up Git LFS.");
        }

        Ok(Self { default, overrides })
    }
}

impl Source for FileSystem {
    fn read(&self, id: &str, ext: &str) -> io::Result<FileContent<'_>> {
        for dir in self.overrides.snapshot() {
            match dir.read(id, ext) {
                Ok(content) => {
                    // The raw filesystem returns an owned buffer; move it out so
                    // the result does not borrow the temporary `dir` value.
                    let bytes = content.into_bytes();
                    return Ok(bytes.into());
                },
                Err(err) => {
                    if err.kind() != io::ErrorKind::NotFound {
                        let path = dir.path_of(DirEntry::File(id, ext));
                        tracing::warn!(
                            "Error reading \"{}\": {}. Falling back to default",
                            path.display(),
                            err
                        );
                    }
                },
            }
        }

        // If not found in overrides, try load from main asset path
        self.default.read(id, ext)
    }

    fn read_dir(&self, id: &str, f: &mut dyn FnMut(DirEntry)) -> io::Result<()> {
        // Read default assets directory first, then each override directory,
        // and call the callback once for every file or directory name. Actual
        // bytes are always read through `read` above, so overrides win even
        // though base names are listed first.
        let mut collected = HashSet::new();

        let mut f = |dir_entry: DirEntry| {
            let cache_id = match dir_entry {
                DirEntry::File(path, ext) => (path.to_owned(), Some(ext.to_owned())),
                DirEntry::Directory(path) => (path.to_owned(), None),
            };

            // on first hit, call the callback
            if collected.insert(cache_id) {
                f(dir_entry)
            }
        };

        let default_res = self.default.read_dir(id, &mut f);
        if let Err(err) = &default_res
            && err.kind() != io::ErrorKind::NotFound
        {
            return Err(io::Error::new(err.kind(), err.to_string()));
        }

        let mut last_err = default_res.err();
        let mut any_ok = last_err.is_none();
        for dir in self.overrides.snapshot() {
            match dir.read_dir(id, &mut f) {
                Ok(()) => {
                    any_ok = true;
                    last_err = None;
                },
                Err(err) => {
                    if err.kind() != io::ErrorKind::NotFound {
                        let path = dir.path_of(DirEntry::Directory(id));
                        tracing::warn!(
                            "Error reading \"{}\": {}. Falling back to default",
                            path.display(),
                            err
                        );
                    }
                    if last_err.is_none() {
                        last_err = Some(err);
                    }
                },
            }
        }

        if any_ok {
            Ok(())
        } else {
            Err(last_err.unwrap_or_else(|| io::Error::from(io::ErrorKind::NotFound)))
        }
    }

    fn exists(&self, entry: DirEntry) -> bool {
        self.overrides
            .snapshot()
            .iter()
            .any(|dir| dir.exists(entry))
            || self.default.exists(entry)
    }

    fn configure_hot_reloading(&self, events: EventSender) -> Result<(), BoxedError> {
        let mut builder = FsWatcherBuilder::new()?;

        for dir in self.overrides.snapshot() {
            builder.watch(dir.root().to_owned())?;
        }
        builder.watch(self.default.root().to_owned())?;

        builder.build(events);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    pub(super) enum FsNode<'a> {
        File(&'a str, &'a str),
        Dir(&'a str, Vec<FsNode<'a>>),
    }

    impl FileSystem {
        pub(super) fn scope<R>(f: &dyn Fn(FileSystem, &Path, &Path) -> R) -> R {
            let tempdir = tempfile::tempdir().expect("failed to get tempdir");
            let default = RawFs::new(tempdir.path())
                .expect("failed to create temporary filesystem for assets");

            let tempdir_override =
                tempfile::tempdir().expect("failed to get tempdir for overrides");

            // NOTE: we're using closure pattern here, because otherwise
            // tempdirs would get dropped about here, and run their
            // destructors, which would remove directories.
            // Instead they will get called at the end of this function,
            // after the test closure gets called.
            let overrides = AssetOverrides::default();
            overrides.set(vec![tempdir_override.path().to_path_buf()]);
            let this = Self {
                default,
                overrides: Arc::new(overrides),
            };

            f(this, tempdir.path(), tempdir_override.path())
        }

        pub(super) fn scope_with_overrides<R>(
            f: &dyn Fn(FileSystem, &Path, &[&Path]) -> R,
        ) -> R {
            let tempdir = tempfile::tempdir().expect("failed to get tempdir");
            let default = RawFs::new(tempdir.path())
                .expect("failed to create temporary filesystem for assets");
            let override_dirs: Vec<_> = (0..2)
                .map(|_| tempfile::tempdir().expect("failed to get tempdir for overrides"))
                .collect();
            let overrides = AssetOverrides::default();
            overrides.set(
                override_dirs
                    .iter()
                    .map(|dir| dir.path().to_path_buf())
                    .collect(),
            );
            let this = Self {
                default,
                overrides: Arc::new(overrides),
            };
            let paths: Vec<_> = override_dirs.iter().map(|dir| dir.path()).collect();
            let out = f(this, tempdir.path(), &paths);
            out
        }

        pub(super) fn read_to_str(&self, id: &str, ext: &str) -> String {
            std::str::from_utf8(self.read(id, ext).unwrap().as_ref())
                .unwrap()
                .to_owned()
        }

        pub(super) fn mock_file(dir: &Path, filename: &str, content: &str) {
            fs::write(dir.join(filename), content).unwrap();
        }

        pub(super) fn mock_tree(dir: &Path, tree: Vec<FsNode<'_>>) {
            fn create_mock_node(path: &Path, node: FsNode<'_>) {
                match node {
                    FsNode::File(name, content) => FileSystem::mock_file(path, name, content),
                    FsNode::Dir(name, entries) => {
                        for entry in entries {
                            fs::create_dir_all(path.join(name)).unwrap();
                            create_mock_node(&path.join(name), entry);
                        }
                    },
                }
            }

            for entry in tree {
                create_mock_node(dir, entry);
            }
        }
    }

    // -- Some basic tests for the DSL above

    #[test]
    fn test_mock_tree() {
        FileSystem::scope(&|fs, main_path, _override_path| {
            FileSystem::mock_tree(main_path, vec![FsNode::File("template.ron", "(5)")]);

            assert_eq!(fs.read_to_str("template", "ron"), "(5)");
        })
    }

    #[test]
    #[should_panic(expected = "assertion `left == right` failed")]
    fn test_mock_file_properly_fails() {
        FileSystem::scope(&|fs, main_path, _override_path| {
            FileSystem::mock_file(main_path, "template.ron", "(5)");

            assert_eq!(fs.read_to_str("template", "ron"), "(6)");
        })
    }

    // -- Now finally testing our FileSystem

    #[test]
    fn test_read_main() {
        FileSystem::scope(&|fs, main_path, _override_path| {
            FileSystem::mock_file(main_path, "template.ron", "(5)");

            assert_eq!(fs.read_to_str("template", "ron"), "(5)");
        })
    }

    #[test]
    fn test_read_override() {
        FileSystem::scope(&|fs, _main_path, override_path| {
            FileSystem::mock_file(override_path, "template.ron", "(5)");

            assert_eq!(fs.read_to_str("template", "ron"), "(5)");
        })
    }

    #[test]
    fn test_read_dir() {
        FileSystem::scope(&|fs, main_path, _override_path| {
            #[rustfmt::skip]
            FileSystem::mock_tree(main_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("template.ron", "(5)")
                ]),
            ]);

            assert_eq!(fs.read_to_str("entity.template", "ron"), "(5)");
        })
    }

    #[test]
    fn test_read_dirfile_override() {
        FileSystem::scope(&|fs, main_path, override_path| {
            #[rustfmt::skip]
            FileSystem::mock_tree(main_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("template.ron", "(5)")
                ]),
            ]);

            #[rustfmt::skip]
            FileSystem::mock_tree(override_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("template.ron", "(6)")
                ]),
            ]);

            assert_eq!(fs.read_to_str("entity.template", "ron"), "(6)");
        })
    }

    #[test]
    fn test_read_dirfile_override_only() {
        FileSystem::scope(&|fs, _main_path, override_path| {
            #[rustfmt::skip]
            FileSystem::mock_tree(override_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("template.ron", "(5)")
                ]),
            ]);

            assert_eq!(fs.read_to_str("entity.template", "ron"), "(5)");
        })
    }

    #[test]
    fn test_read_dirfile_partial_override() {
        FileSystem::scope(&|fs, main_path, override_path| {
            // creating dir with two files
            #[rustfmt::skip]
            FileSystem::mock_tree(main_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("template.ron", "(5)"),
                    FsNode::File("main.ron", "(7)")
                ]),
            ]);

            // overriding only template here, main is still same
            #[rustfmt::skip]
            FileSystem::mock_tree(override_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("template.ron", "(5)")
                ]),
            ]);

            assert_eq!(fs.read_to_str("entity.template", "ron"), "(5)");
            assert_eq!(fs.read_to_str("entity.main", "ron"), "(7)");
        })
    }

    #[test]
    // I still dont understand how this one can fails while
    // previous one doesn't, but that's why Source has two methods, I suppose.
    //
    // At the time of writing, broken implementation passed previous, but not
    // that one.
    //
    // P.s. the difference is that before we were asserting fs.read(), and this
    // time we're asserting fs.read_dir(), and apparently fs.read() works
    // independently of fs.read_dir().
    fn test_read_dir_actually() {
        FileSystem::scope(&|fs, main_path, override_path| {
            // creating dir with two files
            #[rustfmt::skip]
            FileSystem::mock_tree(main_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("template.ron", "(5)"),
                    FsNode::File("main.ron", "(7)")
                ]),
            ]);

            // overriding only template here, main is still same
            #[rustfmt::skip]
            FileSystem::mock_tree(override_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("template.ron", "(6)"),
                    FsNode::File("fun.ron", "(5)")
                ]),
            ]);

            let mut files: Vec<String> = vec![];
            let _ = fs.read_dir("entity", &mut |e: DirEntry| match e {
                DirEntry::File(path, ext) => files.push(format!("{path}.{ext}")),
                DirEntry::Directory(path) => files.push(format!("{path}/")),
            });
            files.sort();
            assert_eq!(files, vec![
                // override only
                "entity.fun.ron".to_owned(),
                // main only
                "entity.main.ron".to_owned(),
                // shared and overriden
                "entity.template.ron".to_owned(),
            ]);
        })
    }

    #[test]
    fn test_read_dir_notfound() {
        FileSystem::scope(&|fs, main_path, override_path| {
            // creating dir with two files
            #[rustfmt::skip]
            FileSystem::mock_tree(main_path, vec![
                FsNode::Dir("entity", vec![FsNode::File(
                    "template.ron",
                    "(5)",
                )])
            ]);

            // creating dir with two files
            #[rustfmt::skip]
            FileSystem::mock_tree(override_path, vec![
                FsNode::Dir("entity", vec![FsNode::File(
                    "template.ron",
                    "(5)",
                )])
            ]);

            // Reading non-existent file should report the error and a path
            //
            // NOTE: basically a guard for potential assets_manager regressions
            // since uh, things accidentally happened in the past.
            let res = fs.read("loadout.template", "ron");
            assert_eq!(res.as_ref().unwrap_err().kind(), io::ErrorKind::NotFound);
            let msg = format!("{:#?}", res.unwrap_err());
            // Windows reports the native separator (`loadout\template.ron`),
            // and the Debug format escapes each backslash once more. Normalize
            // both so the path check is the same on every platform.
            let normalized = msg.replace("\\\\", "/").replace('\\', "/");
            if !normalized.contains("loadout/template.ron") {
                panic!("error message doesn't contain path:\n{msg}");
            }
        })
    }
}

#[cfg(test)]
mod integration {
    use super::{tests::*, *};
    use assets_manager::{Asset, AssetCache, FileAsset, SharedString};
    use hashbrown::HashSet;
    use serde::Deserialize;
    use std::borrow::Cow;

    #[derive(Deserialize, Clone, Debug, PartialEq)]
    struct WowManifest {
        prefix: usize,
    }

    #[derive(Deserialize, Clone, Debug, PartialEq)]
    struct WowFragment {
        pieces: Vec<usize>,
    }

    #[derive(Deserialize, Clone, Debug, PartialEq)]
    struct WowAsset {
        prefix: usize,
        pieces: HashSet<usize>,
    }

    impl FileAsset for WowManifest {
        const EXTENSION: &'static str = "ron";

        fn from_bytes(bytes: Cow<[u8]>) -> Result<Self, BoxedError> {
            assets_manager::asset::load_ron(&bytes)
        }
    }

    impl FileAsset for WowFragment {
        const EXTENSION: &'static str = "json";

        fn from_bytes(bytes: Cow<[u8]>) -> Result<Self, BoxedError> {
            assets_manager::asset::load_json(&bytes)
        }
    }

    // Pattern trying to simulate our i18n bundle
    impl crate::Asset for WowAsset {
        fn load(cache: &AssetCache, path: &SharedString) -> Result<Self, BoxedError> {
            let manifest = cache
                .load::<WowManifest>(&[path, ".", "_manifest"].concat())?
                .cloned();

            let mut total_pieces = HashSet::new();

            for id in cache.load_rec_dir::<WowFragment>(path)?.read().ids() {
                match cache.load::<WowFragment>(id) {
                    Ok(handle) => {
                        let WowFragment { pieces } = &handle.read().clone();
                        for piece in pieces {
                            if !total_pieces.insert(*piece) {
                                panic!("duplicate piece ({piece}) in: {id}");
                            }
                        }
                    },
                    // In i18n we warn here, but panics are more visible for
                    // tests, and errors shouldn't really be happening here.
                    //
                    // Probably.
                    Err(err) => panic!("error during loading: {id}\n{err:#?}"),
                }
            }

            Ok(Self {
                prefix: manifest.prefix,
                pieces: total_pieces,
            })
        }
    }

    #[test]
    fn test_read_dir() {
        FileSystem::scope(&|fs, main_path, _override_path| {
            #[rustfmt::skip]
            FileSystem::mock_tree(main_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("_manifest.ron", "(prefix: 5)"),
                    FsNode::File("first.json", r#"{"pieces": [1, 2]}"#),
                    FsNode::File("second.json", r#"{"pieces": [3, 4]}"#),
                ]),
            ]);

            let cache = AssetCache::with_source(fs);
            let asset = WowAsset::load(&cache, &"entity".into()).unwrap();
            assert_eq!(asset, WowAsset {
                prefix: 5,
                pieces: [1, 2, 3, 4].into(),
            });
        })
    }

    #[test]
    fn test_read_dir_override() {
        FileSystem::scope(&|fs, main_path, override_path| {
            #[rustfmt::skip]
            FileSystem::mock_tree(main_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("_manifest.ron", "(prefix: 5)"),
                    FsNode::File("first.json", r#"{"pieces": [1, 2]}"#),
                    FsNode::File("second.json", r#"{"pieces": [3, 4]}"#),
                ]),
            ]);

            #[rustfmt::skip]
            FileSystem::mock_tree(override_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("_manifest.ron", "(prefix: 5)"),
                    FsNode::File("first.json", r#"{"pieces": [5, 6]}"#),
                    FsNode::File("second.json", r#"{"pieces": [3, 4]}"#),
                ]),
            ]);

            let cache = AssetCache::with_source(fs);
            let asset = WowAsset::load(&cache, &"entity".into()).unwrap();
            assert_eq!(asset, WowAsset {
                prefix: 5,
                pieces: [5, 6, 3, 4].into(),
            });
        })
    }

    #[test]
    fn test_read_dir_partial_override() {
        FileSystem::scope(&|fs, main_path, override_path| {
            #[rustfmt::skip]
            FileSystem::mock_tree(main_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("_manifest.ron", "(prefix: 5)"),
                    FsNode::File("first.json", r#"{"pieces": [1, 2]}"#),
                    FsNode::File("second.json", r#"{"pieces": [3, 4]}"#),
                ]),
            ]);

            #[rustfmt::skip]
            FileSystem::mock_tree(override_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("_manifest.ron", "(prefix: 5)"),
                    // overriding only one of the files
                    FsNode::File("first.json", r#"{"pieces": [5, 6]}"#),
                ]),
            ]);

            let cache = AssetCache::with_source(fs);
            let asset = WowAsset::load(&cache, &"entity".into()).unwrap();
            assert_eq!(asset, WowAsset {
                prefix: 5,
                pieces: [5, 6, 3, 4].into(),
            });
        })
    }

    #[test]
    fn test_read_dir_partial_nested_override() {
        FileSystem::scope(&|fs, main_path, override_path| {
            #[rustfmt::skip]
            FileSystem::mock_tree(main_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("_manifest.ron", "(prefix: 5)"),
                    FsNode::Dir("nest", vec![
                        FsNode::File("first.json", r#"{"pieces": [1, 2]}"#),
                        FsNode::File("second.json", r#"{"pieces": [3, 4]}"#),
                    ]),
                ]),
            ]);

            #[rustfmt::skip]
            FileSystem::mock_tree(override_path, vec![
                FsNode::Dir("entity", vec![
                    FsNode::File("_manifest.ron", "(prefix: 7)"),
                    FsNode::Dir("nest", vec![
                        // overriding only one file, nested into directory
                        FsNode::File("first.json", r#"{"pieces": [5, 6]}"#),
                    ]),
                ]),
            ]);

            let cache = AssetCache::with_source(fs);
            let asset = WowAsset::load(&cache, &"entity".into()).unwrap();
            assert_eq!(asset, WowAsset {
                prefix: 7,
                pieces: [5, 6, 3, 4].into(),
            });
        })
    }

    #[test]
    fn test_multiple_overrides_first_wins_and_runtime_remove() {
        FileSystem::scope_with_overrides(&|fs, main_path, overrides| {
            FileSystem::mock_file(main_path, "a.ron", "(1)");
            FileSystem::mock_file(overrides[0], "a.ron", "(2)");
            FileSystem::mock_file(overrides[1], "a.ron", "(3)");
            FileSystem::mock_file(overrides[1], "b.ron", "(4)");

            assert_eq!(fs.read_to_str("a", "ron"), "(2)");
            assert_eq!(fs.read_to_str("b", "ron"), "(4)");

            fs.overrides.remove(overrides[0]);
            assert_eq!(fs.read_to_str("a", "ron"), "(3)");
        })
    }
}
