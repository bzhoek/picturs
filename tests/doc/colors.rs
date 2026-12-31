#[cfg(test)]
mod tests {
  use crate::support::assert_diagram;
  use skia_safe::Color;

  #[test]
  fn palette() {
    let string = r#"
      set box wd 1in sp 8
      box.black "black" color black fill black text white thick
      box "dgray" color dgray fill dgray text white thick
      box "gray" color gray fill gray text white thick
      box "lgray" color lgray fill lgray thick
      box "white" color white fill white thick

      box.red "red" color red fill red text red thick .nw 8 down from black.sw
      box "orange" color orange fill orange text orange thick
      box "yellow" color yellow fill yellow text yellow thick
      box "green" color green fill green text green thick
      box "teal" color teal fill teal text teal thick
      box "cyan" color cyan fill cyan text cyan thick

      box "blue" color blue fill blue text blue thick .nw 8 down from red.sw
      box "violet" color violet fill violet text violet thick
      box "purple" color purple fill purple text purple thick
      box "magenta" color magenta fill magenta thick
      box "pink" color pink fill pink text pink thick
      box "brown" color brown fill brown text brown thick
      "#;
    assert_diagram!(string, Some(Color::WHITE));
  }
}
