use crate::value::Value;

#[derive(Debug, Clone)]
pub enum CompareOp {
    Eq,
    Ne,
    Gt,
    Ge,
    Lt,
    Le,
}

#[derive(Debug, Clone)]
pub struct WhereClause {
    pub column_name: String,
    pub column_index: usize,
    pub operator: CompareOp,
    pub value: Value,
}
