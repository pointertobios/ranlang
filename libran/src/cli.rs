use clap::ValueEnum;

#[derive(clap::Parser, Debug)]
#[command(version, about)]
/// ranlang 帮助说明
pub struct CliArgs {
    #[arg(long, short, default_value = "ran.out")]
    /// 输出文件
    pub output: String,

    #[arg(long, short, default_value = "executable")]
    /// 输出文件类型
    pub r#type: OutputType,

    #[arg()]
    /// 输入文件
    pub input: String,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum OutputType {
    Precompile,
    Assembly,
    Object,
    Staticlib,
    Dynlib,
    Executable,
}
