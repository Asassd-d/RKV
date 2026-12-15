use std::env::args;
use std::fs::{read_to_string, write};
use std::io::Result;

use inkwell::context::Context;

pub mod frontend;

fn main() -> Result<()> {
    let mut args = args();
    args.next();

    let _mode = args.next().unwrap();
    let input = args.next().unwrap();
    args.next();
    let output = args.next().unwrap();

    let input = read_to_string(input)?;

    let ast = frontend::lalrpop::parse(&input).unwrap();

    let ctx = Context::create();
    let ir_gen = frontend::inkwell::IRGenerator::new(&ctx);
    ir_gen.codegen_comp_unit(&ast).unwrap();

    write(&output, ir_gen.ir_string())?;

    Ok(())
}
