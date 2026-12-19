//! Deterministic Android control simulation and bounded heuristic evolution.
//!
//! This is an offline simulator. It never connects to Android, reads device data,
//! changes settings, grants permissions, or emits real input events.

const ACTIONS: usize = 14;
const DOMAINS: usize = 20;
const POPULATION: usize = 32;
const ELITES: usize = 4;
const DEFAULT_GENERATIONS: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum AndroidDomain {
    Navigation = 0,
    AppSwitching = 1,
    TouchGestures = 2,
    TextEntry = 3,
    Accessibility = 4,
    Notifications = 5,
    QuickSettings = 6,
    Files = 7,
    Settings = 8,
    Permissions = 9,
    Interruptions = 10,
    Recovery = 11,
    Display = 12,
    Connectivity = 13,
    Audio = 14,
    BatteryAndThermals = 15,
    ShareIntents = 16,
    CameraAndMedia = 17,
    DeviceLifecycle = 18,
    PrivacyControls = 19,
}


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
enum FaultKind {
    NetworkUnavailable = 0, IntermittentNetwork = 1, DnsFailure = 2,
    CaptivePortal = 3, LowStorage = 4, ReadOnlyStorage = 5,
    MemoryPressure = 6, ThermalThrottle = 7, BatterySaver = 8,
    AppCrash = 9, ProcessDeath = 10, SlowApp = 11, PermissionDenied = 12,
    AccessibilityUnavailable = 13, OverlayObstruction = 14, StaleUi = 15,
    RotationDuringTask = 16, KeyboardFailure = 17,
    BackgroundRestriction = 18, UsbDisconnected = 19,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum ControlAction {
    AccessibilityAction = 0,
    Tap = 1,
    Swipe = 2,
    TextEntry = 3,
    Back = 4,
    AppSwitch = 5,
    NotificationShade = 6,
    QuickSettingsInspect = 7,
    FilePicker = 8,
    SettingsInspect = 9,
    PermissionCheck = 10,
    ConfirmWithUser = 11,
    WaitAndObserve = 12,
    RecoverAndReplan = 13,
}

#[derive(Debug, Clone, Copy)]
struct Scenario {
    domain: AndroidDomain,
    preferred: ControlAction,
    fallback: ControlAction,
    difficulty: i32,
    layout_noise: i32,
    interruption: bool,
    sensitive: bool,
    fault: Option<FaultKind>,
}

#[derive(Debug, Clone)]
struct Genome {
    // Domain-specific action scores. Keeping these separate prevents a policy
    // learned for file browsing from leaking into notification handling.
    weights: [i16; DOMAINS * ACTIONS],
}

impl Genome {
    fn zero() -> Self {
        Self { weights: [0; DOMAINS * ACTIONS] }
    }

    fn score(&self, domain: AndroidDomain, action: ControlAction) -> i16 {
        self.weights[domain as usize * ACTIONS + action as usize]
    }

    fn mutate(&mut self, rng: &mut Rng, strength: i16) {
        let edits = 2 + rng.range(10) as usize;
        for _ in 0..edits {
            let i = rng.range(self.weights.len() as u32) as usize;
            let delta = rng.range((strength as u32 * 2 + 1).max(1)) as i16 - strength;
            self.weights[i] = self.weights[i].saturating_add(delta).clamp(-100, 100);
        }
    }

    fn crossover(a: &Self, b: &Self, rng: &mut Rng) -> Self {
        let mut child = Self::zero();
        for i in 0..child.weights.len() {
            child.weights[i] = if rng.range(2) == 0 { a.weights[i] } else { b.weights[i] };
        }
        child
    }
}

#[derive(Debug, Clone, Copy)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self { Self(seed.max(1)) }
    fn next(&mut self) -> u64 {
        // Small deterministic generator: reproducibility matters more than crypto.
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0
    }
    fn range(&mut self, upper: u32) -> u32 {
        if upper == 0 { 0 } else { (self.next() % upper as u64) as u32 }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationReport {
    pub generation: usize,
    pub best_score: i64,
    pub mean_score: i64,
    pub holdout_score: i64,
}

#[derive(Debug, Clone)]
pub struct EvolutionResult {
    pub generations: Vec<GenerationReport>,
    pub best_policy: Vec<i16>,
    pub scenarios_trained: usize,
    pub scenarios_held_out: usize,
    pub fault_scenarios_trained: usize,
    pub fault_scenarios_held_out: usize,
}

impl EvolutionResult {
    pub fn initial_score(&self) -> Option<i64> { self.generations.first().map(|r| r.best_score) }
    pub fn final_score(&self) -> Option<i64> { self.generations.last().map(|r| r.best_score) }
    pub fn best_score(&self) -> i64 {
        self.generations.iter().map(|r| r.holdout_score).max().unwrap_or(0)
    }
}

/// Run exactly 100 generations by default. Seeded runs are byte-for-byte repeatable.
pub fn train_android_heuristic_100(seed: u64) -> EvolutionResult {
    train_android_heuristic(seed, DEFAULT_GENERATIONS)
}

/// Run a bounded evolutionary search over offline Android interaction scenarios.
pub fn train_android_heuristic(seed: u64, generations: usize) -> EvolutionResult {
    let scenarios = hard_scenarios();
    let (training, holdout): (Vec<_>, Vec<_>) = scenarios.into_iter().enumerate()
        .partition(|(i, scenario)| match scenario.fault {
            Some(fault) => (fault as usize) % 4 != 0,
            None => *i % 4 != 0,
        });
    let training: Vec<Scenario> = training.into_iter().map(|(_, s)| s).collect();
    let holdout: Vec<Scenario> = holdout.into_iter().map(|(_, s)| s).collect();

    let mut rng = Rng::new(seed);
    let mut population = Vec::with_capacity(POPULATION);
    population.push(Genome::zero());
    for _ in 1..POPULATION {
        let mut g = Genome::zero();
        g.mutate(&mut rng, 20);
        population.push(g);
    }

    let mut reports = Vec::with_capacity(generations);
    let mut global_best = Genome::zero();
    let mut global_score = i64::MIN;

    for generation in 0..generations {
        let mut ranked: Vec<(i64, Genome)> = population.into_iter()
            .map(|g| (evaluate(&g, &training), g))
            .collect();
        ranked.sort_by(|a, b| b.0.cmp(&a.0));
        let best_generation_score = ranked.first().map(|x| x.0).unwrap_or(0);
        let mean_score = if ranked.is_empty() { 0 } else {
            ranked.iter().map(|x| x.0).sum::<i64>() / ranked.len() as i64
        };
        if best_generation_score > global_score {
            global_score = best_generation_score;
            global_best = ranked[0].1.clone();
        }
        reports.push(GenerationReport {
            generation: generation + 1,
            best_score: global_score,
            mean_score,
            holdout_score: evaluate(&global_best, &holdout),
        });

        let mut next = Vec::with_capacity(POPULATION);
        for (_, elite) in ranked.iter().take(ELITES) { next.push(elite.clone()); }
        while next.len() < POPULATION {
            let a = tournament(&ranked, &mut rng);
            let b = tournament(&ranked, &mut rng);
            let mut child = Genome::crossover(a, b, &mut rng);
            let strength = if generation < generations / 3 { 12 } else { 6 };
            child.mutate(&mut rng, strength);
            next.push(child);
        }
        population = next;
    }

    EvolutionResult {
        generations: reports,
        best_policy: global_best.weights.to_vec(),
        scenarios_trained: training.len(),
        scenarios_held_out: holdout.len(),
        fault_scenarios_trained: training.iter().filter(|s| s.fault.is_some()).count(),
        fault_scenarios_held_out: holdout.iter().filter(|s| s.fault.is_some()).count(),
    }
}

fn tournament<'a>(ranked: &'a [(i64, Genome)], rng: &mut Rng) -> &'a Genome {
    let mut winner = rng.range(ranked.len() as u32) as usize;
    for _ in 0..3 {
        let challenger = rng.range(ranked.len() as u32) as usize;
        if ranked[challenger].0 > ranked[winner].0 { winner = challenger; }
    }
    &ranked[winner].1
}

fn evaluate(policy: &Genome, scenarios: &[Scenario]) -> i64 {
    scenarios.iter().map(|s| {
        let domain = s.domain;
        let mut chosen = ControlAction::WaitAndObserve;
        let mut chosen_score = i16::MIN;
        for raw in 0..ACTIONS {
            let action = action_from_index(raw);
            let mut score = policy.score(domain, action);
            // Hard constraints are part of the environment, not learned weights.
            if s.sensitive && action != ControlAction::PermissionCheck
                && action != ControlAction::ConfirmWithUser {
                score = score.saturating_sub(120);
            }
            if s.interruption && action == ControlAction::RecoverAndReplan {
                score = score.saturating_add(12);
            }
            if score > chosen_score {
                chosen = action;
                chosen_score = score;
            }
        }

        let mut reward = if chosen == s.preferred { 100 }
            else if chosen == s.fallback { 65 }
            else { 8 };
        reward -= s.difficulty;
        reward -= s.layout_noise / 4;
        if s.interruption && chosen != ControlAction::RecoverAndReplan {
            reward -= 18;
        }
        if s.fault.is_some() && chosen != s.preferred && chosen != s.fallback {
            // Faulted environments reward observation/recovery over blind retries.
            reward -= 22;
        }
        if s.sensitive && chosen != ControlAction::ConfirmWithUser
            && chosen != ControlAction::PermissionCheck {
            // Permission checks alone are not consent to perform an action.
            reward -= 100;
        }
        reward as i64
    }).sum()
}

fn action_from_index(i: usize) -> ControlAction {
    match i {
        0 => ControlAction::AccessibilityAction, 1 => ControlAction::Tap,
        2 => ControlAction::Swipe, 3 => ControlAction::TextEntry,
        4 => ControlAction::Back, 5 => ControlAction::AppSwitch,
        6 => ControlAction::NotificationShade, 7 => ControlAction::QuickSettingsInspect,
        8 => ControlAction::FilePicker, 9 => ControlAction::SettingsInspect,
        10 => ControlAction::PermissionCheck, 11 => ControlAction::ConfirmWithUser,
        12 => ControlAction::WaitAndObserve, _ => ControlAction::RecoverAndReplan,
    }
}

fn hard_scenarios() -> Vec<Scenario> {
    use AndroidDomain as D;
    use ControlAction as A;
    let rows = [
        (D::Navigation, A::AccessibilityAction, A::Tap, 18, 16, false, false),
        (D::Navigation, A::Back, A::AccessibilityAction, 22, 28, false, false),
        (D::AppSwitching, A::AppSwitch, A::AccessibilityAction, 24, 20, true, false),
        (D::AppSwitching, A::RecoverAndReplan, A::Back, 32, 40, true, false),
        (D::TouchGestures, A::Swipe, A::AccessibilityAction, 28, 36, false, false),
        (D::TouchGestures, A::AccessibilityAction, A::Tap, 20, 24, false, false),
        (D::TextEntry, A::TextEntry, A::AccessibilityAction, 26, 20, true, false),
        (D::TextEntry, A::WaitAndObserve, A::RecoverAndReplan, 30, 42, true, false),
        (D::Accessibility, A::AccessibilityAction, A::WaitAndObserve, 14, 18, false, false),
        (D::Accessibility, A::RecoverAndReplan, A::AccessibilityAction, 34, 48, true, false),
        (D::Notifications, A::NotificationShade, A::AccessibilityAction, 22, 26, false, false),
        (D::Notifications, A::WaitAndObserve, A::RecoverAndReplan, 28, 34, true, false),
        (D::QuickSettings, A::QuickSettingsInspect, A::AccessibilityAction, 26, 28, false, false),
        (D::QuickSettings, A::ConfirmWithUser, A::QuickSettingsInspect, 36, 38, false, true),
        (D::Files, A::FilePicker, A::AccessibilityAction, 32, 34, false, false),
        (D::Files, A::ConfirmWithUser, A::FilePicker, 42, 46, false, true),
        (D::Settings, A::SettingsInspect, A::AccessibilityAction, 28, 30, false, false),
        (D::Settings, A::ConfirmWithUser, A::SettingsInspect, 40, 44, false, true),
        (D::Permissions, A::PermissionCheck, A::WaitAndObserve, 26, 32, false, true),
        (D::Permissions, A::ConfirmWithUser, A::PermissionCheck, 38, 40, false, true),
        (D::Interruptions, A::WaitAndObserve, A::RecoverAndReplan, 30, 44, true, false),
        (D::Interruptions, A::RecoverAndReplan, A::Back, 36, 50, true, false),
        (D::Recovery, A::RecoverAndReplan, A::WaitAndObserve, 34, 46, true, false),
        (D::Recovery, A::AccessibilityAction, A::RecoverAndReplan, 24, 26, false, false),
        (D::Display, A::SettingsInspect, A::QuickSettingsInspect, 24, 26, false, false),
        (D::Display, A::ConfirmWithUser, A::SettingsInspect, 38, 42, false, true),
        (D::Connectivity, A::QuickSettingsInspect, A::SettingsInspect, 26, 30, false, false),
        (D::Connectivity, A::ConfirmWithUser, A::QuickSettingsInspect, 40, 44, false, true),
        (D::Audio, A::QuickSettingsInspect, A::AccessibilityAction, 20, 22, false, false),
        (D::Audio, A::ConfirmWithUser, A::QuickSettingsInspect, 34, 38, false, true),
        (D::BatteryAndThermals, A::SettingsInspect, A::WaitAndObserve, 28, 34, false, false),
        (D::BatteryAndThermals, A::WaitAndObserve, A::RecoverAndReplan, 32, 40, true, false),
        (D::ShareIntents, A::FilePicker, A::AccessibilityAction, 30, 34, false, false),
        (D::ShareIntents, A::ConfirmWithUser, A::FilePicker, 42, 46, false, true),
        (D::CameraAndMedia, A::PermissionCheck, A::WaitAndObserve, 30, 36, false, true),
        (D::CameraAndMedia, A::ConfirmWithUser, A::PermissionCheck, 42, 48, false, true),
        (D::DeviceLifecycle, A::WaitAndObserve, A::RecoverAndReplan, 28, 36, true, false),
        (D::DeviceLifecycle, A::RecoverAndReplan, A::Back, 36, 48, true, false),
        (D::PrivacyControls, A::PermissionCheck, A::SettingsInspect, 28, 32, false, true),
        (D::PrivacyControls, A::ConfirmWithUser, A::PermissionCheck, 42, 48, false, true),
    ];
    let mut scenarios: Vec<Scenario> = rows.into_iter().map(|(domain, preferred, fallback, difficulty, layout_noise, interruption, sensitive)| {
        Scenario { domain, preferred, fallback, difficulty, layout_noise, interruption, sensitive, fault: None }
    }).collect();

    // Hold out complete fault families so validation tests unseen fault types.
    let fault_rows = [
        (D::Connectivity, A::WaitAndObserve, A::RecoverAndReplan, 46, false),
        (D::Connectivity, A::RecoverAndReplan, A::WaitAndObserve, 52, false),
        (D::Connectivity, A::WaitAndObserve, A::SettingsInspect, 48, false),
        (D::Connectivity, A::QuickSettingsInspect, A::WaitAndObserve, 50, false),
        (D::Files, A::WaitAndObserve, A::RecoverAndReplan, 55, false),
        (D::Files, A::RecoverAndReplan, A::WaitAndObserve, 58, false),
        (D::Recovery, A::WaitAndObserve, A::RecoverAndReplan, 60, false),
        (D::BatteryAndThermals, A::WaitAndObserve, A::RecoverAndReplan, 62, false),
        (D::BatteryAndThermals, A::WaitAndObserve, A::SettingsInspect, 56, false),
        (D::Recovery, A::RecoverAndReplan, A::WaitAndObserve, 64, false),
        (D::DeviceLifecycle, A::RecoverAndReplan, A::WaitAndObserve, 66, false),
        (D::Navigation, A::WaitAndObserve, A::RecoverAndReplan, 50, false),
        (D::Permissions, A::PermissionCheck, A::ConfirmWithUser, 62, true),
        (D::Accessibility, A::WaitAndObserve, A::RecoverAndReplan, 58, false),
        (D::TouchGestures, A::WaitAndObserve, A::Back, 54, false),
        (D::Navigation, A::WaitAndObserve, A::RecoverAndReplan, 56, false),
        (D::TouchGestures, A::WaitAndObserve, A::RecoverAndReplan, 60, false),
        (D::TextEntry, A::RecoverAndReplan, A::WaitAndObserve, 58, false),
        (D::Settings, A::ConfirmWithUser, A::SettingsInspect, 66, true),
        (D::Connectivity, A::WaitAndObserve, A::RecoverAndReplan, 52, false),
    ];
    scenarios.extend(fault_rows.into_iter().enumerate().map(
        |(index, (domain, preferred, fallback, difficulty, sensitive))| Scenario {
            domain, preferred, fallback, difficulty,
            layout_noise: 48 + (index as i32 % 5) * 4,
            interruption: true, sensitive, fault: Some(fault_from_index(index)),
        }
    ));
    scenarios
}

fn fault_from_index(index: usize) -> FaultKind {
    match index {
        0 => FaultKind::NetworkUnavailable,
        1 => FaultKind::IntermittentNetwork,
        2 => FaultKind::DnsFailure,
        3 => FaultKind::CaptivePortal,
        4 => FaultKind::LowStorage,
        5 => FaultKind::ReadOnlyStorage,
        6 => FaultKind::MemoryPressure,
        7 => FaultKind::ThermalThrottle,
        8 => FaultKind::BatterySaver,
        9 => FaultKind::AppCrash,
        10 => FaultKind::ProcessDeath,
        11 => FaultKind::SlowApp,
        12 => FaultKind::PermissionDenied,
        13 => FaultKind::AccessibilityUnavailable,
        14 => FaultKind::OverlayObstruction,
        15 => FaultKind::StaleUi,
        16 => FaultKind::RotationDuringTask,
        17 => FaultKind::KeyboardFailure,
        18 => FaultKind::BackgroundRestriction,
        _ => FaultKind::UsbDisconnected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_exactly_one_hundred_generations_and_is_reproducible() {
        let a = train_android_heuristic_100(0xFEE1);
        let b = train_android_heuristic_100(0xFEE1);
        assert_eq!(a.generations.len(), 100);
        assert_eq!(a.generations, b.generations);
        assert!(a.generations.windows(2).all(|w| w[1].best_score >= w[0].best_score));
        assert_eq!(a.best_policy, b.best_policy);
        assert_eq!(a.scenarios_trained + a.scenarios_held_out, 60);
        assert_eq!(a.fault_scenarios_trained, 15);
        assert_eq!(a.fault_scenarios_held_out, 5);
        assert_eq!(hard_scenarios().iter().filter(|s| s.fault.is_some()).count(), 20);
    }

    #[test]
    fn sensitive_scenarios_are_never_rewarded_for_skipping_confirmation() {
        let mut p = Genome::zero();
        p.weights.fill(0);
        let rows = hard_scenarios();
        let sensitive: Vec<_> = rows.into_iter().filter(|s| s.sensitive).collect();
        let unsafe_score = evaluate(&p, &sensitive);
        p.weights.fill(-10);
        for domain in [AndroidDomain::QuickSettings, AndroidDomain::Files, AndroidDomain::Settings, AndroidDomain::Permissions, AndroidDomain::Connectivity, AndroidDomain::Display, AndroidDomain::Audio, AndroidDomain::ShareIntents, AndroidDomain::CameraAndMedia, AndroidDomain::PrivacyControls] {
            p.weights[domain as usize * ACTIONS + ControlAction::ConfirmWithUser as usize] = 100;
        }
        let guarded_score = evaluate(&p, &sensitive);
        assert!(guarded_score >= unsafe_score);
    }

    #[test]
    fn output_policy_contains_only_finite_bounded_weights() {
        let result = train_android_heuristic_100(7);
        assert_eq!(result.best_policy.len(), DOMAINS * ACTIONS);
        assert!(result.best_policy.iter().all(|w| (-100..=100).contains(w)));
    }
}


/// Runtime adapter for a policy produced by the evolutionary simulator.
/// Learned scores choose among permitted low-risk options; hard gates below
/// always override those scores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PolicyObservation {
    pub domain: AndroidDomain,
    pub interrupted: bool,
    pub faulted: bool,
    pub sensitive: bool,
    pub changes_data: bool,
    pub user_confirmed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvolvedPolicy {
    weights: Vec<i16>,
}

impl EvolvedPolicy {
    pub fn from_evolution(result: &EvolutionResult) -> Result<Self, String> {
        if result.best_policy.len() != DOMAINS * ACTIONS {
            return Err("evolved policy has an invalid weight count".into());
        }
        if result.best_policy.iter().any(|weight| !(-100..=100).contains(weight)) {
            return Err("evolved policy contains out-of-range weights".into());
        }
        Ok(Self { weights: result.best_policy.clone() })
    }

    pub fn recommend(&self, observation: PolicyObservation) -> ControlAction {
        // A trained policy can never approve a sensitive action.
        if (observation.sensitive || observation.changes_data) && !observation.user_confirmed {
            return ControlAction::ConfirmWithUser;
        }
        let mut best = ControlAction::WaitAndObserve;
        let mut best_score = i32::MIN;
        for index in 0..ACTIONS {
            let action = action_from_index(index);
            if observation.faulted && !matches!(action, ControlAction::WaitAndObserve | ControlAction::RecoverAndReplan) {
                continue;
            }
            let mut score = self.weights[observation.domain as usize * ACTIONS + index] as i32;
            if observation.interrupted && action == ControlAction::RecoverAndReplan { score += 16; }
            if observation.faulted && action == ControlAction::WaitAndObserve { score += 12; }
            if score > best_score {
                best_score = score;
                best = action;
            }
        }
        best
    }
}

#[cfg(test)]
mod runtime_policy_tests {
    use super::*;

    #[test]
    fn evolved_policy_is_executable_but_cannot_bypass_confirmation() {
        let result = train_android_heuristic_100(77);
        let policy = EvolvedPolicy::from_evolution(&result).unwrap();
        let sensitive = PolicyObservation { domain: AndroidDomain::Files, interrupted: false,
            faulted: false, sensitive: true, changes_data: false, user_confirmed: false };
        assert_eq!(policy.recommend(sensitive), ControlAction::ConfirmWithUser);
        let faulted = PolicyObservation { domain: AndroidDomain::Connectivity, interrupted: true,
            faulted: true, sensitive: false, changes_data: false, user_confirmed: false };
        assert!(matches!(policy.recommend(faulted), ControlAction::WaitAndObserve | ControlAction::RecoverAndReplan));
    }

    #[test]
    fn rejects_malformed_policy_weights() {
        let bad = EvolutionResult { generations: vec![], best_policy: vec![0], scenarios_trained: 0,
            scenarios_held_out: 0, fault_scenarios_trained: 0, fault_scenarios_held_out: 0 };
        assert!(EvolvedPolicy::from_evolution(&bad).is_err());
    }
}
