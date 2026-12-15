use inkwell::IntPredicate;
use inkwell::basic_block::BasicBlock;
use inkwell::context::Context;
use inkwell::values::{FunctionValue, IntValue};

use crate::frontend::ast::{self, MulOp, UnaryOp};

#[derive(Debug)]
pub struct IRGenerator<'ctx> {
    ctx: &'ctx Context,
    module: inkwell::module::Module<'ctx>,
    builder: inkwell::builder::Builder<'ctx>,
}

impl<'ctx> IRGenerator<'ctx> {
    pub fn new(ctx: &'ctx Context) -> Self {
        let module = ctx.create_module("fibra");
        let builder = ctx.create_builder();

        Self {
            ctx: ctx,
            module: module,
            builder: builder,
        }
    }

    fn current_function(&self) -> Result<FunctionValue<'ctx>, String> {
        let current_bb = self
            .builder
            .get_insert_block()
            .ok_or("no active basic block")?;
        current_bb
            .get_parent()
            .ok_or_else(|| "basic block has no parent function".to_string())
    }

    fn codegen_cond_from_i32(
        &self,
        val: IntValue<'ctx>,
        true_bb: BasicBlock<'ctx>,
        false_bb: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        let zero = self.ctx.i32_type().const_zero();
        let cond = self
            .builder
            .build_int_compare(IntPredicate::NE, val, zero, "tobool")
            .map_err(|e| e.to_string())?;
        self.builder
            .build_conditional_branch(cond, true_bb, false_bb)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn materialize_cond<F>(&self, emit_cond: F) -> Result<IntValue<'ctx>, String>
    where
        F: FnOnce(BasicBlock<'ctx>, BasicBlock<'ctx>) -> Result<(), String>,
    {
        let current_fn = self.current_function()?;
        let true_bb = self.ctx.append_basic_block(current_fn, "cond.true");
        let false_bb = self.ctx.append_basic_block(current_fn, "cond.false");
        let merge_bb = self.ctx.append_basic_block(current_fn, "cond.end");

        emit_cond(true_bb, false_bb)?;

        self.builder.position_at_end(true_bb);
        self.builder
            .build_unconditional_branch(merge_bb)
            .map_err(|e| e.to_string())?;

        self.builder.position_at_end(false_bb);
        self.builder
            .build_unconditional_branch(merge_bb)
            .map_err(|e| e.to_string())?;

        self.builder.position_at_end(merge_bb);
        let i32_ty = self.ctx.i32_type();
        let phi = self
            .builder
            .build_phi(i32_ty, "cond.res")
            .map_err(|e| e.to_string())?;
        let one = i32_ty.const_int(1, false);
        let zero = i32_ty.const_zero();
        phi.add_incoming(&[(&one, true_bb), (&zero, false_bb)]);

        Ok(phi.as_basic_value().into_int_value())
    }

    pub fn codegen_cond_exp(
        &self,
        exp: &ast::Exp,
        true_bb: BasicBlock<'ctx>,
        false_bb: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        self.codegen_cond_lor(&exp.l_or_exp, true_bb, false_bb)
    }

    pub fn codegen_cond_lor(
        &self,
        exp: &ast::LOrExp,
        true_bb: BasicBlock<'ctx>,
        false_bb: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        match exp {
            ast::LOrExp::LAndExp(la) => self.codegen_cond_land(la, true_bb, false_bb),
            ast::LOrExp::LOr {
                lo_exp,
                op: _,
                la_exp,
            } => {
                let current_fn = self.current_function()?;
                let rhs_bb = self.ctx.append_basic_block(current_fn, "lor.rhs");

                self.codegen_cond_lor(lo_exp, true_bb, rhs_bb)?;
                self.builder.position_at_end(rhs_bb);
                self.codegen_cond_land(la_exp, true_bb, false_bb)
            }
        }
    }

    pub fn codegen_cond_land(
        &self,
        exp: &ast::LAndExp,
        true_bb: BasicBlock<'ctx>,
        false_bb: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        match exp {
            ast::LAndExp::EqExp(e) => self.codegen_cond_eq(e, true_bb, false_bb),
            ast::LAndExp::LAnd {
                l_exp,
                op: _,
                e_exp,
            } => {
                let current_fn = self.current_function()?;
                let rhs_bb = self.ctx.append_basic_block(current_fn, "land.rhs");

                self.codegen_cond_land(l_exp, rhs_bb, false_bb)?;
                self.builder.position_at_end(rhs_bb);
                self.codegen_cond_eq(e_exp, true_bb, false_bb)
            }
        }
    }

    pub fn codegen_cond_eq(
        &self,
        exp: &ast::EqExp,
        true_bb: BasicBlock<'ctx>,
        false_bb: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        match exp {
            ast::EqExp::RelExp(r) => self.codegen_cond_rel(r, true_bb, false_bb),
            ast::EqExp::Eq { e_exp, op, r_exp } => {
                let lhs = self.codegen_eq_exp(e_exp)?;
                let rhs = self.codegen_rel_exp(r_exp)?;
                let (pred, name) = match op {
                    ast::EqOp::Eq => (IntPredicate::EQ, "eq"),
                    ast::EqOp::Ne => (IntPredicate::NE, "ne"),
                };
                let cmp = self
                    .builder
                    .build_int_compare(pred, lhs, rhs, name)
                    .map_err(|e| e.to_string())?;
                self.builder
                    .build_conditional_branch(cmp, true_bb, false_bb)
                    .map_err(|e| e.to_string())?;
                Ok(())
            }
        }
    }

    pub fn codegen_cond_rel(
        &self,
        exp: &ast::RelExp,
        true_bb: BasicBlock<'ctx>,
        false_bb: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        match exp {
            ast::RelExp::AddExp(a) => self.codegen_cond_add(a, true_bb, false_bb),
            ast::RelExp::Rel { r_exp, op, a_exp } => {
                let lhs = self.codegen_rel_exp(r_exp)?;
                let rhs = self.codegen_add_exp(a_exp)?;
                let (pred, name) = match op {
                    ast::RelOp::Lt => (IntPredicate::SLT, "lt"),
                    ast::RelOp::Gt => (IntPredicate::SGT, "gt"),
                    ast::RelOp::Le => (IntPredicate::SLE, "le"),
                    ast::RelOp::Ge => (IntPredicate::SGE, "ge"),
                };
                let cmp = self
                    .builder
                    .build_int_compare(pred, lhs, rhs, name)
                    .map_err(|e| e.to_string())?;
                self.builder
                    .build_conditional_branch(cmp, true_bb, false_bb)
                    .map_err(|e| e.to_string())?;
                Ok(())
            }
        }
    }

    pub fn codegen_cond_add(
        &self,
        exp: &ast::AddExp,
        true_bb: BasicBlock<'ctx>,
        false_bb: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        match exp {
            ast::AddExp::MulExp(m) => self.codegen_cond_mul(m, true_bb, false_bb),
            ast::AddExp::Add { .. } => {
                let val = self.codegen_add_exp(exp)?;
                self.codegen_cond_from_i32(val, true_bb, false_bb)
            }
        }
    }

    pub fn codegen_cond_mul(
        &self,
        exp: &ast::MulExp,
        true_bb: BasicBlock<'ctx>,
        false_bb: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        match exp {
            ast::MulExp::UnaryExp(u) => self.codegen_cond_unary(u, true_bb, false_bb),
            ast::MulExp::Mul { .. } => {
                let val = self.codegen_mul_exp(exp)?;
                self.codegen_cond_from_i32(val, true_bb, false_bb)
            }
        }
    }

    pub fn codegen_cond_unary(
        &self,
        exp: &ast::UnaryExp,
        true_bb: BasicBlock<'ctx>,
        false_bb: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        match exp {
            ast::UnaryExp::PrimaryExp(p) => self.codegen_cond_primary(p, true_bb, false_bb),
            ast::UnaryExp::Unary {
                op: UnaryOp::Not,
                exp: inner,
            } => self.codegen_cond_unary(inner, false_bb, true_bb),
            ast::UnaryExp::Unary {
                op: UnaryOp::Plus,
                exp: inner,
            } => self.codegen_cond_unary(inner, true_bb, false_bb),
            ast::UnaryExp::Unary {
                op: UnaryOp::Minus, ..
            } => {
                let val = self.codegen_unary_exp(exp)?;
                self.codegen_cond_from_i32(val, true_bb, false_bb)
            }
        }
    }

    pub fn codegen_cond_primary(
        &self,
        exp: &ast::PrimaryExp,
        true_bb: BasicBlock<'ctx>,
        false_bb: BasicBlock<'ctx>,
    ) -> Result<(), String> {
        match exp {
            ast::PrimaryExp::Exp(e) => self.codegen_cond_exp(e, true_bb, false_bb),
            ast::PrimaryExp::Number(n) => {
                let target = if *n != 0 { true_bb } else { false_bb };
                self.builder
                    .build_unconditional_branch(target)
                    .map_err(|e| e.to_string())?;
                Ok(())
            }
        }
    }

    pub fn ir_string(&self) -> String {
        self.module.print_to_string().to_string()
    }

    pub fn codegen_comp_unit(&self, unit: &ast::CompUnit) -> Result<(), String> {
        self.codegen_func_def(&unit.func_def)
    }

    pub fn codegen_func_def(&self, func: &ast::FuncDef) -> Result<(), String> {
        let fn_type = match func.func_type {
            ast::FuncType::Int => self.ctx.i32_type().fn_type(&[], false),
        };
        let fn_value = self.module.add_function(&func.id, fn_type, None);

        let entry = self.ctx.append_basic_block(fn_value, "entry");
        self.builder.position_at_end(entry);
        self.codegen_block(&func.block)?;

        if !fn_value.verify(true) {
            return Err(format!(
                "invalid LLVM IR generated for function `{}`",
                func.id
            ));
        }

        Ok(())
    }

    pub fn codegen_block(&self, block: &ast::Block) -> Result<(), String> {
        self.codegen_stmt(&block.stmt)
    }

    pub fn codegen_stmt(&self, stmt: &ast::Stmt) -> Result<(), String> {
        let ret_val = self.codegen_exp(&stmt.exp)?;
        self.builder
            .build_return(Some(&ret_val))
            .map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn codegen_exp(&self, exp: &ast::Exp) -> Result<IntValue<'ctx>, String> {
        self.codegen_l_or_exp(&exp.l_or_exp)
    }

    pub fn codegen_primary_exp(&self, exp: &ast::PrimaryExp) -> Result<IntValue<'ctx>, String> {
        match exp {
            ast::PrimaryExp::Exp(e) => self.codegen_exp(e),
            ast::PrimaryExp::Number(n) => Ok(self.ctx.i32_type().const_int(*n, false)),
        }
    }

    pub fn codegen_unary_exp(&self, exp: &ast::UnaryExp) -> Result<IntValue<'ctx>, String> {
        match exp {
            ast::UnaryExp::PrimaryExp(p) => self.codegen_primary_exp(p),
            ast::UnaryExp::Unary { op, exp: inner } => {
                let rhl = self.codegen_unary_exp(inner)?;

                match &op {
                    UnaryOp::Plus => Ok(rhl),
                    UnaryOp::Minus => self
                        .builder
                        .build_int_neg(rhl, "neg")
                        .map_err(|e| e.to_string()),
                    UnaryOp::Not => {
                        let zero = self.ctx.i32_type().const_zero();

                        let cmp = self
                            .builder
                            .build_int_compare(inkwell::IntPredicate::EQ, rhl, zero, "lnot")
                            .map_err(|e| e.to_string())?;

                        self.builder
                            .build_int_z_extend(cmp, self.ctx.i32_type(), "lnot_ext")
                            .map_err(|e| e.to_string())
                    }
                }
            }
        }
    }

    pub fn codegen_mul_exp(&self, exp: &ast::MulExp) -> Result<IntValue<'ctx>, String> {
        match exp {
            ast::MulExp::UnaryExp(u) => self.codegen_unary_exp(u),
            ast::MulExp::Mul { m_exp, op, u_exp } => {
                let lhs = self.codegen_mul_exp(m_exp)?;
                let rhs = self.codegen_unary_exp(u_exp)?;

                match &op {
                    MulOp::Mul => self
                        .builder
                        .build_int_mul(lhs, rhs, "mul")
                        .map_err(|e| e.to_string()),
                    MulOp::Div => self
                        .builder
                        .build_int_signed_div(lhs, rhs, "div")
                        .map_err(|e| e.to_string()),
                    MulOp::Mod => self
                        .builder
                        .build_int_signed_rem(lhs, rhs, "mod")
                        .map_err(|e| e.to_string()),
                }
            }
        }
    }

    pub fn codegen_add_exp(&self, exp: &ast::AddExp) -> Result<IntValue<'ctx>, String> {
        match exp {
            ast::AddExp::MulExp(m) => self.codegen_mul_exp(m),
            ast::AddExp::Add { a_exp, op, m_exp } => {
                let lhs = self.codegen_add_exp(a_exp)?;
                let rhs = self.codegen_mul_exp(m_exp)?;

                match op {
                    ast::AddOp::Add => self
                        .builder
                        .build_int_add(lhs, rhs, "add")
                        .map_err(|e| e.to_string()),
                    ast::AddOp::Sub => self
                        .builder
                        .build_int_sub(lhs, rhs, "sub")
                        .map_err(|e| e.to_string()),
                }
            }
        }
    }

    pub fn codegen_rel_exp(&self, exp: &ast::RelExp) -> Result<IntValue<'ctx>, String> {
        match exp {
            ast::RelExp::AddExp(a) => self.codegen_add_exp(a),
            ast::RelExp::Rel { r_exp, op, a_exp } => {
                let lhs = self.codegen_rel_exp(r_exp)?;
                let rhs = self.codegen_add_exp(a_exp)?;

                let (pred, name) = match op {
                    ast::RelOp::Lt => (IntPredicate::SLT, "lt"),
                    ast::RelOp::Gt => (IntPredicate::SGT, "gt"),
                    ast::RelOp::Le => (IntPredicate::SLE, "le"),
                    ast::RelOp::Ge => (IntPredicate::SGE, "ge"),
                };
                let i1_value = self
                    .builder
                    .build_int_compare(pred, lhs, rhs, name)
                    .map_err(|e| e.to_string())?;
                self.builder
                    .build_int_z_extend(i1_value, self.ctx.i32_type(), "rel_z_ext")
                    .map_err(|e| e.to_string())
            }
        }
    }

    pub fn codegen_eq_exp(&self, exp: &ast::EqExp) -> Result<IntValue<'ctx>, String> {
        match exp {
            ast::EqExp::RelExp(r) => self.codegen_rel_exp(r),
            ast::EqExp::Eq { e_exp, op, r_exp } => {
                let lhs = self.codegen_eq_exp(e_exp)?;
                let rhs = self.codegen_rel_exp(r_exp)?;

                match op {
                    ast::EqOp::Eq => {
                        let i1_value = self
                            .builder
                            .build_int_compare(inkwell::IntPredicate::EQ, lhs, rhs, "eq")
                            .map_err(|e| e.to_string())?;

                        self.builder
                            .build_int_z_extend(i1_value, self.ctx.i32_type(), "eq_z_ext")
                            .map_err(|e| e.to_string())
                    }
                    ast::EqOp::Ne => {
                        let i1_value = self
                            .builder
                            .build_int_compare(inkwell::IntPredicate::NE, lhs, rhs, "ne")
                            .map_err(|e| e.to_string())?;

                        self.builder
                            .build_int_z_extend(i1_value, self.ctx.i32_type(), "ne_z_ext")
                            .map_err(|e| e.to_string())
                    }
                }
            }
        }
    }

    pub fn codegen_l_and_exp(&self, exp: &ast::LAndExp) -> Result<IntValue<'ctx>, String> {
        match exp {
            ast::LAndExp::EqExp(e) => self.codegen_eq_exp(e),
            ast::LAndExp::LAnd { .. } => {
                self.materialize_cond(|t, f| self.codegen_cond_land(exp, t, f))
            }
        }
    }

    pub fn codegen_l_or_exp(&self, exp: &ast::LOrExp) -> Result<IntValue<'ctx>, String> {
        match exp {
            ast::LOrExp::LAndExp(la) => self.codegen_l_and_exp(la),
            ast::LOrExp::LOr { .. } => {
                self.materialize_cond(|t, f| self.codegen_cond_lor(exp, t, f))
            }
        }
    }
}
