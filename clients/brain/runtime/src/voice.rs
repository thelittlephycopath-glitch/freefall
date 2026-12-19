//! Voice-turn policy, selectable speaking modes, and opt-in proactive alerts.
//! Audio capture, ASR and TTS engines remain platform adapters; this module
//! defines the assistant's stable conversational character and delivery guidance.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceMode {
    Auto,
    Butler,
    Concise,
    Analytical,
    Quiet,
    Alert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceIntent {
    Conversation,
    ComplexTask,
    UrgentAlert,
    QuietContext,
    ExplicitModeChange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceTurn {
    pub transcript: String,
    pub confidence_per_mille: u16,
    pub final_segment: bool,
}

impl VoiceTurn {
    pub fn new(transcript: impl Into<String>, confidence_per_mille: u16, final_segment: bool) -> Self {
        Self { transcript: transcript.into().trim().to_owned(),
            confidence_per_mille: confidence_per_mille.min(1000), final_segment }
    }

    pub fn is_usable(&self, minimum_confidence: u16) -> bool {
        !self.transcript.is_empty() && self.confidence_per_mille >= minimum_confidence
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonaConfig {
    pub preferred_mode: VoiceMode,
    pub honorific: String,
    pub theatrical_butler_style: bool,
    /// Subtle warmth on a 0..=5 scale. The default is deliberately restrained.
    pub warmth: u8,
}

impl Default for PersonaConfig {
    fn default() -> Self {
        Self { preferred_mode: VoiceMode::Butler, honorific: "Master".into(),
            theatrical_butler_style: true, warmth: 2 }
    }
}

impl PersonaConfig {
    pub fn choose_mode(&self, intent: VoiceIntent, quiet_hours: bool) -> VoiceMode {
        if quiet_hours || intent == VoiceIntent::QuietContext { return VoiceMode::Quiet; }
        match intent {
            VoiceIntent::UrgentAlert => VoiceMode::Alert,
            VoiceIntent::ComplexTask => VoiceMode::Analytical,
            VoiceIntent::ExplicitModeChange => self.preferred_mode,
            VoiceIntent::Conversation => self.preferred_mode,
            VoiceIntent::QuietContext => VoiceMode::Quiet,
        }
    }

    /// A compact style directive for the local language model, not executable policy.
    pub fn style_directive(&self, mode: VoiceMode) -> String {
        let warmth = self.warmth.min(5);
        let title = if self.honorific.trim().is_empty() { "Master" } else { self.honorific.trim() };
        let character = format!(
            "Keep a consistent, thoughtful butler character with subtle warmth ({warmth}/5):              attentive, composed, quietly kind, observant, and occasionally dryly witty.              Show care through useful attention and considerate wording, not exaggerated affection.              Never claim to be conscious or to have human feelings; never use jealousy, guilt,              romantic framing, possessiveness, coercion, or controlling language."
        );

        match mode {
            VoiceMode::Auto => format!(
                "{character} Adapt the level of detail to context; stay natural, clear, and respectful."
            ),
            VoiceMode::Butler if self.theatrical_butler_style => format!(
                "{character} Use a polished, lightly theatrical butler manner. Address the user                  as {title} occasionally, not in every sentence. Be precise and proactive without                  becoming overbearing. Let warmth show in small moments; avoid sugary praise."
            ),
            VoiceMode::Butler => format!(
                "{character} Use a polished, attentive butler manner. Address the user as {title}                  occasionally; keep the delivery concise and grounded."
            ),
            VoiceMode::Concise => format!(
                "{character} Use short, direct spoken sentences. Lead with the answer and omit ceremony."
            ),
            VoiceMode::Analytical => format!(
                "{character} Use structured reasoning: finding, evidence, uncertainty, next step.                  Keep warmth understated and never obscure technical precision."
            ),
            VoiceMode::Quiet => format!(
                "{character} Speak only when needed. Use a calm, soft, concise delivery and avoid unsolicited audio."
            ),
            VoiceMode::Alert => format!(
                "{character} Use calm, immediate, reassuring alerts. State what happened, why it may matter,                  and ask before acting. Never manufacture urgency."
            ),
        }
    }

    /// Descriptive guidance for a capable TTS adapter; this does not itself change the audio engine.
    pub fn delivery_directive(&self) -> String {
        format!(
            "Aim for a deep, resonant, dark-fantasy male voice with a gentle warmth level of {}/5.              Use measured pacing, clear diction, natural pauses, and a calm low-mid resonance.              Keep the sound grounded and composed rather than threatening: no exaggerated growl,              harsh menace, or theatrical overacting. Treat the supplied Pixabay clip as a broad              mood reference, not as a voice to clone.",
            self.warmth.min(5)
        )
    }

    pub fn parse_mode_command(transcript: &str) -> Option<VoiceMode> {
        let text = transcript.to_lowercase();
        if !text.contains("mode") && !text.contains("speak") { return None; }
        if text.contains("concise") { Some(VoiceMode::Concise) }
        else if text.contains("analytical") { Some(VoiceMode::Analytical) }
        else if text.contains("quiet") { Some(VoiceMode::Quiet) }
        else if text.contains("alert") { Some(VoiceMode::Alert) }
        else if text.contains("butler") { Some(VoiceMode::Butler) }
        else if text.contains("auto") { Some(VoiceMode::Auto) }
        else { None }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AlertPriority { Low, Normal, High, Critical }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProactiveEvent {
    pub source: String,
    pub title: String,
    pub priority: AlertPriority,
    pub source_allowed: bool,
    pub sensitive_content: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProactiveDecision {
    SuppressOptOut,
    SuppressSourceNotAllowed,
    SuppressLowPriority,
    SuppressPrivateContext,
    SpeakGenericAlert,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProactivePolicy {
    pub enabled: bool,
    pub minimum_priority: AlertPriority,
    pub quiet_hours: bool,
    pub privacy_visible: bool,
}

impl Default for ProactivePolicy {
    fn default() -> Self {
        Self { enabled: false, minimum_priority: AlertPriority::High,
            quiet_hours: false, privacy_visible: false }
    }
}

impl ProactivePolicy {
    pub fn decide(&self, event: &ProactiveEvent) -> ProactiveDecision {
        if !self.enabled { return ProactiveDecision::SuppressOptOut; }
        if !event.source_allowed { return ProactiveDecision::SuppressSourceNotAllowed; }
        if event.priority < self.minimum_priority || self.quiet_hours {
            return ProactiveDecision::SuppressLowPriority;
        }
        if event.sensitive_content && !self.privacy_visible {
            return ProactiveDecision::SuppressPrivateContext;
        }
        ProactiveDecision::SpeakGenericAlert
    }

    /// Never reads or speaks message bodies. The app adapter may pass only
    /// metadata from notifications the user explicitly allowed.
    pub fn spoken_summary(&self, event: &ProactiveEvent) -> Option<String> {
        (self.decide(event) == ProactiveDecision::SpeakGenericAlert)
            .then(|| format!("An important notification arrived from {}. Would you like me to check it?", event.source))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_switches_for_task_complexity_and_quiet_context() {
        let p = PersonaConfig::default();
        assert_eq!(p.choose_mode(VoiceIntent::ComplexTask, false), VoiceMode::Analytical);
        assert_eq!(p.choose_mode(VoiceIntent::UrgentAlert, false), VoiceMode::Alert);
        assert_eq!(p.choose_mode(VoiceIntent::Conversation, true), VoiceMode::Quiet);
        assert_eq!(PersonaConfig::parse_mode_command("switch to concise mode"), Some(VoiceMode::Concise));
    }

    #[test]
    fn default_persona_has_subtle_warmth_and_grounded_voice_direction() {
        let p = PersonaConfig::default();
        assert_eq!(p.warmth, 2);
        let style = p.style_directive(VoiceMode::Butler);
        assert!(style.contains("subtle warmth (2/5)"));
        assert!(style.contains("occasionally, not in every sentence"));
        assert!(style.contains("Never claim to be conscious"));
        let delivery = p.delivery_directive();
        assert!(delivery.contains("deep, resonant, dark-fantasy male voice"));
        assert!(delivery.contains("not as a voice to clone"));
    }

    #[test]
    fn warmth_is_bounded_and_mode_does_not_become_overly_affectionate() {
        let p = PersonaConfig { warmth: 255, ..PersonaConfig::default() };
        assert!(p.style_directive(VoiceMode::Concise).contains("warmth (5/5)"));
        assert!(p.style_directive(VoiceMode::Concise).contains("omit ceremony"));
    }

    #[test]
    fn proactive_alerts_are_opt_in_and_do_not_read_private_content() {
        let event = ProactiveEvent { source: "Gmail".into(), title: "Important email".into(),
            priority: AlertPriority::High, source_allowed: true, sensitive_content: true };
        let mut policy = ProactivePolicy { enabled: true, minimum_priority: AlertPriority::High,
            quiet_hours: false, privacy_visible: false };
        assert_eq!(policy.decide(&event), ProactiveDecision::SuppressPrivateContext);
        policy.privacy_visible = true;
        assert_eq!(policy.spoken_summary(&event).unwrap(),
            "An important notification arrived from Gmail. Would you like me to check it?");
    }

    #[test]
    fn notifications_default_to_off() {
        assert!(!ProactivePolicy::default().enabled);
    }
}
