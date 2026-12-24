//! Command-line parsing, free of I/O: the page spec of pymupdf4llm's `pymupdf_rag` CLI
//! (spec 01 §6: comma-separated 1-based numbers or `m-n` ranges, `N` = the last page).

pub const USAGE: &str = "\
usage: leafmark INPUT.pdf [-o OUTPUT.md] [--pages SPEC] [--threads N] [--page-chunks]

Converts a PDF to Markdown (pymupdf4llm's classic to_markdown).

  -o, --output FILE  write to FILE instead of standard output
  --pages SPEC       1-based pages: numbers and ranges, N = last page (e.g. 2-15,40,43-N);
                     pages are converted in the order given. All pages when omitted.
  --threads N        worker threads; 1 converts on the calling thread.
                     Every available core when omitted.
  --page-chunks      one JSON object per page (pymupdf4llm page_chunks) per line
  -h, --help         this text
  -V, --version      leafmark's version";

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    Convert(Convert),
}

/// A conversion.
#[derive(Debug, PartialEq, Eq)]
pub struct Convert {
    pub input: String,
    pub output: Option<String>,
    pub pages: Option<String>,
    pub threads: Option<usize>,
    pub page_chunks: bool,
}

/// Parses the arguments after the program name.
pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut input = None;
    let mut c = Convert {
        input: String::new(),
        output: None,
        pages: None,
        threads: None,
        page_chunks: false,
    };
    let mut it = args.into_iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-V" | "--version" => return Ok(Command::Version),
            "-o" | "--output" => c.output = Some(value()?),
            "--pages" => c.pages = Some(value()?),
            "--threads" => {
                let v = value()?;
                let n = v.parse().ok().filter(|&n: &usize| n > 0);
                c.threads =
                    Some(n.ok_or_else(|| format!("--threads must be at least 1, not '{v}'"))?);
            }
            "--page-chunks" => c.page_chunks = true,
            _ if a.starts_with('-') && a != "-" => return Err(format!("unknown option {a}")),
            _ if input.is_none() => input = Some(a),
            _ => return Err(format!("unexpected argument {a}")),
        }
    }
    c.input = input.ok_or("no input file")?;
    Ok(Command::Convert(c))
}

fn page_number(s: &str, last: usize) -> Result<usize, String> {
    let s = s.trim();
    let n = if s == "N" {
        last
    } else {
        s.parse()
            .map_err(|_| format!("'{s}' is not a page number"))?
    };
    if n == 0 || n > last {
        return Err(format!("page {n} not in document (1-{last})"));
    }
    Ok(n - 1)
}

/// 0-based page indices for `spec` in a document of `count` pages, in the order written.
pub fn pages(spec: &str, count: usize) -> Result<Vec<usize>, String> {
    if count == 0 {
        return Err("the document has no pages".into());
    }
    let mut out = Vec::new();
    for item in spec.split(',') {
        if item.trim().is_empty() {
            return Err(format!("empty item in page spec '{spec}'"));
        }
        match item.split_once('-') {
            Some((a, b)) => {
                let (a, b) = (page_number(a, count)?, page_number(b, count)?);
                if a > b {
                    return Err(format!("range '{}' runs backwards", item.trim()));
                }
                out.extend(a..=b);
            }
            None => out.push(page_number(item, count)?),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Result<Command, String> {
        parse(s.split_whitespace().map(String::from))
    }

    #[test]
    fn page_specs() {
        assert_eq!(pages("1", 5), Ok(vec![0]));
        assert_eq!(pages("2-4,1,N", 5), Ok(vec![1, 2, 3, 0, 4]));
        assert_eq!(pages("3-N", 5), Ok(vec![2, 3, 4]));
        assert_eq!(pages(" 2 - 3 , 2 ", 5), Ok(vec![1, 2, 1]));
        assert_eq!(pages("N-N", 1), Ok(vec![0]));
    }

    #[test]
    fn bad_page_specs() {
        assert_eq!(pages("0", 5), Err("page 0 not in document (1-5)".into()));
        assert_eq!(pages("6", 5), Err("page 6 not in document (1-5)".into()));
        assert_eq!(pages("4-2", 5), Err("range '4-2' runs backwards".into()));
        assert_eq!(pages("x", 5), Err("'x' is not a page number".into()));
        assert_eq!(
            pages("1,,2", 5),
            Err("empty item in page spec '1,,2'".into())
        );
        assert_eq!(pages("-1", 5), Err("'' is not a page number".into()));
        assert_eq!(pages("1", 0), Err("the document has no pages".into()));
    }

    #[test]
    fn arguments() {
        assert_eq!(
            args("in.pdf -o out.md --pages 1-3,N --threads 2 --page-chunks"),
            Ok(Command::Convert(Convert {
                input: "in.pdf".into(),
                output: Some("out.md".into()),
                pages: Some("1-3,N".into()),
                threads: Some(2),
                page_chunks: true,
            }))
        );
        assert_eq!(args("--help in.pdf"), Ok(Command::Help));
        assert_eq!(args("-V"), Ok(Command::Version));
    }

    #[test]
    fn bad_arguments() {
        assert_eq!(args(""), Err("no input file".into()));
        assert_eq!(args("a.pdf b.pdf"), Err("unexpected argument b.pdf".into()));
        assert_eq!(
            args("a.pdf --threads 0"),
            Err("--threads must be at least 1, not '0'".into())
        );
        assert_eq!(args("a.pdf -o"), Err("-o needs a value".into()));
        assert_eq!(args("a.pdf --fast"), Err("unknown option --fast".into()));
    }
}
