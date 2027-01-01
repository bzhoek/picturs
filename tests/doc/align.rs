#[cfg(test)]
mod tests {
  use crate::support::assert_diagram;

  #[test]
  fn above_below() {
    let string = r#"
      right
      set line ln 3cm
      arrow "above"
      flow 1cm
      line "center" center
      flow 1cm
      arrow "below" below
      flow 1cm
      // arrow ln 2cm "left" left
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn left_right() {
    let string = r#"
      down
      box "" wd 1in ht 0
      arrow "left" left
      flow 1cm
      line "center" center
      flow 1cm
      arrow "right" right
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn multiple_captions() {
    let string = r#"
      set line ln 3cm
      arrow "first" "second"
      flow 1cm
      line "above" above "below" below
      flow 1cm
      arrow "two lines" above "above" above "below" "and" "more"
      flow 1cm
      line "opaque" center opaque "center" center opaque
      flow 1cm
      line 2cm down "left" left "side" left "right" right
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn dot_caption() {
    let string = r#"
      dot color red rad 4pt "N" above
      "#;
    assert_diagram!(string);
  }
}