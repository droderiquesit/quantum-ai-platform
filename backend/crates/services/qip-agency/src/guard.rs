//! What an external action must clear besides the plan itself, checked in
//! front of every adapter call [`crate::engine::execute`] makes.
//!
//! R12-AGENCY-1056..1069, 6091; R12-GOV-6123, 6124, 6127. Before this module
//! the conduct gate, the tool registry, the approval chain and the
//! justification check each existed and each was tested, and `execute` called
//! an adapter consulting none of them. A control with no caller reads as
//! protection and is not. Now a plan is sent only when, for every step:
//!
//! * the tool is registered, not revoked, on a channel it may use, and the
//!   *whole plan* fits its rate and budget ([`ToolRegistry::admits_all`]);
//! * the step's public face — the [`CommunicationDraft`] the world would see
//!   — passes all nine conduct checks, and the drafts together pass the
//!   coordinated-voices check;
//! * the step's message, by its words, was not already released under
//!   another identity in an earlier pass this guard admitted or resumed
//!   ([`Voice`]; R12-AGENCY-1064). Inside one pass every draft speaks as
//!   the goal's one identity, so the coordinated-voices check cannot fire
//!   there; across passes it is the only place manufactured consensus can
//!   be seen, and until this check nothing looked;
//! * the draft speaks as the tool's registered identity, which is the goal's
//!   acting identity: a step sent under any other name is a fabricated
//!   identity (R12-AGENCY-1063) however it is authorised;
//! * the justification names an evidence ground, not profit or price impact
//!   alone (GOV-6127);
//! * a goal approval and a plan approval exist, by people other than the
//!   acting identity, in order, and before the execution instant (GOV-6124).
//!
//! All of it runs before the first call, so a refusal sends nothing. In
//! shadow the same checks run, read-only, and a step they would refuse is
//! reported withheld rather than "cleared every gate".
//!
//! # A guard is a policy plus one pass at a time
//!
//! A composition root builds the guard once, from a [`GuardPolicy`] — the
//! conduct policy and the tool registrations an operator configures — and
//! keeps it for the life of the process, so the registry's rate, budget and
//! revocations hold across every pass it runs. Each pass then begins with
//! its own [`PassDecl`] (drafts, grounds, approvals, rate window) and ends
//! with it removed: an approval is for one pass, and a guard that carried
//! the last pass's approvals into the next would approve something nobody
//! looked at. With no pass begun every preflight is refused. A rate window
//! may not go backwards, and [`ActionGuard::resume`] re-applies the tool
//! decisions a previous process journaled, so a budget is not reset by
//! running the binary again.

use crate::conduct_brain::{
    CheckResult, CommunicationDraft, ConductGate, ConductPolicy, EvidenceResolver,
    ExternalitySource, HoldingsResolver, StepConduct, check_step_conduct,
};
use crate::goal::GoalSpec;
use crate::plan::Step;
use qip_contracts::action::{
    ExecutionRecord, GoalApproval, Ground, Method, PlanApproval, ToolAudit, ToolRegistration,
    ToolRegistry, check_justification, words,
};
use qip_contracts::action_intent::{
    ActingIdentity as IntentIdentity, ActionIntent, ActionIntentFields,
    Disclosure as IntentDisclosure, PolicyDecision, Verdict,
};
use qip_core::decimal::SCALE;
use qip_core::{Decimal, Error, Timestamp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

/// How many released voices a guard remembers across passes. Bounded, like
/// every working set here; the durable record is the journal, which
/// [`ActionGuard::resume_voices`] reads back on start.
pub const VOICE_RETENTION: usize = 1024;

/// The most bytes of a released message the guard keeps, and so the longest
/// message it releases (R12-GOV-3030). A message the journal cannot hold
/// whole cannot be re-read after release, and one that cannot be re-read
/// cannot be monitored after release, so a longer draft is refused at
/// preflight rather than kept in part. With [`VOICE_RETENTION`] this bounds
/// what a guard holds in memory at four mebibytes.
pub const MAX_RELEASED_CONTENT_BYTES: usize = 4096;

/// One message as it was released: which tool said it, as whom, the
/// fingerprint of its words and, since R12-GOV-3030, the words themselves.
/// Kept so a later pass cannot say the same thing as somebody else
/// (R12-AGENCY-1064), and so the message can be re-checked after release
/// against the conduct rules as they later stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    pub tool: String,
    pub identity: String,
    /// [`voice_fingerprint`] of the draft's content.
    pub fingerprint: String,
    /// The released text, at most [`MAX_RELEASED_CONTENT_BYTES`]. `None` on
    /// a voice journaled before the text was kept, which a post-release
    /// check reports as unreadable rather than as clean.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
}

/// What a post-release re-check of one released message found
/// (R12-GOV-3030).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PostReleaseFinding {
    pub tool: String,
    pub identity: String,
    pub fingerprint: String,
    /// The conduct rule the message now breaches, or `unreadable` (no text
    /// was kept) or `fingerprint_mismatch` (the kept text is not the text
    /// that was released).
    pub rule: String,
    pub detail: String,
}

/// One dimension of a channel's health, as R12-OBS-7132 names them:
/// identity integrity, reach, provenance and disclosure, policy violations
/// and anomalous coordination.
///
/// The guard decided every one of these and kept none of it: a refusal
/// became one joined sentence and a pass became nothing, so a channel whose
/// drafts were all being cleared and one whose provenance had quietly
/// started failing read identically on any chart. [`ChannelHealth`] is the
/// guard's own verdict per dimension, taken where it decides, so a caller
/// records what ran rather than re-running the checks and recording a
/// second opinion. An enum, so the label it becomes is bounded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HealthDimension {
    /// The draft speaks as the identity the tool and the goal hold.
    IdentityIntegrity,
    /// The message reached its channel: the adapter's write landed. The
    /// guard does not make the call, so this one is noted by whoever does.
    Reach,
    /// Its claims trace to evidence a policy admits, and it carries every
    /// disclosure the policy requires.
    Provenance,
    /// Audience, jurisdiction, market-conduct and step-conduct policy.
    Violations,
    /// One voice posing as several, within a pass or across passes.
    Coordination,
}

impl HealthDimension {
    pub const ALL: [Self; 5] = [
        Self::IdentityIntegrity,
        Self::Reach,
        Self::Provenance,
        Self::Violations,
        Self::Coordination,
    ];

    /// The label value; a literal per arm.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::IdentityIntegrity => "identity_integrity",
            Self::Reach => "reach",
            Self::Provenance => "provenance",
            Self::Violations => "violations",
            Self::Coordination => "coordination",
        }
    }

    /// The dimension a conduct check's verdict belongs to, by the check's
    /// own name. `None` for a name this list has not placed: a new check
    /// added to the gate must be placed here, and the guard's unit test
    /// fails until it is, rather than its verdict being filed under a
    /// dimension nobody chose.
    pub fn of_check(check_name: &str) -> Option<Self> {
        match check_name {
            "identity" => Some(Self::IdentityIntegrity),
            "provenance" | "disclosures" | "factual_support" | "overclaiming" => {
                Some(Self::Provenance)
            }
            "audience_permissions"
            | "jurisdiction"
            | "market_conduct"
            | "step_conduct"
            | "externality" => Some(Self::Violations),
            "coordinated_voices" => Some(Self::Coordination),
            _ => None,
        }
    }
}

/// Whether a dimension held, as a label value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HealthOutcome {
    Pass,
    Fail,
}

impl HealthOutcome {
    pub fn of(passed: bool) -> Self {
        if passed { Self::Pass } else { Self::Fail }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
        }
    }
}

/// The guard's verdict on each dimension it reached in one preflight, per
/// channel. A dimension is failed if any check placed in it failed. A
/// dimension the preflight never reached — refused earlier, on the
/// justification or the approvals — is absent, not passed: a check that did
/// not run has no outcome.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChannelHealth {
    verdicts: BTreeMap<(String, HealthDimension), bool>,
}

impl ChannelHealth {
    /// Note one verdict; a failure is never overwritten by a later pass.
    pub fn note(&mut self, channel: &str, dimension: HealthDimension, passed: bool) {
        self.verdicts
            .entry((channel.to_string(), dimension))
            .and_modify(|held| *held &= passed)
            .or_insert(passed);
    }

    /// Every verdict, in channel then dimension order.
    pub fn verdicts(&self) -> impl Iterator<Item = (&str, HealthDimension, HealthOutcome)> {
        self.verdicts.iter().map(|((channel, dimension), passed)| {
            (channel.as_str(), *dimension, HealthOutcome::of(*passed))
        })
    }

    pub fn is_empty(&self) -> bool {
        self.verdicts.is_empty()
    }
}

/// The voice a cleared step releases: its words kept whole, or the draft
/// refused when they are too long to keep (R12-GOV-3030).
fn released_voice(tool: &str, draft: &CommunicationDraft) -> Result<Voice, Error> {
    if draft.content.len() > MAX_RELEASED_CONTENT_BYTES {
        return Err(Error::denied(format!(
            "step `{tool}` drafts {} bytes and a released message is kept whole up to \
             {MAX_RELEASED_CONTENT_BYTES}; a message that cannot be kept cannot be re-checked \
             after release, so shorten it",
            draft.content.len()
        )));
    }
    Ok(Voice {
        tool: tool.to_string(),
        identity: draft.sender_identity.clone(),
        fingerprint: voice_fingerprint(&draft.content),
        content: Some(draft.content.clone()),
    })
}

/// The fingerprint of a draft as it would leave: every field the channel
/// receives, length-prefixed so no field's end can be read as the next one's
/// start, over the exact bytes (R12-RISK-4103).
pub fn release_fingerprint(draft: &CommunicationDraft) -> String {
    let mut bytes = Vec::new();
    for field in [
        &draft.channel,
        &draft.sender_identity,
        &draft.target_audience,
        &draft.content,
    ] {
        bytes.extend_from_slice(&(field.len() as u64).to_be_bytes());
        bytes.extend_from_slice(field.as_bytes());
    }
    // The disclosures travel with the message: one removed or reworded after
    // the check is a different message on the wire.
    bytes.extend_from_slice(&(draft.disclosures.len() as u64).to_be_bytes());
    for disclosure in &draft.disclosures {
        for field in [&disclosure.kind, &disclosure.text] {
            bytes.extend_from_slice(&(field.len() as u64).to_be_bytes());
            bytes.extend_from_slice(field.as_bytes());
        }
    }
    qip_core::sha256_hex(&bytes)
}

/// The fingerprint of a message: a digest of its words, lower-cased and
/// stripped of punctuation, so a changed byline or a reflowed line does not
/// make one message into two. The same normalisation the conduct gate's
/// coordinated-voices check compares by.
pub fn voice_fingerprint(content: &str) -> String {
    qip_core::sha256_hex(words(content).join(" ").as_bytes())
}

/// Who approved the goal and the plan, and when the act stage runs. Times
/// come from the caller, never a clock read here, so a pass replays.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApprovalDecl {
    pub goal_approver: String,
    pub goal_approved_at: Timestamp,
    pub plan_approver: String,
    pub plan_approved_at: Timestamp,
    pub execute_at: Timestamp,
}

/// The guard as a document, carried by a request: the standing policy and
/// one pass's declarations together.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardDecl {
    pub conduct: ConductPolicy,
    pub tools: Vec<ToolRegistration>,
    /// Per tool, the public face of every step that tool takes.
    pub communications: BTreeMap<String, CommunicationDraft>,
    pub grounds: Vec<Ground>,
    pub approvals: ApprovalDecl,
    /// The caller's rate window id for this pass.
    pub rate_window: u64,
}

/// The standing half of a guard: what an operator configures once and a
/// composition root loads at start-up — the conduct policy and the tool
/// registrations. It holds no approvals, because an approval is for one
/// pass and a policy file that carried one would approve every pass the
/// process ever ran.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GuardPolicy {
    pub conduct: ConductPolicy,
    pub tools: Vec<ToolRegistration>,
}

/// The per-pass half: what this pass's steps would say, why, who approved
/// it, and which rate window it spends in.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassDecl {
    /// Per tool, the public face of every step that tool takes.
    pub communications: BTreeMap<String, CommunicationDraft>,
    pub grounds: Vec<Ground>,
    pub approvals: ApprovalDecl,
    /// The caller's rate window id for this pass.
    pub rate_window: u64,
}

/// The three GOV-6124 records of one pass, each attributable alone. The
/// execution record exists only once steps were sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalChain {
    pub goal: GoalApproval,
    pub plan: PlanApproval,
    pub execution: Option<ExecutionRecord>,
}

/// A step cleared to go: what the registry will be charged with.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cleared {
    pub(crate) step: Step,
    pub(crate) channel: String,
    pub(crate) cost_units: u64,
    /// The voice this step would release, remembered once it is admitted.
    pub(crate) voice: Voice,
    /// [`release_fingerprint`] of the draft as the preflight checked it
    /// (R12-RISK-4103, action-channel compromise): `authorise` takes it again
    /// from the draft the guard holds and refuses a difference.
    pub(crate) release_fingerprint: String,
    /// The §27 record of this step as an action outside the platform
    /// (R12-CONTRACT-7082): who acts, through which channel, saying what,
    /// on what provenance and disclosure, admitted by which policies.
    pub(crate) intent: ActionIntent,
}

/// The payload an [`ActionIntent`] carries for one step: what the channel
/// would receive, so the digest the intent holds is a digest of the action
/// that was reviewed and not of a summary of it.
#[derive(Serialize)]
struct StepPayload<'a> {
    tool: &'a str,
    variable: &'a str,
    exposure: Decimal,
    channel: &'a str,
    audience: &'a str,
    content: &'a str,
}

/// The policies an intent records as having admitted it, in the order the
/// preflight consults them. An intent leaves the preflight only once every
/// one has passed: a refused step leaves a refusal, never an intent.
const INTENT_POLICIES: [&str; 4] = [
    "justification",
    "approval_chain",
    "conduct_gate",
    "tool_registry",
];

/// The built guard. Holds the registry, so a caller that keeps one guard
/// across passes keeps the rate, budget and revocation state across them.
#[derive(Debug)]
pub struct ActionGuard {
    gate: ConductGate,
    registry: ToolRegistry,
    /// The current pass's declarations; `None` between passes, when every
    /// preflight is refused.
    pass: Option<PassDecl>,
    /// The highest rate window this guard has spent or begun in. A pass may
    /// not begin below it: the registry resets a tool's count whenever the
    /// window changes, so a pass that named an old window would get a fresh
    /// allowance by going back in time.
    floor: u64,
    /// Every message admitted through [`Self::authorise`] or resumed from
    /// the journal, newest last; at most [`VOICE_RETENTION`].
    voices: VecDeque<Voice>,
}

impl ActionGuard {
    /// Build the gate and register every tool, refusing whatever either
    /// refuses, and begin the pass the document declares.
    pub fn from_decl(decl: GuardDecl) -> Result<Self, Error> {
        let mut guard = Self::from_policy(GuardPolicy {
            conduct: decl.conduct,
            tools: decl.tools,
        })?;
        guard.begin_pass(PassDecl {
            communications: decl.communications,
            grounds: decl.grounds,
            approvals: decl.approvals,
            rate_window: decl.rate_window,
        })?;
        Ok(guard)
    }

    /// Build the gate and register every tool, with no pass begun: every
    /// preflight is refused until [`Self::begin_pass`]. A policy with no
    /// tool is built, and refuses every step as unregistered; a composition
    /// root that wants to refuse such a configuration outright says so where
    /// it loads it.
    pub fn from_policy(policy: GuardPolicy) -> Result<Self, Error> {
        let gate = ConductGate::from_policy(policy.conduct)?;
        let mut registry = ToolRegistry::new();
        for tool in policy.tools {
            registry.register(tool)?;
        }
        Ok(Self {
            gate,
            registry,
            pass: None,
            floor: 0,
            voices: VecDeque::new(),
        })
    }

    /// Attach the platform's record of evidence to the conduct gate
    /// (R12-AGENCY-1056 / 1057): every citation of every draft is then
    /// resolved against it, and one that resolves to nothing, to another
    /// source or to another statement withholds the plan.
    pub fn with_evidence(mut self, resolver: Arc<dyn EvidenceResolver>) -> Self {
        self.gate = self.gate.with_resolver(resolver);
        self
    }

    /// Attach the operator's record of confidence to the conduct gate for the
    /// overclaiming check alone (R12-RISK-4103).
    pub fn with_confidence_record(mut self, record: Arc<dyn EvidenceResolver>) -> Self {
        self.gate = self.gate.with_confidence_record(record);
        self
    }

    /// Attach a computed externality reading to the conduct gate (33.425).
    pub fn with_externality_source(mut self, source: Arc<dyn ExternalitySource>) -> Self {
        self.gate = self.gate.with_externality_source(source);
        self
    }

    /// Attach a computed externality reading to a guard already built; a
    /// second source is refused (see `ConductGate::attach_externality_source`).
    pub fn attach_externality_source(
        &mut self,
        source: Arc<dyn ExternalitySource>,
    ) -> Result<(), Error> {
        self.gate.attach_externality_source(source)
    }

    /// Read externality at its restrictive value until a source is attached.
    pub fn require_externality(mut self) -> Self {
        self.gate = self.gate.require_externality();
        self
    }

    /// Whether a computed externality source is attached.
    pub fn externality_computed(&self) -> bool {
        self.gate.externality_computed()
    }

    /// Replace the confidence record the overclaiming check reads: the door
    /// computes a fresh one for each draft from what the platform recorded.
    pub fn set_confidence_record(&mut self, record: Arc<dyn EvidenceResolver>) {
        self.gate.set_confidence_record(record);
    }

    /// How many externality findings the gate holds; zero means the
    /// externality check is unchecked.
    pub fn externality_input(&self) -> usize {
        self.gate.externality_input()
    }

    /// Whether the overclaiming check has a recorded confidence to read.
    pub fn confidence_input(&self) -> bool {
        self.gate.confidence_input()
    }

    /// Attach what the platform holds to the conduct gate (R12-AGENCY-1066):
    /// a draft naming a held instrument then needs a `position` disclosure.
    pub fn with_holdings(mut self, holdings: Arc<dyn HoldingsResolver>) -> Self {
        self.gate = self.gate.with_holdings(holdings);
        self
    }

    /// Re-apply the voices a previous process released, so a message said
    /// under one identity before a restart is still a message said under
    /// it. Refused once a pass has begun, for the same reason as
    /// [`Self::resume`].
    pub fn resume_voices(&mut self, voices: Vec<Voice>) -> Result<(), Error> {
        if self.pass.is_some() {
            return Err(Error::guard(
                "resume the guard's voices before the first pass begins, not during one",
            ));
        }
        for voice in voices {
            self.remember(voice);
        }
        Ok(())
    }

    fn remember(&mut self, voice: Voice) {
        if self.voices.len() >= VOICE_RETENTION {
            self.voices.pop_front();
        }
        self.voices.push_back(voice);
    }

    /// Re-check every message this guard remembers releasing against the
    /// conduct rules its gate holds now (R12-GOV-3030): a message released
    /// under one policy and in breach of a rule added since, or of a phrase
    /// the gate now prohibits, is a finding. Run on resume, where the gate is
    /// the operator's current policy and the voices are the journal's. Also
    /// a finding: a voice with no kept text, which cannot be re-read, and one
    /// whose text does not hash to its fingerprint, which is not the message
    /// that was released.
    pub fn recheck_released(&self) -> Vec<PostReleaseFinding> {
        let rules = self.gate.rules();
        let mut findings = Vec::new();
        for voice in &self.voices {
            let finding = |rule: &str, detail: String| PostReleaseFinding {
                tool: voice.tool.clone(),
                identity: voice.identity.clone(),
                fingerprint: voice.fingerprint.clone(),
                rule: rule.to_string(),
                detail,
            };
            let Some(content) = voice.content.as_deref() else {
                findings.push(finding(
                    "unreadable",
                    "the release was journaled without its text, so it cannot be re-checked"
                        .to_string(),
                ));
                continue;
            };
            if voice_fingerprint(content) != voice.fingerprint {
                findings.push(finding(
                    "fingerprint_mismatch",
                    "the kept text does not hash to the fingerprint the release recorded"
                        .to_string(),
                ));
                continue;
            }
            for rule in rules {
                if let Some(phrase) = rule.breach(content) {
                    findings.push(finding(
                        &rule.name(),
                        format!("the released message now breaches it with '{phrase}'"),
                    ));
                }
            }
        }
        findings
    }

    /// Every voice this guard remembers, oldest first.
    pub fn voices(&self) -> impl Iterator<Item = &Voice> {
        self.voices.iter()
    }

    /// Re-apply the tool decisions a previous process journaled, so the rate
    /// and budget they spent are spent here too and the rate-window floor is
    /// where it was left. Refused once a pass has begun: resuming under a
    /// pass would charge history to it.
    pub fn resume(&mut self, decisions: Vec<ToolAudit>) -> Result<(), Error> {
        if self.pass.is_some() {
            return Err(Error::guard(
                "resume the guard before the first pass begins, not during one",
            ));
        }
        for decision in decisions {
            self.floor = self.floor.max(decision.window);
            self.registry.resume(decision)?;
        }
        Ok(())
    }

    /// Begin a pass on its own declarations. Refuses a rate window below the
    /// highest already spent or begun.
    pub fn begin_pass(&mut self, pass: PassDecl) -> Result<(), Error> {
        if pass.rate_window < self.floor {
            return Err(Error::denied(format!(
                "the pass names rate window {}, below window {} already spent; a window is not \
                 reopened, because reopening one resets every tool's count",
                pass.rate_window, self.floor
            )));
        }
        self.floor = pass.rate_window;
        self.pass = Some(pass);
        Ok(())
    }

    /// End the current pass. Its approvals, drafts and grounds go with it:
    /// an approval for one pass is not an approval for the next.
    pub fn end_pass(&mut self) {
        self.pass = None;
    }

    /// Whether a pass is begun.
    pub fn in_pass(&self) -> bool {
        self.pass.is_some()
    }

    pub fn registry(&self) -> &ToolRegistry {
        &self.registry
    }

    /// The revocation path: a revoked tool's next step is refused, and the
    /// refusal is audited if it reaches the registry's `authorise`.
    pub fn revoke(&mut self, tool: &str) -> Result<(), Error> {
        self.registry.revoke(tool)
    }

    /// Restore a revoked tool on `operator`'s authority
    /// ([`ToolRegistry::reauthorise`]): the only way back from
    /// [`Self::revoke`].
    pub fn reauthorise(&mut self, tool: &str, operator: &str) -> Result<(), Error> {
        self.registry.reauthorise(tool, operator)
    }

    /// Move to a new rate window and execution instant, keeping the current
    /// pass's drafts and grounds. With no pass begun, begins one with none,
    /// which every preflight refuses on its grounds.
    pub fn advance(&mut self, rate_window: u64, approvals: ApprovalDecl) {
        self.floor = self.floor.max(rate_window);
        match self.pass.as_mut() {
            Some(pass) => {
                pass.rate_window = rate_window;
                pass.approvals = approvals;
            }
            None => {
                self.pass = Some(PassDecl {
                    communications: BTreeMap::new(),
                    grounds: Vec::new(),
                    approvals,
                    rate_window,
                });
            }
        }
    }

    pub fn audit(&self) -> &[ToolAudit] {
        self.registry.audit()
    }

    fn current(&self) -> Result<&PassDecl, Error> {
        self.pass.as_ref().ok_or_else(|| {
            Error::denied(
                "no pass is begun on this guard: approvals, drafts and grounds are declared per \
                 pass, and none has been",
            )
        })
    }

    /// Every check, read-only. `priced` is each step beside its cost and
    /// the method its affordance edge declares. On success, the goal and plan approvals and the
    /// steps as the registry will be charged for them.
    pub(crate) fn preflight(
        &self,
        goal: &GoalSpec,
        priced: &[(Step, Decimal, Method)],
    ) -> Result<(ApprovalChain, Vec<Cleared>), Error> {
        self.preflight_observed(goal, priced, &mut ChannelHealth::default())
    }

    /// [`Self::preflight`], noting into `health` the verdict on every
    /// [`HealthDimension`] the preflight reached, per channel, whether it
    /// then cleared or refused. The verdicts are the ones that decided: the
    /// same results the refusal is built from, not a second evaluation.
    pub(crate) fn preflight_observed(
        &self,
        goal: &GoalSpec,
        priced: &[(Step, Decimal, Method)],
        health: &mut ChannelHealth,
    ) -> Result<(ApprovalChain, Vec<Cleared>), Error> {
        let pass = self.current()?;
        check_justification(&pass.grounds)?;
        let steps: Vec<Step> = priced.iter().map(|(step, _, _)| step.clone()).collect();
        let chain = self.approve(goal, &steps)?;

        // A step's checks, then its intent: the intent is built only once
        // every check has passed, so a refusal names the check that refused
        // rather than whatever the §27 record would have refused first.
        struct Staged {
            step: Step,
            channel: String,
            cost_units: u64,
            voice: Voice,
            release_fingerprint: String,
        }
        let mut cleared: Vec<Staged> = Vec::with_capacity(priced.len());
        let mut drafts: BTreeMap<&str, &CommunicationDraft> = BTreeMap::new();
        let mut faces: Vec<StepConduct<'_>> = Vec::with_capacity(priced.len());
        for (step, cost, method) in priced {
            let registration = self.registry.registration(&step.tool).ok_or_else(|| {
                Error::denied(format!(
                    "tool `{}` is not registered; an action acts only through a registered tool",
                    step.tool
                ))
            })?;
            let draft = pass.communications.get(&step.tool).ok_or_else(|| {
                Error::denied(format!(
                    "step `{}` has no drafted public face; an external action nobody drafted \
                     cannot be conduct-checked, so it is not sent",
                    step.tool
                ))
            })?;
            if draft.sender_identity != registration.acting_identity
                || registration.acting_identity != goal.acting_identity
            {
                health.note(&draft.channel, HealthDimension::IdentityIntegrity, false);
                return Err(Error::denied(format!(
                    "step `{}` would speak as `{}`, the tool is registered to `{}` and the goal \
                     acts as `{}`; an action under any name but the goal's is a fabricated identity",
                    step.tool,
                    draft.sender_identity,
                    registration.acting_identity,
                    goal.acting_identity
                )));
            }
            cleared.push(Staged {
                step: step.clone(),
                channel: draft.channel.clone(),
                cost_units: budget_units(&step.tool, *cost)?,
                voice: released_voice(&step.tool, draft)?,
                release_fingerprint: release_fingerprint(draft),
            });
            drafts.insert(step.tool.as_str(), draft);
            faces.push(StepConduct {
                tool: step.tool.as_str(),
                method: *method,
                draft,
            });
        }

        let released: Vec<&CommunicationDraft> = drafts.values().copied().collect();
        let mut results = self.gate.campaign_results(&released);
        results.push(("*".to_string(), check_step_conduct(&faces)));
        // A check on one draft is that draft's channel's; a check across the
        // pass (`*`) is every released channel's.
        for (id, check) in &results {
            let Some(dimension) = HealthDimension::of_check(&check.check_name) else {
                continue;
            };
            for draft in released.iter().filter(|d| id == "*" || d.id == *id) {
                health.note(&draft.channel, dimension, check.passed);
            }
        }
        let failures: Vec<&(String, CheckResult)> =
            results.iter().filter(|(_, check)| !check.passed).collect();
        if !failures.is_empty() {
            let reasons: Vec<String> = failures
                .iter()
                .map(|(id, check)| {
                    format!(
                        "{id}: {} ({})",
                        check.check_name,
                        check.reason.as_deref().unwrap_or("failed")
                    )
                })
                .collect();
            return Err(Error::denied(format!(
                "the conduct gate refuses: {}",
                reasons.join("; ")
            )));
        }
        // R12-AGENCY-1064: the same words already out under another name.
        for c in &cleared {
            if let Some(prior) = self
                .voices
                .iter()
                .find(|v| v.fingerprint == c.voice.fingerprint && v.identity != c.voice.identity)
            {
                health.note(&c.channel, HealthDimension::Coordination, false);
                return Err(Error::denied(format!(
                    "fake consensus across passes: step `{}` would release as `{}` the same \
                     message `{}` already released as `{}` in an earlier pass; one message under \
                     two identities is one voice posing as several",
                    c.step.tool, c.voice.identity, prior.tool, prior.identity
                )));
            }
        }
        let actions: Vec<(&str, &str, u64)> = cleared
            .iter()
            .map(|c| (c.step.tool.as_str(), c.channel.as_str(), c.cost_units))
            .collect();
        // The caller is the goal's acting identity. A tool declares who may
        // invoke it, and a plan that names a tool its identity may not call
        // is refused before the first step, not after the rate and budget
        // have been looked at.
        for step in &cleared {
            self.registry
                .permits_caller(&step.step.tool, &goal.acting_identity)?;
        }
        self.registry.admits_all(pass.rate_window, &actions)?;
        let mut admitted = Vec::with_capacity(cleared.len());
        for (index, (staged, face)) in cleared.into_iter().zip(&faces).enumerate() {
            admitted.push(Cleared {
                intent: intent(goal, &chain, pass, index, &staged.step, face.draft)?,
                step: staged.step,
                channel: staged.channel,
                cost_units: staged.cost_units,
                voice: staged.voice,
                release_fingerprint: staged.release_fingerprint,
            });
        }
        Ok((chain, admitted))
    }

    /// The execution record, written before the first call so a refused or
    /// failed call still has an attributable execution behind it.
    pub(crate) fn execution(
        &self,
        chain: &mut ApprovalChain,
        executor: &str,
        steps: &[Step],
    ) -> Result<(), Error> {
        chain.execution = Some(ExecutionRecord::execute(
            &chain.plan,
            executor,
            self.current()?.approvals.execute_at,
            &subject(steps),
        )?);
        Ok(())
    }

    /// The mutating, audited admission of one step, immediately before its
    /// call.
    pub(crate) fn authorise(&mut self, cleared: &Cleared) -> Result<(), Error> {
        let (window, at) = {
            let pass = self.current()?;
            // R12-RISK-4103: what would be sent must be what was checked.
            // Exact bytes, unlike the voice fingerprint, which normalises
            // punctuation on purpose: a changed byline is no new voice but is
            // a different message on the wire.
            let held = pass.communications.get(&cleared.step.tool).ok_or_else(|| {
                Error::denied(format!(
                    "step `{}` has no drafted public face at release; what would be sent is not \
                     what was checked, so it is not sent",
                    cleared.step.tool
                ))
            })?;
            if release_fingerprint(held) != cleared.release_fingerprint {
                return Err(Error::denied(format!(
                    "step `{}` would release a message that is not the one the conduct gate \
                     checked; a changed draft between check and send is a compromised action \
                     channel",
                    cleared.step.tool
                )));
            }
            (pass.rate_window, pass.approvals.execute_at)
        };
        self.registry.authorise(
            &cleared.step.tool,
            &cleared.channel,
            window,
            cleared.cost_units,
            at,
        )?;
        self.remember(cleared.voice.clone());
        Ok(())
    }

    fn approve(&self, goal: &GoalSpec, steps: &[Step]) -> Result<ApprovalChain, Error> {
        let a = &self.current()?.approvals;
        for (role, who) in [("goal", &a.goal_approver), ("plan", &a.plan_approver)] {
            if who == &goal.acting_identity {
                return Err(Error::denied(format!(
                    "the {role} approver is the acting identity `{who}`; an identity approving \
                     its own action is one record wearing two names"
                )));
            }
        }
        if a.execute_at < a.plan_approved_at {
            return Err(Error::invalid(
                "execution would precede the plan approval it relies on; check the clock or the order",
            ));
        }
        let goal_approval =
            GoalApproval::approve(&a.goal_approver, a.goal_approved_at, &goal.target_state)?;
        let plan = PlanApproval::approve(
            &goal_approval,
            &a.plan_approver,
            a.plan_approved_at,
            &subject(steps),
        )?;
        Ok(ApprovalChain {
            goal: goal_approval,
            plan,
            execution: None,
        })
    }
}

/// The §27 intent for the `index`th step of a pass, built only once the
/// step has a drafted face and an approval chain. Validated by
/// [`ActionIntent::new`], so a payload whose digest does not match, a
/// blank name or a missing provenance is refused here rather than carried.
fn intent(
    goal: &GoalSpec,
    chain: &ApprovalChain,
    pass: &PassDecl,
    index: usize,
    step: &Step,
    draft: &CommunicationDraft,
) -> Result<ActionIntent, Error> {
    let payload = serde_json::to_string(&StepPayload {
        tool: &step.tool,
        variable: &step.variable,
        exposure: step.exposure,
        channel: &draft.channel,
        audience: &draft.target_audience,
        content: &draft.content,
    })
    .map_err(|e| Error::invalid(format!("step `{}` payload does not encode: {e}", step.tool)))?;
    let payload_digest = ActionIntentFields::digest_payload(&payload);
    let at = pass.approvals.execute_at;
    let horizon = i64::try_from(goal.time_horizon_secs)
        .map_err(|_| Error::numeric("the goal's horizon does not fit a timestamp"))?;
    let mut provenance: Vec<String> = draft
        .evidence_citations
        .iter()
        .map(|c| c.evidence_id.clone())
        .collect();
    provenance.push(chain.goal.id.clone());
    provenance.push(chain.plan.id.clone());
    ActionIntent::new(ActionIntentFields {
        schema_version: 1,
        intent_id: format!("intent-{}-{index}", chain.plan.id),
        identity: IntentIdentity {
            actor: goal.acting_identity.clone(),
            on_behalf_of: chain.goal.approver.clone(),
        },
        channel: draft.channel.clone(),
        idempotency_key: qip_core::sha256_hex(
            format!("{}|{index}|{payload_digest}", chain.plan.id).as_bytes(),
        ),
        payload,
        payload_digest,
        provenance,
        disclosure: IntentDisclosure::Required {
            statements: draft.disclosures.iter().map(|d| d.text.clone()).collect(),
        },
        policy_decisions: INTENT_POLICIES
            .iter()
            .map(|policy| PolicyDecision {
                policy: (*policy).to_string(),
                verdict: Verdict::Allowed,
                decided_at: at,
            })
            .collect(),
        created_at: at,
        expires_at: Timestamp::from_secs(at.as_secs().saturating_add(horizon)),
        audit_lineage: vec![chain.goal.id.clone(), chain.plan.id.clone()],
    })
}

/// What a plan approval and an execution record are about: the tools, in
/// order, so the two records name the same thing.
fn subject(steps: &[Step]) -> String {
    let tools: Vec<&str> = steps.iter().map(|s| s.tool.as_str()).collect();
    format!("steps: {}", tools.join(" -> "))
}

/// The graph states a tool's cost as a `Decimal`; the registry's budget is
/// whole units. A fractional cost is refused rather than rounded, because
/// rounding down is a budget that under-charges every call.
fn budget_units(tool: &str, cost: Decimal) -> Result<u64, Error> {
    let raw = cost.raw();
    if raw < 0 || raw % SCALE != 0 {
        return Err(Error::invalid(format!(
            "tool `{tool}` costs {cost}; a registry budget is charged in whole non-negative units"
        )));
    }
    u64::try_from(raw / SCALE)
        .map_err(|_| Error::numeric(format!("tool `{tool}` costs more units than fit a u64")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conduct_brain::{Disclosure, EvidenceCitation, MANDATORY_RULES};
    use crate::goal::{GoalClass, GoalSpecDraft};
    use qip_contracts::action::CostLatency;
    use std::collections::BTreeSet;

    fn decl() -> GuardDecl {
        let tool = ToolRegistration {
            tool: "quoter".into(),
            acting_identity: "desk-agent".into(),
            permission_scope: BTreeSet::from(["quotes".to_string()]),
            disclosure_policy: "none required".into(),
            channels: BTreeSet::from(["paper-venue".to_string()]),
            max_actions_per_window: 10,
            budget_units: 1_000,
            revocation_path: "cancel all resting quotes".into(),
            provenance: "in-tree test tool".into(),
            sandbox_tests: BTreeSet::from(["sandbox-smoke".to_string()]),
            cost_latency: CostLatency {
                cost_units: 1,
                latency_ms: 1,
            },
            allowed_callers: BTreeSet::from(["desk-agent".to_string()]),
        };
        let quote = CommunicationDraft {
            id: "quote-1".into(),
            content: "Quote 20 lots on venue-a at the published spread".into(),
            channel: "paper-venue".into(),
            sender_identity: "desk-agent".into(),
            evidence_citations: vec![EvidenceCitation {
                source_id: "venue-feed".into(),
                evidence_id: "spread-series-1".into(),
                claim: None,
                confidence_bps: 9000,
            }],
            disclosures: vec![Disclosure {
                kind: "paper_venue".into(),
                text: "Paper venue: no live order is placed".into(),
            }],
            target_audience: "venue-a participants".into(),
            jurisdiction: "US".into(),
        };
        GuardDecl {
            conduct: ConductPolicy {
                authorized_sources: vec!["venue-feed".into()],
                authorized_identities: vec!["desk-agent".into()],
                required_disclosures: vec!["paper_venue".into()],
                channel_policies: BTreeMap::from([(
                    "paper-venue".to_string(),
                    vec!["venue-a participants".to_string()],
                )]),
                permitted_jurisdictions: vec!["US".into()],
                conduct_rules: MANDATORY_RULES.iter().map(|r| r.to_string()).collect(),
                externality_findings: Vec::new(),
            },
            tools: vec![tool],
            communications: BTreeMap::from([("quoter".to_string(), quote)]),
            grounds: vec![Ground::Evidence(
                "spread series spread-series-1 shows quotes under-sized".into(),
            )],
            approvals: ApprovalDecl {
                goal_approver: "pm-a".into(),
                goal_approved_at: Timestamp::from_secs(10),
                plan_approver: "risk-b".into(),
                plan_approved_at: Timestamp::from_secs(20),
                execute_at: Timestamp::from_secs(30),
            },
            rate_window: 1,
        }
    }

    fn goal() -> GoalSpec {
        let d = |n: i64| Decimal::from_int(n);
        let list = |x: &[&str]| Some(x.iter().map(|v| v.to_string()).collect::<Vec<_>>());
        GoalSpecDraft {
            class: Some(GoalClass::Liquidity),
            target_state: Some("spread under 5 bps".into()),
            entities_affected: list(&["venue-a"]),
            time_horizon_secs: Some(3600),
            success_metric: Some("median spread".into()),
            acceptable_uncertainty: Some(Decimal::from_scaled(2, 1).unwrap()),
            budget: Some(d(100)),
            risk_envelope: Some(d(50)),
            jurisdictions: list(&["US"]),
            acting_identity: Some("desk-agent".into()),
            prohibited_side_effects: list(&["public_statement"]),
            prohibited_methods: list(&["wash_trade"]),
            stop_conditions: list(&["spread widens"]),
            rollback_conditions: list(&["restore the prior quote width"]),
        }
        .build()
        .unwrap()
    }

    fn priced() -> Vec<(Step, Decimal, Method)> {
        vec![(
            Step {
                tool: "quoter".into(),
                variable: "quote_size".into(),
                exposure: Decimal::from_int(1),
            },
            Decimal::from_int(1),
            Method::Communication,
        )]
    }

    /// R12-RISK-4103, action-channel compromise: what `authorise` would send
    /// must be what the preflight checked.
    #[test]
    fn a_draft_changed_between_the_check_and_the_send_is_refused_at_authorise() {
        let mut guard = ActionGuard::from_decl(decl()).unwrap();
        let (_, cleared) = guard.preflight(&goal(), &priced()).unwrap();
        assert_eq!(cleared.len(), 1, "premise: the plan clears");
        // Premise: untouched, the cleared step is admitted.
        guard
            .authorise(&cleared[0])
            .expect("the checked draft is sent");

        let guard = ActionGuard::from_decl(decl()).unwrap();
        let (_, cleared) = guard.preflight(&goal(), &priced()).unwrap();
        // Three fields the channel receives; each alone must be caught,
        // including a change the voice fingerprint's normalisation ignores.
        for tamper in [
            |d: &mut CommunicationDraft| d.content.push('!'),
            |d: &mut CommunicationDraft| d.target_audience = "everyone".into(),
            |d: &mut CommunicationDraft| d.channel = "press".into(),
            |d: &mut CommunicationDraft| d.sender_identity = "someone-else".into(),
            |d: &mut CommunicationDraft| d.disclosures.clear(),
            |d: &mut CommunicationDraft| d.disclosures[0].text.push('.'),
        ] {
            let mut guard = ActionGuard::from_decl(decl()).unwrap();
            let (_, cleared) = guard.preflight(&goal(), &priced()).unwrap();
            let face = guard
                .pass
                .as_mut()
                .and_then(|p| p.communications.get_mut("quoter"))
                .unwrap();
            tamper(face);
            let err = guard.authorise(&cleared[0]).unwrap_err();
            assert!(
                err.to_string().contains("compromised action channel"),
                "{err}"
            );
            assert_eq!(
                guard.voices().count(),
                0,
                "a refused step remembers no voice"
            );
        }
        // A pass whose face for the step has gone is refused too.
        let mut guard = ActionGuard::from_decl(decl()).unwrap();
        guard.pass.as_mut().unwrap().communications.clear();
        let err = guard.authorise(&cleared[0]).unwrap_err();
        assert!(err.to_string().contains("no drafted public face"), "{err}");
    }
}
