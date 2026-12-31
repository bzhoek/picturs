#[cfg(test)]
mod tests {
  use crate::support::assert_diagram;

  #[test]
  fn sized() {
    let string = r#"
      canvas 0.75x0.5in
      grid
      "#;
    assert_diagram!(string, None);
  }

  #[test]
  fn size_width_height() {
    let string = r#"
      canvas wd 0.75in ht 0.5in
      grid
      "#;
    assert_diagram!(string, None);
  }

  #[test]
  fn grid_center() {
    let string = r#"
      grid
      box "Hello"
      "#;
    assert_diagram!(string, None);
  }

  #[test]
  fn captions_multiple() {
    let string = r#"
      grid
      line "line"
      box "Hello," "World!"
      arrow "arrow"
      "#;
    assert_diagram!(string, None);
  }

  #[test]
  fn closed_shapes() {
    let string = r#"
      grid
      box "box"
      move
      circle "circle"
      move
      ellipse "ellipse"
      move
      oval "oval"
      "#;
    assert_diagram!(string, None);
  }
}