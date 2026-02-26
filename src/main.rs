use clap::{Arg, Command};

use std::io::BufReader;
use std::io::Read;
use std::io::Write;

mod layout;
mod lexer;

#[derive(Debug)]
pub struct FormatConfig {
    // Wether to modify files in-place
    pub inplace: bool,
    // Default indent in spaces for scopes
    pub indent: usize,
    // Maximum indent used to align arguments
    // ex:
    // (list '(a b)
    //       '(c d)
    pub max_indent: usize,
    // Whether to treat square brackets as Skribe text blocks
    pub skribe: bool,
    // Amount to indent skribe blocks
    pub skribe_indent: usize,
    // Whether to indent argument values for kwargs
    // ex:
    // (define-module (test)
    //   #:use-module
    //     (ice-9 match))
    //
    pub indent_kwargs: bool,
}

fn main() {
    let cmd = Command::new("schemefmt")
        .bin_name("schemefmt")
        .arg(
            Arg::new("files")
                .num_args(0..)
                .help("Files to read, defaults to stdin"),
        )
        .arg(
            Arg::new("inplace")
                .num_args(0)
                .value_parser(clap::value_parser!(bool))
                .default_missing_value("true")
                .default_value("false")
                .long("inplace")
                .short('i')
                .help("Modify files inplace instead of outputing to stdout (use with caution)"),
        )
        .arg(
            Arg::new("indent")
                .default_value("2")
                .long("indent")
                .value_parser(clap::value_parser!(usize))
                .help("Default indent for scopes"),
        )
        .arg(
            Arg::new("max-indent")
                .long("max-indent")
                .default_value("4")
                .value_parser(clap::value_parser!(usize))
                .help("Maximum indent for first-argument alignment"),
        )
        .arg(
            Arg::new("skribe")
                .num_args(0)
                .value_parser(clap::value_parser!(bool))
                .default_missing_value("true")
                .default_value("false")
                .long("skribe")
                .help("Treat square brackets as a Skribe text-block"),
        )
        .arg(
            Arg::new("skribe-indent")
                .default_value("1")
                .long("skribe-indent")
                .value_parser(clap::value_parser!(usize))
                .help("Indent for skribe blocks"),
        )
        .arg(
            Arg::new("indent-kwargs")
                .num_args(0)
                .value_parser(clap::value_parser!(bool))
                .default_missing_value("true")
                .default_value("false")
                .long("indent-kwargs")
                .help("Whether to values of keyword arguments should be indented"),
        );

    let args = cmd.get_matches();

    let config = FormatConfig {
        inplace: *args.get_one("inplace").unwrap(),
        indent: *args.get_one("indent").unwrap(),
        max_indent: *args.get_one("max-indent").unwrap(),
        skribe: *args.get_one("skribe").unwrap(),
        skribe_indent: *args.get_one("skribe-indent").unwrap(),
        indent_kwargs: *args.get_one("indent-kwargs").unwrap(),
    };

    if args.contains_id("files") {
        let files = args.get_many::<String>("files").unwrap();
        if files.len() > 1 && !config.inplace {
            panic!("Cannot process multiple files to stdout!");
        }
        for file in files {
            let f = std::fs::File::open(file).expect("Failed to open file");
            let mut reader = BufReader::new(f);
            let mut contents = String::new();
            reader.read_to_string(&mut contents).unwrap();
            std::mem::drop(reader);

            let tokens = lexer::parse(&contents, &config).expect("Failed to parse tokens");

            let formatted = layout::format(&tokens, &config);
            if config.inplace {
                let mut f = std::fs::File::create(file).expect("Failed to open file");
                f.write_all(&formatted.into_bytes())
                    .expect("Failed to write file");
            } else {
                print!("{}", formatted);
            }
        }
    } else {
        // Stdin
        let mut reader = BufReader::new(std::io::stdin());
        let mut c = String::new();
        reader.read_to_string(&mut c).unwrap();
        let tokens = lexer::parse(&c, &config).expect("Failed to parse tokens");

        let formatted = layout::format(&tokens, &config);
        print!("{}", formatted);
    }
}
