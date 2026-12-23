//! The cosmetic files laid over a store: only the listed ones, only what the store lacks, never a kind of the sim's.

use std::path::{Path, PathBuf};

use mvs_store::cosmetics::{Cosmetics, Counts, LIST, listed, set_listed};
use mvs_store::manage::write_manifest;
use mvs_store::writer::PackWriter;
use mvs_store::{KindRecord, Manifest, STORE_FORMAT, Store};
use serde_json::{Value, json};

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

/// A store of one `texture` entry.
fn store(dir: &Path) {
    let kinds = [("texture".to_string(), pack(dir, "texture@1-a.pack", &[("/T/A.A", "\"beta a\"")]))];
    let base = Manifest {
        format: STORE_FORMAT,
        build_id: "b1".into(),
        catalog: None,
        catalog_version: None,
        kinds: kinds.into_iter().collect(),
    };
    write_manifest(dir, &base).unwrap();
}

/// A cosmetics file at `to` of `kind`'s `entries`, `edit` changing its manifest.
fn file(to: &Path, kind: &str, entries: &[(&str, &str)], edit: impl Fn(&mut Value)) {
    let dir = to.parent().unwrap();
    pack(dir, "part.pack", entries);
    let bytes = std::fs::read(dir.join("part.pack")).unwrap();
    std::fs::remove_file(dir.join("part.pack")).unwrap();
    let skin = json!({ "name": "S1", "look": { "name": "S1" }, "meshes": {}, "slots": {},
        "menu": { "name": "S1", "isDefault": false } });
    let taunt = json!({ "montages": {}, "table": { "Mod_T": {}, "Plain_T": {} },
        "menu": [{ "path": "/Game/Mod_T.Mod_T" }, { "path": "/Game/Plain_T.Plain_T" }] });
    let mut manifest = json!({ "format": 1, "buildId": "b1", "label": "Test", "packs": { kind: "k.pack" },
        "fighters": { "shaggy": [skin] }, "taunts": { "shaggy": taunt } });
    edit(&mut manifest);
    // (the head's own length moves the pack: a few rounds settle it)
    let mut at = 0;
    let head = loop {
        let head = json!({ "manifest": manifest, "packs": { "k.pack": [at, bytes.len()] } }).to_string();
        if at == 12 + head.len() {
            break head;
        }
        at = 12 + head.len();
    };
    let mut out = b"MVSKINS1".to_vec();
    out.extend_from_slice(&u32::try_from(head.len()).unwrap().to_le_bytes());
    out.extend_from_slice(head.as_bytes());
    out.extend_from_slice(&bytes);
    std::fs::write(to, out).unwrap();
}

fn text(s: &Store, path: &str) -> String {
    String::from_utf8(s.kind("texture").unwrap().bytes(path).unwrap()).unwrap()
}

#[test]
fn a_listed_file_adds_what_the_store_lacks() {
    let dir = tmp_dir("cosmetics-adds");
    store(&dir);
    let (a, b) = (dir.join("a.mvsskins"), dir.join("b.mvsskins"));
    file(&a, "texture", &[("/T/A.A", "\"mod a\""), ("/T/B.B", "\"mod b\"")], |_| {});
    file(&b, "texture", &[("/T/B.B", "\"later b\""), ("/T/C.C", "\"mod c\"")], |_| {});
    // (beside the store, but not on its list: Classic)
    assert_eq!(Store::open(&dir).unwrap().cosmetics().count(), 0);
    assert!(!Store::open(&dir).unwrap().kind("texture").unwrap().has("/T/B.B"));

    set_listed(&dir, &[a.clone(), b]).unwrap();
    let s = Store::open(&dir).unwrap();
    assert_eq!(s.kind("texture").unwrap().paths().collect::<Vec<_>>(), ["/T/A.A", "/T/B.B", "/T/C.C"]);
    assert_eq!([text(&s, "/T/A.A"), text(&s, "/T/B.B"), text(&s, "/T/C.C")], ["\"beta a\"", "\"mod b\"", "\"mod c\""]);
    assert_eq!(s.base().kind("texture").unwrap().len(), 1);
    assert_eq!(s.base().cosmetics().count(), 0);

    // a file taken away is left out; no files, no list
    std::fs::remove_file(&a).unwrap();
    assert_eq!(Store::open(&dir).unwrap().cosmetics().count(), 1);
    set_listed(&dir, &[]).unwrap();
    assert!(!dir.join(LIST).exists() && listed(&dir).is_empty());
    set_listed(&dir, &[]).unwrap();
}

#[test]
fn a_taunt_without_the_mark_is_left_out() {
    let dir = tmp_dir("cosmetics-names");
    let f = dir.join("a.mvsskins");
    file(&f, "texture", &[("/T/B.B", "1")], |_| {});
    let c = Cosmetics::read(&f).unwrap();
    assert_eq!(c.counts(), Counts { skins: 1, taunts: 1, ring_outs: 0, announcers: 0 });
    assert_eq!(c.taunts["shaggy"].menu.len(), 1);
    assert!(c.fits("b1") && !c.fits("b2"));
}

#[test]
fn a_file_that_is_not_whole_is_refused() {
    let dir = tmp_dir("cosmetics-bad");
    store(&dir);
    let f = dir.join("a.mvsskins");
    let why = |edit: &dyn Fn(&mut Value), kind: &str| {
        file(&f, kind, &[("/T/B.B", "1")], edit);
        Cosmetics::read(&f).unwrap_err()
    };
    // (the match simulation's data is never a cosmetic's)
    assert!(why(&|_| {}, "gamedata").contains("gamedata"));
    assert!(why(&|m| m["format"] = json!(2), "texture").contains("format"));
    assert!(why(&|m| m["packs"]["texture"] = json!("../k.pack"), "texture").contains("missing"));
    assert!(why(&|m| m["fighters"]["shaggy"][0]["menu"]["isDefault"] = json!(true), "texture").contains("S1"));
    std::fs::write(&f, b"MVSKINS1").unwrap();
    assert!(Cosmetics::read(&f).is_err());
    std::fs::write(&f, b"MVSKINS1\xff\xff\xff\xff{}").unwrap();
    assert!(Cosmetics::read(&f).is_err());
    // another build's file, and one whose pack is past its end, leave the store as it was
    file(&f, "texture", &[("/T/B.B", "1")], |m| m["buildId"] = json!("b2"));
    set_listed(&dir, std::slice::from_ref(&f)).unwrap();
    assert_eq!(Store::open(&dir).unwrap().cosmetics().count(), 0);
    file(&f, "texture", &[("/T/B.B", "1")], |_| {});
    let whole = std::fs::read(&f).unwrap();
    std::fs::write(&f, &whole[..whole.len() - 4]).unwrap();
    assert_eq!(Store::open(&dir).unwrap().kind("texture").unwrap().len(), 1);
}
