use lalrpop_util::lalrpop_mod;

use super::ast::CompUnit;

lalrpop_mod!(parser);

pub fn parse(input: &str) -> Result<CompUnit, String> {
    parser::CompUnitParser::new()
        .parse(input)
        .map_err(|error| error.to_string())
}
