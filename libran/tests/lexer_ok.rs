use std::{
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
fn lexer_examples_test_ran_must_pass() {
    let path = workspace_root().join("examples").join("lexerok.ran");
    let source =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("failed to read {path:?}: {e}"));
    let (source, _) = replace_with_lf(source);

    match TokenStream::parse(&path, source) {
        Ok(_) => {}
        Err(e) => panic!("{path:?} unexpectedly failed to lex: {e}"),
    }
}
