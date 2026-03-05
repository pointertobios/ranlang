use std::path::Path;

use clap::Parser;
use libran::{
    cli::CliArgs,
    diagnosis::{CompileOk, CompileResult},
    parser::ProgramParser,
};

fn main() -> CompileResult<()> {
    let args = CliArgs::parse();

    let parser = ProgramParser::new();

    match parser.parse_file(Path::new(&args.input)) {
        Ok(CompileOk(_ast, warns)) => {
            for w in warns {
                println!("Warning: {}", w);
            }
            Ok(CompileOk::new(()))
        }
        Err(mut e) => {
            let warns = std::mem::take(&mut e.warns);
            for w in warns {
                println!("Warning: {}", w);
            }
            Err(e)
        }
    }
}
