/// See [picturs.pest#continuation] for the grammar
#[cfg(test)]
mod tests {
  use crate::support::assert_diagram;

  #[test]
  fn flow_default_is_right() {
    let string = r#"
      line
      box "box"
      arrow
      "#;
    assert_diagram!(string);

    let string = r#"
      right
      line
      box "box"
      arrow
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn flow_down_from_center() {
    let string = r#"
      down
      line
      box "box"
      arrow
      "#;
    assert_diagram!(string);
  }
}
