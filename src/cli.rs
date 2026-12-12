use std::ffi::OsString;
use std::path::PathBuf;

/// Argumentos de linha de comando opcionais para integração com apps externos (ex.: Daijiro Tasks).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CliArgs {
    pub file: Option<PathBuf>,
    pub page: Option<usize>,
    pub show_help: bool,
}

impl CliArgs {
    /// Faz o parsing dos argumentos passados ao binário via `std::env::args_os`.
    pub fn parse() -> Self {
        Self::parse_from(std::env::args_os().skip(1))
    }

    /// Faz o parsing a partir de um iterador arbitrário (facilita testes unitários).
    pub fn parse_from<I, T>(args: I) -> Self
    where
        I: IntoIterator<Item = T>,
        T: Into<OsString>,
    {
        let mut parsed = Self::default();
        let mut iter = args.into_iter().map(Into::into);
        let mut positional_only = false;

        while let Some(arg_os) = iter.next() {
            let arg = arg_os.to_string_lossy();

            if positional_only {
                if parsed.file.is_none() {
                    parsed.file = Some(PathBuf::from(arg_os));
                }
                continue;
            }

            if arg == "--" {
                positional_only = true;
                continue;
            }

            if arg == "-h" || arg == "--help" {
                parsed.show_help = true;
                continue;
            }

            if arg == "--file" {
                match iter.next() {
                    Some(val) if !val.is_empty() => parsed.file = Some(PathBuf::from(val)),
                    _ => eprintln!("[blue-pages] Aviso: --file requer um caminho de arquivo."),
                }
                continue;
            }

            if let Some(val) = arg.strip_prefix("--file=") {
                if !val.is_empty() {
                    parsed.file = Some(PathBuf::from(val));
                } else {
                    eprintln!("[blue-pages] Aviso: --file= requer um caminho de arquivo.");
                }
                continue;
            }

            if arg == "--page" {
                match iter.next() {
                    Some(val) => parse_page_value(&val.to_string_lossy(), &mut parsed.page),
                    None => eprintln!("[blue-pages] Aviso: --page requer um número inteiro positivo."),
                }
                continue;
            }

            if let Some(val) = arg.strip_prefix("--page=") {
                parse_page_value(val, &mut parsed.page);
                continue;
            }

            if arg.starts_with('-') {
                eprintln!("[blue-pages] Aviso: argumento desconhecido ignorado: {arg}");
                continue;
            }

            // Mantém compatibilidade com abertura direta (`blue-pages livro.epub` / `.desktop %f`).
            if parsed.file.is_none() {
                parsed.file = Some(PathBuf::from(arg_os));
            }
        }

        parsed
    }

    /// Texto de ajuda exibido com `--help` / `-h`.
    pub fn usage() -> &'static str {
        "Blue Pages — Leitor desktop de EPUB e PDF\n\
         \n\
         USO:\n\
           blue-pages [OPÇÕES] [ARQUIVO]\n\
         \n\
         OPÇÕES:\n\
           --file <CAMINHO>   Abre diretamente o arquivo .epub ou .pdf especificado\n\
           --page <NÚMERO>    Abre o livro na página informada (base 1; se omitido, retoma a última página salva)\n\
           -h, --help         Exibe esta ajuda e encerra\n"
    }
}

fn parse_page_value(raw: &str, target: &mut Option<usize>) {
    match raw.trim().parse::<usize>() {
        Ok(n) => *target = Some(n.max(1)),
        Err(_) => {
            eprintln!(
                "[blue-pages] Aviso: valor inválido para --page ('{}'), usando última página salva.",
                raw
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CliArgs;
    use std::path::PathBuf;

    #[test]
    fn parses_empty_args() {
        let args = CliArgs::parse_from(Vec::<&str>::new());
        assert_eq!(args, CliArgs::default());
    }

    #[test]
    fn parses_separate_file_and_page() {
        let args = CliArgs::parse_from(["--file", "/livros/rust.epub", "--page", "42"]);
        assert_eq!(args.file, Some(PathBuf::from("/livros/rust.epub")));
        assert_eq!(args.page, Some(42));
        assert!(!args.show_help);
    }

    #[test]
    fn parses_equals_syntax_and_reversed_order() {
        let args = CliArgs::parse_from(["--page=15", "--file=/tmp/meu livro.pdf"]);
        assert_eq!(args.file, Some(PathBuf::from("/tmp/meu livro.pdf")));
        assert_eq!(args.page, Some(15));
    }

    #[test]
    fn clamps_page_zero_to_one() {
        let args = CliArgs::parse_from(["--file", "a.pdf", "--page", "0"]);
        assert_eq!(args.page, Some(1));
    }

    #[test]
    fn ignores_invalid_page_without_failing() {
        let args = CliArgs::parse_from(["--file", "a.pdf", "--page", "abc"]);
        assert_eq!(args.file, Some(PathBuf::from("a.pdf")));
        assert_eq!(args.page, None);
    }

    #[test]
    fn supports_positional_file_and_double_dash() {
        let direct = CliArgs::parse_from(["/tmp/book.epub"]);
        assert_eq!(direct.file, Some(PathBuf::from("/tmp/book.epub")));

        let dashed = CliArgs::parse_from(["--", "-weird-name.pdf"]);
        assert_eq!(dashed.file, Some(PathBuf::from("-weird-name.pdf")));
    }

    #[test]
    fn handles_help_and_unknown_flags() {
        let args = CliArgs::parse_from(["--unknown", "--help", "--file", "x.epub"]);
        assert!(args.show_help);
        assert_eq!(args.file, Some(PathBuf::from("x.epub")));
    }
}
