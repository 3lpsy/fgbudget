use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::request::Request;
use crate::server::config_text;

// A private work root, as forge-ci prepares it whatever the umask.
fn private() -> tempfile::TempDir {
    tempfile::Builder::new()
        .permissions(Permissions::from_mode(0o700))
        .tempdir()
        .unwrap()
}

fn request(inventory: &[&str], work: PathBuf) -> Request {
    Request {
        schema: 1,
        bundle_root: PathBuf::from("/work/source/__forge_ci_bundle"),
        results_path: work.join("results.json"),
        work_root: work,
        inventory: inventory.iter().map(|case| (*case).to_owned()).collect(),
    }
}

#[test]
fn runtime_check_inventory_names_known_cases_once() {
    let work = private();
    let path = work.path().to_path_buf();
    assert_eq!(
        request(
            &["health", "ui", "data", "layout", "reference-pdf"],
            path.clone()
        )
        .ensure_valid(),
        Ok(())
    );
    for bad in [&[][..], &["health", "health"], &["browser"]] {
        assert!(
            request(bad, path.clone()).ensure_valid().is_err(),
            "{bad:?}"
        );
    }
}

#[test]
fn runtime_check_paths_stay_absolute_disjoint_and_private() {
    let directory = private();
    let work = directory.path().to_path_buf();
    let mut relative = request(&["health"], work.clone());
    relative.bundle_root = PathBuf::from("bundle");
    assert!(relative.ensure_valid().is_err());
    let mut inside = request(&["health"], work.clone());
    inside.bundle_root = work.join("bundle");
    assert!(inside.ensure_valid().is_err());
    let mut elsewhere = request(&["health"], work.clone());
    elsewhere.results_path = PathBuf::from("/tmp/results.json");
    assert!(elsewhere.ensure_valid().is_err());
    std::fs::set_permissions(&work, Permissions::from_mode(0o755)).unwrap();
    assert!(
        request(&["health"], work).ensure_valid().is_err(),
        "a shared work root"
    );
}

#[test]
fn runtime_check_finds_the_executable_in_bundles_and_images() {
    let mut image = request(&["layout"], PathBuf::from("/w"));
    assert_eq!(image.image_root(), None);
    image.bundle_root = PathBuf::from("/job/source/usr/local");
    assert_eq!(
        image.executable(),
        PathBuf::from("/job/source/usr/local/bin/fgbudget-server")
    );
    assert_eq!(image.image_root(), Some(Path::new("/job/source")));
}

#[test]
fn runtime_check_config_is_toml_whatever_the_path_holds() {
    let text = config_text(5006, Path::new("/state/a \"quoted\" dir")).unwrap();
    assert!(text.starts_with("listen = \"127.0.0.1:5006\"\n"), "{text}");
    assert!(
        text.contains("data_dir = \"/state/a \\\"quoted\\\" dir\"\n"),
        "{text}"
    );
    assert!(text.ends_with("[log]\nformat = \"text\"\n"), "{text}");
}
