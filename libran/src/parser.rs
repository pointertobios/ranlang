pub mod ast;

use std::{fs, path::Path};

use crate::{
    diagnosis::{CompileError, CompileOk, CompileResult, CompileWarn},
    lexer::stream::TokenStream,
    parser::ast::Ast,
    utils::replace_with_lf,
};

pub struct ProgramParser {}

impl ProgramParser {
    pub fn new() -> Self {
        ProgramParser {}
    }

    pub fn parse_file(self, input: &Path) -> CompileResult<Ast> {
        let mut warnings = vec![];

        let source = match fs::read_to_string(input) {
            Ok(p) => p,
            Err(e) => {
                return CompileResult::Err(
                    CompileError::fatal(e.to_string()).with_warnings(warnings),
                );
            }
        };
        let (source, line_endings_not_mixed) = replace_with_lf(source);
        if !line_endings_not_mixed {
            warnings.push(CompileWarn::new(
                "mixed line endings detected (LF/CR/CRLF); consider normalizing",
            ));
        }

        let tstream = match TokenStream::parse(input, source) {
            Ok(ok) => ok.take(&mut warnings),
            Err(e) => return Err(e.with_warnings(warnings)),
        };
        println!("Tokens: {:#?}", tstream);
        Ok(CompileOk(Ast::new(), warnings))
    }
}

impl Default for ProgramParser {
    fn default() -> Self {
        Self::new()
    }
}
