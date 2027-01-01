use pest::error::{Error, ErrorVariant};
use pest::iterators::Pair;

use crate::diagram::conversion::Conversion;
use crate::diagram::index::Index;
use crate::diagram::parser::{ParseError, Rule};
use crate::diagram::rules::Rules;

/// Finds mistakes that the grammar accepts. Runs before a statement is converted,
/// because after conversion the position in the source is lost.
pub(crate) fn check_statement(pair: &Pair<Rule>, index: &Index) -> Result<(), ParseError> {
  match pair.as_rule() {
    // Statements inside a group can refer to each other, so they are checked when it is their turn
    Rule::group => Rules::find_rule(pair, Rule::closed_attributes)
      .map_or(Ok(()), |attributes| check_inner(&attributes, index)),
    Rule::text if Rules::dig_rule(pair, Rule::string).is_none() => Err(error_at(pair, "text needs a string".into())),
    Rule::path => check_path(pair).and_then(|_| check_inner(pair, index)),
    Rule::diamond | Rule::ellipse | Rule::oval | Rule::closed_config => check_radius(pair).and_then(|_| check_inner(pair, index)),
    _ => check_inner(pair, index)
  }
}

fn check_radius(pair: &Pair<Rule>) -> Result<(), ParseError> {
  let configured = Rules::find_rule(pair, Rule::closed_shapes);
  let name = match (pair.as_rule(), configured.as_ref().map(|shape| shape.as_str())) {
    (Rule::diamond, _) | (_, Some("diamond")) => "a diamond",
    (Rule::ellipse, _) | (_, Some("ellipse")) => "an ellipse",
    (Rule::oval, _) | (_, Some("oval")) => "an oval",
    _ => return Ok(())
  };
  Rules::dig_rule(pair, Rule::radius).map_or(Ok(()), |radius| Err(error_at(&radius, format!("{name} has no radius"))))
}

fn check_path(pair: &Pair<Rule>) -> Result<(), ParseError> {
  let find = |rule| Rules::dig_rule(pair, rule);
  match (find(Rule::close), find(Rule::fill), find(Rule::endings)) {
    (None, Some(fill), _) => Err(error_at(&fill, "fill needs a path with close".into())),
    (Some(_), _, Some(endings)) => Err(error_at(&endings, "a path with close has no ends".into())),
    (Some(close), ..) => {
      let points = pair.clone().into_inner().flatten()
        .filter(|inner| matches!(inner.as_rule(), Rule::rel_movement | Rule::abs_movement | Rule::target))
        .count();
      // The start is a point too
      if points < 2 { Err(error_at(&close, "close needs at least 3 points".into())) } else { Ok(()) }
    }
    _ => Ok(())
  }
}

fn check_inner(pair: &Pair<Rule>, index: &Index) -> Result<(), ParseError> {
  pair.clone().into_inner().try_for_each(|inner| match inner.as_rule() {
    Rule::stroke | Rule::fill | Rule::text_color => check_color(&inner),
    Rule::fraction => check_fraction(&inner),
    Rule::object_edge => {
      // Only a location can leave out the position before the type, as in `from box`
      let by_type = pair.as_rule().is_location_object();
      check_object(&inner, index, by_type)
    }
    _ => check_inner(&inner, index)
  })
}

fn check_color(pair: &Pair<Rule>) -> Result<(), ParseError> {
  match Rules::find_rule(pair, Rule::id) {
    Some(id) if Conversion::color_named(id.as_str()).is_none() => {
      Err(error_at(&id, format!("unknown color '{}'", id.as_str())))
    }
    _ => Ok(())
  }
}

fn check_fraction(pair: &Pair<Rule>) -> Result<(), ParseError> {
  match pair.clone().into_inner().nth(1) {
    Some(divisor) if divisor.as_str().parse() == Ok(0_f32) => Err(error_at(&divisor, "cannot divide by zero".into())),
    _ => Ok(())
  }
}

fn check_object(pair: &Pair<Rule>, index: &Index, by_type: bool) -> Result<(), ParseError> {
  let Some(id) = pair.clone().into_inner().next() else { return Ok(()) };
  let object = if by_type { index.find_object(id.as_str()) } else { index.find_id(id.as_str()) };
  match object {
    Some(_) => Ok(()),
    None => Err(error_at(&id, format!("no earlier shape '{}'", id.as_str())))
  }
}

fn error_at(pair: &Pair<Rule>, message: String) -> ParseError {
  Error::new_from_span(ErrorVariant::CustomError { message }, pair.as_span()).into()
}
