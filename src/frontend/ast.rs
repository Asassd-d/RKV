#[derive(Debug, PartialEq, Eq)]
pub struct CompUnit {
    pub func_def: FuncDef,
}

#[derive(Debug, PartialEq, Eq)]
pub struct FuncDef {
    pub func_type: FuncType,
    pub id: String,
    pub block: Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FuncType {
    Int,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    pub stmt: Stmt,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Stmt {
    pub exp: Exp,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Exp {
    pub l_or_exp: LOrExp,
}

#[derive(Debug, PartialEq, Eq)]
pub enum UnaryExp {
    PrimaryExp(PrimaryExp),
    Unary { op: UnaryOp, exp: Box<UnaryExp> },
}

#[derive(Debug, PartialEq, Eq)]
pub enum PrimaryExp {
    Exp(Box<Exp>),
    Number(u64),
}

#[derive(Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Plus,
    Minus,
    Not,
}

impl UnaryOp {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Plus => "+",
            Self::Minus => "-",
            Self::Not => "!",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MulOp {
    Mul,
    Div,
    Mod,
}

#[derive(Debug, PartialEq, Eq)]
pub enum MulExp {
    UnaryExp(UnaryExp),
    Mul {
        m_exp: Box<MulExp>,
        op: MulOp,
        u_exp: Box<UnaryExp>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddOp {
    Add,
    Sub,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AddExp {
    MulExp(MulExp),
    Add {
        a_exp: Box<AddExp>,
        op: AddOp,
        m_exp: Box<MulExp>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelOp {
    Lt,
    Gt,
    Le,
    Ge,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RelExp {
    AddExp(AddExp),
    Rel {
        r_exp: Box<RelExp>,
        op: RelOp,
        a_exp: Box<AddExp>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqOp {
    Eq,
    Ne,
}

#[derive(Debug, PartialEq, Eq)]
pub enum EqExp {
    RelExp(RelExp),
    Eq {
        e_exp: Box<EqExp>,
        op: EqOp,
        r_exp: Box<RelExp>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LAndOp {
    And,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LAndExp {
    EqExp(EqExp),
    LAnd {
        l_exp: Box<LAndExp>,
        op: LAndOp,
        e_exp: Box<EqExp>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LOrOp {
    Or,
}

#[derive(Debug, PartialEq, Eq)]
pub enum LOrExp {
    LAndExp(LAndExp),
    LOr {
        lo_exp: Box<LOrExp>,
        op: LOrOp,
        la_exp: Box<LAndExp>,
    },
}
