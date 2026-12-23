pub fn render(template: &str, vars: &[(&str, &str)]) -> String {
    vars.iter().fold(template.to_owned(), |acc, (k, v)| acc.replace(&format!("{{{{{k}}}}}"), v))
}
