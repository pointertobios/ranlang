pub mod ident;
pub mod literal;
pub mod span;
pub mod stream;

use crate::diagnosis::{CompileOk, CompileWarn};

fn is_ident_start_char(c: char) -> bool {
    c == '_' || unicode_ident::is_xid_start(c)
}

fn merge_ok_warns<T>(ok: CompileOk<T>, mut extra: Vec<CompileWarn>) -> CompileOk<T> {
    extra.extend(ok.1);
    CompileOk(ok.0, extra)
}
