//! What the source of the indicators declares, to compare the tables with.

use std::fs;
use std::path::Path;

/// A public function of a class: `Class::function`, and its parameters with types.
pub struct Function {
    pub name: String,
    pub parameters: Vec<(String, String)>,
}

impl Function {
    pub fn takes_self(&self) -> bool {
        self.parameters[0].0.ends_with("self")
    }

    /// The names of the parameters that are slices of the caller.
    pub fn series(&self) -> Vec<&str> {
        let is_series = |kind: &str| kind.starts_with("&[");
        self.parameters
            .iter()
            .filter(|(_, kind)| is_series(kind))
            .map(|(name, _)| name.as_str())
            .collect()
    }
}

/// The class of a line such as `impl Default for Aroon {`.
fn class(line: &str) -> Option<String> {
    let declared = line.strip_prefix("impl")?.split('{').next()?;
    let class = declared.split_whitespace().last()?;
    Some(class.split('<').next()?.to_string())
}

fn functions_of(source: &str, functions: &mut Vec<Function>) {
    let mut current = String::new();
    let mut lines = source.lines();
    while let Some(line) = lines.next() {
        if let Some(found) = class(line) {
            current = found;
        }
        let code = line.trim_start().replacen("pub const fn ", "pub fn ", 1);
        let Some(start) = code.strip_prefix("pub fn ") else {
            continue;
        };
        let mut declared = start.to_string();
        while !declared.ends_with('{') {
            declared.push_str(lines.next().expect("a body after the function").trim());
        }
        let (name, rest) = declared.split_once('(').expect("the parameters");
        let (parameters, _) = rest.split_once(')').expect("the end of the parameters");
        let parameters: Vec<_> = parameters
            .split(',')
            .filter(|parameter| !parameter.is_empty())
            .map(|parameter| {
                let (name, kind) = parameter.split_once(':').unwrap_or((parameter, ""));
                (name.trim().to_string(), kind.trim().to_string())
            })
            .collect();
        if !parameters.is_empty() {
            functions.push(Function {
                name: format!("{current}::{}", name.split('<').next().unwrap()),
                parameters,
            });
        }
    }
}

/// The public functions with parameters in every file of the indicators.
pub fn functions() -> Vec<Function> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/indicators");
    let mut functions = Vec::new();
    for entry in fs::read_dir(folder).expect("the folder of the indicators") {
        let path = entry.expect("a file").path();
        if !path.to_string_lossy().ends_with("_test.rs") {
            let source = fs::read_to_string(path).expect("the source of an indicator");
            functions_of(&source, &mut functions);
        }
    }
    functions
}
