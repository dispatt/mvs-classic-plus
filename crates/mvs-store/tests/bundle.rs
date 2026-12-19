//! A package made from two stores and laid over the base as its layer: the layered store reads as the store it was
//! made from, entry for entry; a package that does not fit, or clashes with another, leaves the layer as it was.

use std::path::{Path, PathBuf};

use mvs_store::bundle::{BUNDLE_MANIFEST, Installed, build_layer, layer_is, make, read_installed};
use mvs_store::manage::write_manifest;
use mvs_store::package::package_dir;
use mvs_store::writer::PackWriter;
use mvs_store::{KindRecord, Manifest, STORE_FORMAT, Store};

fn tmp_dir(name: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn pack(dir: &Path, file: &str, entries: &[(&str, &[u8])]) -> KindRecord {
    let mut w = PackWriter::create(&dir.join(file)).unwrap();
    for (p, b) in entries {
        let ty = if b.first() == Some(&b'{') || b.first() == Some(&b'[') {
            "application/json"
        } else {
            "application/octet-stream"
        };
        w.add(p, ty, b).unwrap();
    }
    let s = w.finish().unwrap();
    KindRecord {
        version: 3,
        file: file.into(),
        entries: s.entries,
        bytes: s.bytes,
        failed: 0,
        partial: false,
        reads: Default::default(),
    }
}

/// A container entry with no body: tag, header length, header, zeros to 16.
fn header(json: &str) -> Vec<u8> {
    let mut b = b"MVMS".to_vec();
    b.extend_from_slice(&(json.len() as u32).to_le_bytes());
    b.extend_from_slice(json.as_bytes());
    b.resize((8 + json.len()).next_multiple_of(16), 0);
    b
}

/// A store in `dir` of three kinds: `gamedata` (a list), `ui` (a menu), `menuscene` (a podium header); `extra` the
/// package's additions when given.
fn store(dir: &Path, build: &str, extra: Option<&str>) -> Manifest {
    std::fs::create_dir_all(dir).unwrap();
    let (list, menu, podium) = match extra {
        None => {
            (r#"{"trees":{"a":1}}"#.to_owned(), r#"{"roster":["a","b"],"n":1}"#.to_owned(), header(r#"{"spots":[1]}"#))
        }
        Some(k) => (
            format!(r#"{{"trees":{{"a":1,"{k}":2}}}}"#),
            format!(r#"{{"roster":["a","{k}","b"],"n":"{k}"}}"#),
            header(&format!(r#"{{"spots":[1,"{k}"]}}"#)),
        ),
    };
    let own = extra.map(|k| format!("/G/{k}.{k}"));
    let own_bytes = extra.map(|k| format!(r#"{{"fighter":"{k}"}}"#));
    let mut g: Vec<(&str, &[u8])> = vec![("/G/A.A", b"{\"x\":1}"), ("/G/BotTrees.BotTrees", list.as_bytes())];
    if let (Some(p), Some(b)) = (&own, &own_bytes) {
        g.push((p, b.as_bytes()));
    }
    let m = Manifest {
        format: STORE_FORMAT,
        build_id: build.into(),
        catalog: None,
        catalog_version: None,
        kinds: [
            ("gamedata".to_string(), pack(dir, "gamedata@3-a.pack", &g)),
            ("ui".to_string(), pack(dir, "ui@3-a.pack", &[("/Ui/menu.menu", menu.as_bytes())])),
            ("menuscene".to_string(), pack(dir, "menuscene@3-a.pack", &[("/M/Podium.Podium", &podium)])),
        ]
        .into_iter()
        .collect(),
    };
    write_manifest(dir, &m).unwrap();
    m
}

fn bytes(s: &Store, kind: &str, p: &str) -> Vec<u8> {
    s.kind(kind).unwrap().bytes(p).unwrap()
}

/// Every entry of `want` reads the same from `got`, and `got` has no other.
fn same_store(got: &Store, want: &Store) {
    for kind in want.manifest().kinds.keys() {
        let (g, w) = (got.kind(kind).unwrap(), want.kind(kind).unwrap());
        assert_eq!(g.paths().collect::<Vec<_>>(), w.paths().collect::<Vec<_>>(), "{kind}");
        for p in w.paths() {
            assert_eq!(g.bytes(p).unwrap(), w.bytes(p).unwrap(), "{kind} {p}");
            assert_eq!(g.content_type(p), w.content_type(p), "{kind} {p}");
        }
    }
}

fn made(root: &Path, key: &str) -> Installed {
    let with = root.join(format!("with-{key}"));
    store(&with, "b1", Some(key));
    let out = root.join(format!("pkg-{key}"));
    let m = make(&root.join("base"), &with, key, &key.to_uppercase(), "1.0", &out).unwrap();
    assert_eq!(m.added.get("gamedata"), Some(&1));
    assert_eq!(m.merged.values().map(Vec::len).sum::<usize>(), 3);
    read_installed(&out, &format!("hash-{key}")).unwrap()
}

#[test]
fn base_and_package_read_as_the_store_it_was_made_from() {
    let root = tmp_dir("bundle-same");
    store(&root.join("base"), "b1", None);
    let jason = made(&root, "jason");
    let want = [("jason".to_owned(), "hash-jason".to_owned())];
    assert!(layer_is(&root.join("base"), &[]) && !layer_is(&root.join("base"), &want));
    let m = build_layer(&root.join("base"), std::slice::from_ref(&jason)).unwrap().unwrap();
    assert_eq!(m.id(), "jason@1.0#hash-jason");
    // the layer is the one of exactly these packages: not of none, nor of another build of him
    assert!(layer_is(&root.join("base"), &want) && !layer_is(&root.join("base"), &[]));
    assert!(!layer_is(&root.join("base"), &[("jason".to_owned(), "hash-other".to_owned())]));
    let got = Store::open(root.join("base")).unwrap();
    same_store(&got, &Store::open(root.join("with-jason")).unwrap());
    // a row added to the roster, a value replaced
    assert_eq!(bytes(&got, "ui", "/Ui/menu.menu"), br#"{"roster":["a","jason","b"],"n":"jason"}"#);
    // off: the base alone
    let off = Store::open_with(root.join("base"), &mvs_store::package::Active::None).unwrap();
    assert_eq!(bytes(&off, "gamedata", "/G/BotTrees.BotTrees"), br#"{"trees":{"a":1}}"#);
    // removed: no layer
    assert!(build_layer(&root.join("base"), &[]).unwrap().is_none());
    assert!(!package_dir(&root.join("base")).exists());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn two_packages_lay_their_rows_in_key_order() {
    let root = tmp_dir("bundle-two");
    store(&root.join("base"), "b1", None);
    let (jason, freddy) = (made(&root, "jason"), made(&root, "freddy"));
    // both replaced one value: the second replacement no longer fits
    let e = build_layer(&root.join("base"), &[jason.clone(), freddy.clone()]).unwrap_err().to_string();
    assert!(e.contains("/Ui/menu.menu") && e.contains("/n") && e.contains("does not fit"), "{e}");
    assert!(!package_dir(&root.join("base")).exists(), "the layer as it was");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_package_that_does_not_fit_leaves_the_layer() {
    let root = tmp_dir("bundle-misfit");
    store(&root.join("base"), "b1", None);
    let jason = made(&root, "jason");
    build_layer(&root.join("base"), std::slice::from_ref(&jason)).unwrap();
    // another build of the game files
    let other = root.join("other");
    store(&other, "b2", None);
    let e = build_layer(&other, std::slice::from_ref(&jason)).unwrap_err().to_string();
    assert!(e.contains("build b1") && e.contains("b2"), "{e}");
    // the same key twice
    let e = build_layer(&root.join("base"), &[jason.clone(), jason.clone()]).unwrap_err().to_string();
    assert!(e.contains("two packages"), "{e}");
    // the layer built first is still there and read
    let s = Store::open(root.join("base")).unwrap();
    assert!(s.kind("gamedata").unwrap().has("/G/jason.jason"));
    assert!(jason.dir.join(BUNDLE_MANIFEST).exists());
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn make_refuses_what_is_not_an_addition() {
    let root = tmp_dir("bundle-refuse");
    let base = root.join("base");
    store(&base, "b1", None);
    // an entry dropped
    let with = root.join("with");
    let mut m = store(&with, "b1", None);
    m.kinds.insert("ui".into(), pack(&with, "ui@3-b.pack", &[]));
    write_manifest(&with, &m).unwrap();
    let e = make(&base, &with, "x", "X", "1", &root.join("p1")).unwrap_err().to_string();
    assert!(e.contains("dropped"), "{e}");
    // a binary entry changed
    m.kinds.insert("ui".into(), pack(&with, "ui@3-c.pack", &[("/Ui/menu.menu", b"\x01\x02")]));
    write_manifest(&with, &m).unwrap();
    let e = make(&base, &with, "x", "X", "1", &root.join("p2")).unwrap_err().to_string();
    assert!(e.contains("not JSON"), "{e}");
    // another build
    store(&with, "b9", Some("x"));
    assert!(make(&base, &with, "x", "X", "1", &root.join("p3")).is_err());
    std::fs::remove_dir_all(&root).unwrap();
}
