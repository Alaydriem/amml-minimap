// what a message line says
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MessageText {
    // shown as it is, in English
    Plain(String),
    // nobody else can be chosen; the number is the limit
    ChosenFull(usize),
}
