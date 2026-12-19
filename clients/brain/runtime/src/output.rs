//! Concise output and minimal-engineering modes, applied only to prose.
//!
//! Tool payloads, safety decisions, structured data, and command streams are
//! never rewritten by these directives.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CavemanMode { Off, Normal, Maximum }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PonytailMode { Off, Lite, Full, Ultra }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputKind { Narrative, ToolPayload, SafetyDecision, CommandStream, StructuredData }

pub fn system_directive(kind: OutputKind, caveman: CavemanMode, ponytail: PonytailMode) -> String {
    if kind != OutputKind::Narrative { return String::new(); }
    let mut directives = Vec::new();
    match caveman {
        CavemanMode::Off => {},
        CavemanMode::Normal => directives.push("Communicate directly. Remove filler and repetition while preserving facts, caveats, and useful context."),
        CavemanMode::Maximum => directives.push("Use compact, plain language. Keep every material fact, limitation, and necessary step; do not omit evidence."),
    }
    match ponytail {
        PonytailMode::Off => {},
        PonytailMode::Lite => directives.push("Prefer the smallest correct implementation and reuse existing code."),
        PonytailMode::Full => directives.push("Read the relevant flow first. Prefer existing code and the standard library; avoid speculative abstractions and dependencies."),
        PonytailMode::Ultra => directives.push("Use the minimal solution that fully satisfies the request. Trace callers before edits; reuse existing code; prefer standard-library features; avoid speculative layers and dependencies; add the smallest meaningful test for non-trivial logic."),
    }
    if ponytail != PonytailMode::Off {
        directives.push("Never simplify away trust-boundary validation, security, accessibility, error handling, data-loss protection, or explicitly requested behavior.");
    }
    directives.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn maximum_modes_keep_safety_requirements() {
        let text = system_directive(OutputKind::Narrative, CavemanMode::Maximum, PonytailMode::Ultra);
        assert!(text.contains("plain language"));
        assert!(text.contains("Never simplify away"));
    }
    #[test]
    fn machine_payloads_are_not_rewritten() {
        assert!(system_directive(OutputKind::CommandStream, CavemanMode::Maximum, PonytailMode::Ultra).is_empty());
        assert!(system_directive(OutputKind::SafetyDecision, CavemanMode::Maximum, PonytailMode::Ultra).is_empty());
    }
}
