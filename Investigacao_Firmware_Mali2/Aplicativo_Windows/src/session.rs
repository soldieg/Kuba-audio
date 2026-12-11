#[derive(Debug, PartialEq, Eq)]
pub enum StepOutcome { Succeeded, Failed(i32), TimedOut }
pub fn interpret_result(code: Option<i32>) -> StepOutcome {
    match code { Some(0) => StepOutcome::Succeeded, Some(c) => StepOutcome::Failed(c), None => StepOutcome::TimedOut }
}
pub fn has_response(status: &str) -> bool {
    let compact: String = status.chars().filter(|c| !c.is_whitespace()).collect();
    compact.contains("\"status\":\"RESPOSTA_RCSP_CORRESPONDENTE\"")
}
