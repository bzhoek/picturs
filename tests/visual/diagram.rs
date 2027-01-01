#[cfg(test)]
mod tests {
  use crate::support::assert_diagram;

  #[test]
  fn double_containers() {
    let string = r#"
      continue down-left
      group.now "Now" stroke black {
        box.step3 rad 4pt "What do we need to start doing now"
      }
      group.future rd 4pt "March" stroke black {
        box.step1 "Imagine it is four months into the future"
        box.step2 "What would you like to write about the past period"
        box.note "IMPORTANT: write in past tense"
      }
      line route from now.e 1cm right end future.e
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn route_around_shapes() {
    let string = r#"
      box.a "A"
      box.b "B" 1in right .25in up from a.ne
      circle.c "C" 1in right from b.e
      diamond.d "D" 1in right 1in down from c.s
      arrow route from a.e to b.n
      arrow route from b.s to c.s color blue
      arrow route from c.e to d.e color red
      arrow route from d.w to a.w color green
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn effort_to_impact() {
    let string = r#"
      continue down-left
      box.step1 "Effort"
      box.step2 "Output"  .w 2cm right 1cm up from step1.n
      box.step3 "Outcome" .n 2cm right 1cm down from step2.e
      box.step4 "Impact"  .e 2cm left 1cm down from step3.s
      arrow route from step1.n end step2.w
      arrow route from step2.e end step3.n
      arrow route from step3.s end step4.e
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn move_flow() {
    let string = r#"
      continue down-left
      box "Top"
      move 1cm right 1cm down
      box "Middle"
      flow 1cm
      box "Bottom"
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn text_shape() {
    let string = r#"
      continue down-left
      group stroke black {
        text "Now"
        box rad 4pt "What do we need to start doing now"
      }
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn text_colors() {
    let string = r#"
      text "Red text" color red
      text "On yellow" fill yellow
      move 10 right
      text "Hex" color white fill #645590 fit
      move 10 right
      text "Red text that wraps around" color red fill red
      box "Box"
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn remember_the_future() {
    let string = r#"
      continue down-left
      group.now "Now" stroke black {
        box.step3 "What do we need to start doing now"
      }
      group.future "March" .nw 8cm right from now.ne stroke black {
        box.step1 "Imagine it is four months into the future"
        box.step2 "What would you like to write about the past period"
        box.note "IMPORTANT: write in past tense"
      }
      line route from now.n 1cm up end future.n
      line route from future.s 1cm down end now.s
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn whole_ast() {
    let string = r#"
      continue down-left
      group.now "Now" stroke black {
        box.step3 "What do we need to start doing now"
      }
      group.future "March" .nw 1cm right from now.ne stroke black {
        box.step1 "Imagine it is four months into the future"
        box.step2 "What would you like to write about the past period"
        box.note "IMPORTANT: write in past tense"
      }
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn side_by_side() {
    let string = r#"
      continue down-left
      box.left "This goes to the left hand side"
      box.right "While this goes to the right hand side" .nw 2cm right 1cm down from left.ne
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn width_and_height() {
    let string = r#"
      continue down-left
      box wd 4cm ht 4cm "This goes to the left hand side"
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn right_center_left() {
    let string = r#"
      continue down-left
      box.left "This goes to the left hand side" color green fill white
      box.right "While this goes to the right hand side" color magenta fill dgray text white .w 2cm right from left.ne
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn fill_shapes() {
    let string = r#"
      box "Box" fill yellow thick
      arrow
      oval "Oval" fill yellow
      file "File" fill yellow color red
      cylinder "Cylinder" fill yellow
      ellipse "Ellipse" fill yellow dashed
      circle "C" fill yellow dotted
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn diamonds() {
    let string = r#"
      oval "Start" fit
      arrow
      diamond.more "More work?" fill yellow
      arrow "yes" above
      box.work "Work"
      arc from work.n to more.ne -> dashed
      arrow from more.s 1cm down "no" right
      oval "Stop" fit 1cm down from more.s
      diamond.long "A longer question that needs more space?" 1in right from work.e color red thick
      arrow from work.e to long.w
      diamond "Fits on one line" fit 1in right from long.e
      dot at long.ne color blue
      dot at long.nw same
      dot at long.se same
      dot at long.sw same
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn arcs() {
    let string = r#"
      box.a "A"
      box.b "B" 2in right from a.e
      box.c "C" 2in right from b.e
      arc from a.n end b.n cw -> "next" above
      arc from b.s end a.s cw -> "back" below color red thick
      arc from b.n end c.n cw rad 5cm <-> "flatter" above
      arc from b.s end c.s rad 1cm *-> "half" above
      dot at c.e
      arc ->
      box "Up"
      dot at c.e
      arc cw rad 1cm ->
      box "Down"
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn path_endings() {
    let string = r#"
      box.a "A"
      box.b "B" 1in right
      path -> from a.s 1cm down to b.s
      path <-> from a.n 1cm up to b.n thick color red
      path *-* from b.e 1cm right 1cm down 1cm left dashed
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn text_styles() {
    let string = r#"
      box "bold" bold "italic" italic "both" bold italic "mono" mono
      arrow ln 3cm "big" big "small" small italic
      box fit "small small" small small "small" small "normal" "big" big "big big" big big
      arrow ln 3cm "above" bold above "below" below mono
      diamond "Yes or no?" big bold
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn text_styles_in_groups() {
    let string = r#"
      group "Title" bold "with a longer subtitle that wraps" small italic color black pd 8 {
        circle "C" big big bold
        text "plain text" italic wd 2cm
        text "fitted" big bold fit
      }
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn text_with_several_strings() {
    let string = r#"
      text "Title" big bold "a subtitle that has to wrap" italic "last\nlines" fill yellow
      move
      text "fitted" bold "on two lines" small fit fill blue
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn chop() {
    let string = r#"
      circle.hub "hub"
      box.a "box" rad 10 1in up 1in right from hub.c
      cylinder.b "cylinder" 2in right from hub.c
      diamond.c "diamond" 1in down 1.5in right from hub.c
      file.d "file" 1in down 1in left from hub.c
      oval.e "oval" 1in up 1in left from hub.c
      ellipse.f "ellipse" 2in left from hub.c
      arrow from hub to a chop
      arrow from hub to b chop
      arrow from hub to c chop
      arrow from d to hub chop
      arrow from hub to e chop
      line from hub to f chop dashed
      path from f 1in down to d chop ->
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn closed_paths() {
    let string = r#"
      path 1in right 1in down close fill yellow color red "triangle" below
      move 1in right
      path 1in right 0.5in down 1in left close thickest dashed
      move 1in right
      path 1in right 0.5in up 0.5in right 1in down 1.5in left close fill green thin
      move 1in right
      path 1in right 1in down 1in left close fill blue invisible
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn continue_after_slanted_line() {
    let string = r#"
      box.a "A"
      box.b "B" 1in right 1in down from a.se
      arrow from a.e to b.n
      arrow "continues" color red
      line from b.w to a.s
      arrow ln 1cm color blue
      arrow from a.n to 1/4 b.n dashed
      box "1cm up" 1cm up
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn font_in_group() {
    let string = r#"
      group "Title" color black { set font 16pt box "B" }
      box "after the group"
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn group_background() {
    let string = r#"
      set group pd 12 rad 8
      group "Group" fill yellow text red color red {
        box "A"
        group "Inner" fill blue { box "B" fill white arrow box "C" }
      }
      flow 1cm
      group "No border" fill green { box "D" }
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn set_defaults() {
    let string = r#"
      set oval wd 2cm ht 1cm color blue fill blue
      set line ln 1cm thick
      set arrow color red
      oval "start"
      arrow
      oval "middle"
      line
      oval "end"
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn diagonal_lines() {
    let string = r#"
      box.a "A"
      arrow 1in right 1cm down "arrow" above
      box.b "B"
      line from a.s 1in right 1in down <->
      path from b.s 1cm down 1in right ->
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn dashed_and_dotted() {
    let string = r#"
      box.a "A"
      box.b "B" 1in right from a.e
      box.c "C" 1in right from b.e
      arrow from a.e end b.w dashed "dashed" above
      arrow from b.e end c.w dotted <-> "dotted" above
      arc from a.n end b.n cw -> dashed color red thick
      arc from b.n end c.n cw dotted *->
      line from a.s 1cm down end c.s route dashed "opaque" center opaque
      box "D" 1in right from c.e <-> dashed
      "#;
    assert_diagram!(string);
  }

  #[test]
  fn top_down_line() {
    let string = r#"
      continue down-left
      box.top    "Top"
      box.bottom "Bottom" .n 2cm down from top.s
      arrow from top.s end bottom.n
      dot at top.s color red rad 4pt
      dot at top.n color green rad 4pt
      "#;
    assert_diagram!(string);
  }
}
