#[cfg(test)]
mod tests {
  use picturs::diagram::parser::Diagram;

  #[test]
  fn examples_are_valid() {
    for (file, text, count) in [
      ("README.md", include_str!("../../README.md"), 15),
      ("TUTORIAL.md", include_str!("../TUTORIAL.md"), 3),
    ] {
      let examples: Vec<_> = text.split("```pic\n").skip(1)
        .map(|rest| rest.split("```").next().unwrap())
        .collect();
      assert_eq!(count, examples.len(), "{file}");
      for example in examples {
        if let Err(error) = Diagram::inset((100, 100), (0, 0)).parse_string(example) {
          panic!("{file}:\n{example}\n{error}");
        }
      }
    }
  }
}
