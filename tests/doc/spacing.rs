#[cfg(test)]
mod tests {
  use crate::support::assert_diagram;

  #[test]
  fn expand() {
    let string = r#"
      group dotted color red {
        box "expand"
      }
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn space() {
    let string = r#"
      box.a "box" sp 8
      circle "circle" sp 8
      cylinder "cylinder" sp 8
      diamond "diamond" sp 8
      ellipse "ellipse" sp 8
      file "file" sp 8
      oval "oval" sp 8
      group sp 8 color black { box "group" }
      box "box"
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn padding() {
    let string = r#"
      box.a "box" pd 16
      circle "circle" pd 16
      cylinder "cylinder" pd 16
      diamond "diamond" pd 16
      ellipse "ellipse" pd 16
      file "file" pd 16
      oval "oval" pd 16
      box "no padding"
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn shrink() {
    let string = r#"
      group color blue {
        box "shrink" dotted color red
      }
      "#;
    assert_diagram!(string);
  }

}