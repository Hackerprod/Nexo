//! Library shared by the interpreter and the native generator. The contract is
//! in `docs/BIBLIOTECA.md`; `runtime/nexo_std.h` holds the same bodies in C.
use std::rc::Rc;

pub mod error;
pub mod host;
pub mod map;
pub mod table;
pub mod text;

pub use host::Host;
pub use map::{Key, OrderedMap};
pub use table::{Effects, LIBRARY, LibFn, LibId, Mode, Need, Param, Place, Sig};

/// Plain value crossing between the interpreter and the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Datum {
    Unit,
    Bool(bool),
    Int(i64),
    Text(Rc<String>),
    List(Vec<Datum>),
    Opt(Option<Box<Datum>>),
    Res(Result<Box<Datum>, i64>),
}

impl Datum {
    pub fn text(value: impl Into<String>) -> Self {
        Self::Text(Rc::new(value.into()))
    }
    fn texts<S: Into<String>>(items: impl IntoIterator<Item = S>) -> Self {
        Self::List(items.into_iter().map(Self::text).collect())
    }
    fn opt(value: Option<Datum>) -> Self {
        Self::Opt(value.map(Box::new))
    }
    fn res(value: Result<Datum, i64>) -> Self {
        Self::Res(value.map(Box::new))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub value: Datum,
    /// New value of the `edit` parameter, when the function has one.
    pub edited: Option<Datum>,
}

/// Runs a non generic function. `Err` means the caller broke the table's
/// signature: an internal error, never a program error.
pub fn call(id: LibId, args: Vec<Datum>, host: &mut Host) -> Result<Reply, &'static str> {
    use LibId as L;
    let mut args = Args(args.into_iter());
    let mut edited = None;
    let unit = |r: Result<(), i64>| Datum::res(r.map(|()| Datum::Unit));
    let value = match id {
        L::ConsolePrintln => unit(host.print(&args.text()?, true)),
        L::ConsolePrint => unit(host.print(&args.text()?, false)),
        L::ConsolePrintError => unit(host.print_error(&args.text()?)),
        L::ConsoleReadLine => {
            Datum::res(host.read_line().map(|line| Datum::opt(line.map(Datum::text))))
        }
        L::CliArgs => Datum::texts(host.args().iter().cloned()),
        L::CliGet => Datum::opt(host.arg(args.int()?).map(Datum::text)),
        L::CliRequire => Datum::res(
            host.arg(args.int()?)
                .map(Datum::text)
                .ok_or(error::MISSING_ARGUMENT),
        ),
        L::CliPositional => {
            let index = args.int()?;
            let default = args.text()?;
            Datum::res(Ok(host
                .arg(index)
                .map_or_else(|| Datum::Text(default.clone()), Datum::text)))
        }
        L::FsReadText => Datum::res(host.read_text(&args.text()?).map(Datum::text)),
        L::FsReadLines => Datum::res(
            host.read_text(&args.text()?)
                .map(|text| Datum::texts(text::lines(&text))),
        ),
        L::FsWriteText => {
            let path = args.text()?;
            unit(host.write_text(&path, &args.text()?, false))
        }
        L::FsAppendText => {
            let path = args.text()?;
            unit(host.write_text(&path, &args.text()?, true))
        }
        L::FsExists => Datum::Bool(host::exists(&args.text()?)),
        L::FsIsDir => Datum::Bool(host::is_dir(&args.text()?)),
        L::FsSize => Datum::res(host.size(&args.text()?).map(Datum::Int)),
        L::FsListDir => Datum::res(host.list_dir(&args.text()?).map(Datum::texts)),
        L::FsCreateDir => unit(host.create_dir(&args.text()?)),
        L::FsDelete => unit(host.delete(&args.text()?)),
        L::FsDeleteDir => unit(host.delete_dir(&args.text()?)),
        L::FsRename => {
            let from = args.text()?;
            unit(host.rename(&from, &args.text()?))
        }
        L::ParseI64 => Datum::res(text::parse_i64(&args.text()?).map(Datum::Int)),
        L::TextFromI64 => Datum::text(args.int()?.to_string()),
        L::TextFromScalars => Datum::res(text::from_scalars(&args.ints()?).map(Datum::text)),
        L::TextJoin => {
            let parts = args.texts()?;
            let separator = args.text()?;
            let parts: Vec<&str> = parts.iter().map(|part| part.as_str()).collect();
            Datum::text(parts.join(separator.as_str()))
        }
        L::AppDescribe => Datum::text(error::describe(args.int()?)),
        L::TextByteLen => Datum::Int(args.text()?.len() as i64),
        L::TextScalarLen => Datum::Int(args.text()?.chars().count() as i64),
        L::TextIsEmpty => Datum::Bool(args.text()?.is_empty()),
        L::TextConcat => {
            let left = args.text()?;
            Datum::text(format!("{left}{}", args.text()?))
        }
        L::TextAppend => {
            let mut receiver = args.text()?;
            let other = args.text()?;
            Rc::make_mut(&mut receiver).push_str(&other);
            edited = Some(Datum::Text(receiver));
            Datum::Unit
        }
        L::TextSliceBytes => {
            let receiver = args.text()?;
            let (start, end) = (args.int()?, args.int()?);
            Datum::res(text::slice_bytes(&receiver, start, end).map(Datum::text))
        }
        L::TextScalars => Datum::List(
            args.text()?
                .chars()
                .map(|c| Datum::Int(i64::from(u32::from(c))))
                .collect(),
        ),
        L::TextLines => Datum::texts(text::lines(&args.text()?)),
        L::TextWords => Datum::texts(args.text()?.split_whitespace()),
        L::TextSplit => {
            let receiver = args.text()?;
            Datum::texts(text::split(&receiver, &args.text()?))
        }
        L::TextTrim => Datum::text(args.text()?.trim()),
        L::TextTrimStart => Datum::text(args.text()?.trim_start()),
        L::TextTrimEnd => Datum::text(args.text()?.trim_end()),
        L::TextContains => {
            let receiver = args.text()?;
            Datum::Bool(receiver.contains(args.text()?.as_str()))
        }
        L::TextStartsWith => {
            let receiver = args.text()?;
            Datum::Bool(receiver.starts_with(args.text()?.as_str()))
        }
        L::TextEndsWith => {
            let receiver = args.text()?;
            Datum::Bool(receiver.ends_with(args.text()?.as_str()))
        }
        L::TextIndexOf => {
            let receiver = args.text()?;
            let found = receiver.find(args.text()?.as_str());
            Datum::opt(found.map(|at| Datum::Int(at as i64)))
        }
        L::TextReplace => {
            let receiver = args.text()?;
            let from = args.text()?;
            let to = args.text()?;
            if from.is_empty() {
                Datum::Text(receiver)
            } else {
                Datum::text(receiver.replace(from.as_str(), &to))
            }
        }
        L::TextRepeat => {
            let receiver = args.text()?;
            Datum::text(receiver.repeat(usize::try_from(args.int()?).unwrap_or(0)))
        }
        L::TextPadStart | L::TextPadEnd => {
            let receiver = args.text()?;
            Datum::text(text::pad(&receiver, args.int()?, id == L::TextPadStart))
        }
        L::TextToUpper => Datum::text(args.text()?.chars().map(text::upper).collect::<String>()),
        L::TextToLower => Datum::text(args.text()?.chars().map(text::lower).collect::<String>()),
        _ => return Err("generic library function"),
    };
    if args.0.next().is_some() {
        return Err("library argument count");
    }
    Ok(Reply { value, edited })
}

struct Args(std::vec::IntoIter<Datum>);

impl Args {
    fn text(&mut self) -> Result<Rc<String>, &'static str> {
        match self.0.next() {
            Some(Datum::Text(value)) => Ok(value),
            _ => Err("library String argument"),
        }
    }
    fn int(&mut self) -> Result<i64, &'static str> {
        match self.0.next() {
            Some(Datum::Int(value)) => Ok(value),
            _ => Err("library I64 argument"),
        }
    }
    fn list(&mut self) -> Result<Vec<Datum>, &'static str> {
        match self.0.next() {
            Some(Datum::List(items)) => Ok(items),
            _ => Err("library Array argument"),
        }
    }
    fn texts(&mut self) -> Result<Vec<Rc<String>>, &'static str> {
        let mut items = Args(self.list()?.into_iter());
        (0..items.0.len()).map(|_| items.text()).collect()
    }
    fn ints(&mut self) -> Result<Vec<i64>, &'static str> {
        let mut items = Args(self.list()?.into_iter());
        (0..items.0.len()).map(|_| items.int()).collect()
    }
}

#[cfg(test)]
mod tests;
