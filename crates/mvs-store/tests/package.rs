//! The package layer laid over a store: it adds entries to every kind, the sim's included, never replaces one of the
//! base's but the ones it names as merged, is read only for the active packages, and the mod layer sits over it.

use std::path::{Path, PathBuf};

use mvs_store::layer::{LAYER_FORMAT, LayerManifest, layer_dir, write_layer};
use mvs_store::manage::write_manifest;
use mvs_store::package::{
    Active, LayerPackage, PACKAGE_FORMAT, PACKAGE_MANIFEST, PackageManifest, package_dir, write_packages,
};
use mvs_store::writer::PackWriter;
use mvs_store::{KindRecord, Manifest, STORE_FORMAT, Store};

fn tmp_dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn pack(dir: &Path, file: &str, entries: &[(&str, &str)]) -> KindRecord {
    let mut w = PackWriter::create(&dir.join(file)).unwrap();
    for (p, text) in entries {
        w.add(p, "application/json", text.as_bytes()).unwrap();
    }
    let s = w.finish().unwrap();
    KindRecord {
        version: 1,
        file: file.into(),
        entries: s.entries,
        bytes: s.bytes,
        failed: 0,
        partial: false,
        reads: Default::default(),
    }
}

fn kinds(list: Vec<(&str, KindRecord)>) -> indexmap::IndexMap<String, KindRecord> {
    list.into_iter().map(|(k, r)| (k.to_string(), r)).collect()
}

/// A base of `fighter` and `gamedata` (with a shared list `/G/List.List`), and a package layer of one package, `jason`,
/// adding an entry to each and giving the list anew, named as merged.
fn store(dir: &Path) -> (Manifest, PackageManifest) {
    let base = Manifest {
        format: STORE_FORMAT,
        build_id: "b1".into(),
        catalog: None,
        catalog_version: None,
        kinds: kinds(vec![
            ("fighter", pack(dir, "fighter@1-a.pack", &[("/F/A.A", "\"beta a\"")])),
            ("gamedata", pack(dir, "gamedata@1-a.pack", &[("/G/A.A", "\"beta g\""), ("/G/List.List", "[\"a\"]")])),
        ]),
    };
    write_manifest(dir, &base).unwrap();
    let layer = package_dir(dir);
    std::fs::create_dir_all(&layer).unwrap();
    let m = PackageManifest {
        format: PACKAGE_FORMAT,
        build_id: "b1".into(),
        packages: vec![LayerPackage { key: "jason".into(), version: "1".into(), hash: "ab12".into() }],
        base: base.kinds.iter().map(|(k, r)| (k.clone(), r.file.clone())).collect(),
        kinds: kinds(vec![
            ("fighter", pack(&layer, "fighter@1-p.pack", &[("/F/J.J", "\"pkg j\"")])),
            (
                "gamedata",
                pack(&layer, "gamedata@1-p.pack", &[("/G/J.J", "\"pkg g\""), ("/G/List.List", "[\"a\",\"j\"]")]),
            ),
        ]),
        merged: [("gamedata".to_string(), vec!["/G/List.List".to_string()])].into_iter().collect(),
    };
    write_packages(&layer, &m).unwrap();
    // (no mod layer left from another test's run)
    let _ = std::fs::remove_dir_all(layer_dir(dir));
    (base, m)
}

/// A mod layer over `fighter` built over the package set `packages`.
fn mod_layer(dir: &Path, base: &Manifest, packages: &str) {
    let layer = layer_dir(dir);
    std::fs::create_dir_all(&layer).unwrap();
    let m = LayerManifest {
        format: LAYER_FORMAT,
        build_id: "b1".into(),
        mods: Vec::new(),
        base: base.kinds.iter().map(|(k, r)| (k.clone(), r.file.clone())).collect(),
        kinds: kinds(vec![("fighter", pack(&layer, "fighter@1-m.pack", &[("/F/J.J", "\"mod j\"")]))]),
        packages: packages.into(),
    };
    write_layer(&layer, &m).unwrap();
}

fn text(s: &Store, kind: &str, path: &str) -> String {
    String::from_utf8(s.kind(kind).unwrap().bytes(path).unwrap()).unwrap()
}

#[test]
fn a_package_adds_to_every_kind_and_gives_its_merged_lists() {
    let dir = tmp_dir("package-adds");
    let (base, m) = store(&dir);
    let s = Store::open(&dir).unwrap();
    assert_eq!(s.packages_layer().map(PackageManifest::id), Some(m.id()));
    assert_eq!(m.id(), "jason@1#ab12");
    // the manifest stays the base's
    let json = |m: &Manifest| serde_json::to_string(m).unwrap();
    assert_eq!(json(s.manifest()), json(&base));
    let g = s.kind("gamedata").unwrap();
    assert_eq!(g.paths().collect::<Vec<_>>(), ["/G/A.A", "/G/J.J", "/G/List.List"]);
    assert_eq!(text(&s, "gamedata", "/G/A.A"), "\"beta g\"");
    assert_eq!(text(&s, "gamedata", "/G/J.J"), "\"pkg g\"");
    assert_eq!(text(&s, "gamedata", "/G/List.List"), "[\"a\",\"j\"]");
    assert_eq!(text(&s, "fighter", "/F/J.J"), "\"pkg j\"");
    assert_eq!(text(&s, "fighter", "/F/A.A"), "\"beta a\"");
    // the active list names it
    let s = Store::open_with(&dir, &Active::Keys(vec!["jason".into()])).unwrap();
    assert_eq!(text(&s, "gamedata", "/G/J.J"), "\"pkg g\"");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn off_or_another_set_reads_the_base_alone() {
    let dir = tmp_dir("package-off");
    store(&dir);
    for active in [Active::None, Active::Keys(Vec::new()), Active::Keys(vec!["jason".into(), "other".into()])] {
        let s = Store::open_with(&dir, &active).unwrap();
        assert!(s.packages_layer().is_none(), "{active:?}");
        let g = s.kind("gamedata").unwrap();
        assert_eq!(g.paths().collect::<Vec<_>>(), ["/G/A.A", "/G/List.List"], "{active:?}");
        assert_eq!(text(&s, "gamedata", "/G/List.List"), "[\"a\"]", "{active:?}");
        assert!(!s.kind("fighter").unwrap().has("/F/J.J"), "{active:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_stale_or_broken_layer_is_ignored() {
    let dir = tmp_dir("package-stale");
    let (mut base, _) = store(&dir);
    base.kinds.insert("fighter".into(), pack(&dir, "fighter@1-b.pack", &[("/F/A.A", "\"beta a2\"")]));
    write_manifest(&dir, &base).unwrap();
    let s = Store::open(&dir).unwrap();
    assert!(s.packages_layer().is_none());
    assert!(!s.kind("gamedata").unwrap().has("/G/J.J"));

    store(&dir);
    std::fs::write(package_dir(&dir).join(PACKAGE_MANIFEST), b"{ not json").unwrap();
    let s = Store::open(&dir).unwrap();
    assert!(s.packages_layer().is_none());
    assert_eq!(text(&s, "gamedata", "/G/List.List"), "[\"a\"]");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_package_that_replaces_the_base_or_lost_a_pack_does_not_open() {
    let dir = tmp_dir("package-replaces");
    let (base, mut m) = store(&dir);
    // the list given anew but not named as merged
    m.merged.clear();
    write_packages(&package_dir(&dir), &m).unwrap();
    let s = Store::open(&dir).unwrap();
    let e = s.kind("gamedata").err().expect("refused").to_string();
    assert!(e.contains("/G/List.List") && e.contains("only adds"), "{e}");
    assert_eq!(text(&s, "fighter", "/F/J.J"), "\"pkg j\"", "a kind it only adds to opens");

    // one of the base's entries given anew
    let (_, mut m) = store(&dir);
    m.kinds.insert("fighter".into(), pack(&package_dir(&dir), "fighter@1-q.pack", &[("/F/A.A", "\"pkg a\"")]));
    write_packages(&package_dir(&dir), &m).unwrap();
    assert!(Store::open(&dir).unwrap().kind("fighter").is_err());

    // a pack gone: an error, not the base alone (his entries are the match's)
    store(&dir);
    std::fs::remove_file(package_dir(&dir).join("gamedata@1-p.pack")).unwrap();
    assert!(Store::open(&dir).unwrap().kind("gamedata").is_err());
    let _ = base;
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_mod_layer_sits_over_the_packages_it_was_built_with() {
    let dir = tmp_dir("package-mods");
    let (base, m) = store(&dir);
    mod_layer(&dir, &base, &m.id());
    let s = Store::open(&dir).unwrap();
    assert!(s.mods_layer().is_some());
    assert_eq!(text(&s, "fighter", "/F/J.J"), "\"mod j\"");
    assert_eq!(text(&s, "gamedata", "/G/J.J"), "\"pkg g\"");
    assert_eq!(s.kind("fighter").unwrap().paths().collect::<Vec<_>>(), ["/F/A.A", "/F/J.J"]);
    // without mods: the packages stay
    let b = s.base();
    assert!(b.mods_layer().is_none());
    assert!(b.packages_layer().is_some());
    assert_eq!(text(&b, "fighter", "/F/J.J"), "\"pkg j\"");

    // packages off: a mod layer built over them is stale
    let s = Store::open_with(&dir, &Active::None).unwrap();
    assert!(s.mods_layer().is_none());
    assert!(!s.kind("fighter").unwrap().has("/F/J.J"));

    // a mod layer built with no packages, the packages on: stale
    mod_layer(&dir, &base, "");
    let s = Store::open(&dir).unwrap();
    assert!(s.mods_layer().is_none());
    assert_eq!(text(&s, "fighter", "/F/J.J"), "\"pkg j\"");
    assert!(Store::open_with(&dir, &Active::None).unwrap().mods_layer().is_some());
    std::fs::remove_dir_all(&dir).unwrap();
}
