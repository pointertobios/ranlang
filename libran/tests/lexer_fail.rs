use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
};

use libran::{lexer::stream::TokenStream, utils::replace_with_lf};

fn workspace_root() -> PathBuf {
    // CARGO_MANIFEST_DIR points to the crate (libran/) directory for integration tests.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("libran crate should have a parent workspace directory")
        .to_path_buf()
}

#[test]
fn lexerfail_examples_must_error() {
    let lexerfail_dir = workspace_root().join("examples").join("lexerfail");

    let mut ran_files = vec![];
    for entry in fs::read_dir(&lexerfail_dir)
        .unwrap_or_else(|e| panic!("failed to read dir {lexerfail_dir:?}: {e}"))
    {
        let entry = entry.expect("read_dir entry should be ok");
        let path = entry.path();
        if path.extension() == Some(OsStr::new("ran")) {
            ran_files.push(path);
        }
    }

    ran_files.sort();
    assert!(
        !ran_files.is_empty(),
        "no .ran files found under {lexerfail_dir:?}"
    );

    for path in ran_files {
        let source =
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("failed to read {path:?}: {e}"));
        let (source, _) = replace_with_lf(source);

        let result = TokenStream::parse(&path, source);
        assert!(result.is_err(), "{path:?} unexpectedly lexed successfully");
    }
}
