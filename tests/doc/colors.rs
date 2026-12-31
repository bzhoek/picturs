#[cfg(test)]
mod tests {
  use crate::support::assert_diagram;
  use skia_safe::Color;

  #[test]
  fn palette() {
    let string = r#"
      set box wd 1in
      box.black "black" fill black text white
      box "dgray" fill dgray text white
      box "gray" fill gray
      box "lgray" fill lgray
      box "white" fill white

      box.red "red" fill red text white .nw at from black.sw
      box "orange" fill orange text white
      box "yellow" fill yellow
      box "green" fill green text white
      box "teal" fill teal text white
      box "cyan" fill cyan text white

      box "blue" fill blue text white .nw at from red.sw
      box "violet" fill violet text white
      box "purple" fill purple text white
      box "magenta" fill magenta text white
      box "pink" fill pink text white
      box "brown" fill brown text white
      "#;
    assert_diagram!(string, Some(Color::WHITE));
  }
}
