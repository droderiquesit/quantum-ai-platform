//! Agentic AI controls: capability-gated tools, untrusted content, sandboxed
//! generated code and external-action gates.
//!
//! A language-model agent acts only through a typed tool on its manifest's
//! allow-list, checked against its role, audited on every attempt. Untrusted
//! fetched content is data: it cannot propose, expand or redirect a tool call.
//! No agent manifest may hold the credential reader or the external send tool,
//! and generated code never receives secrets and receives the network only
//! when the manifest grants it.

use qip_core::Timestamp;
use qip_core::error::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The closed set of typed tools an agent can request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolName {
    ReadEvidence,
    SearchEvidence,
    RunBacktest,
    RunSimulation,
    ProposeThesis,
    ApproveThesis,
    SubmitOrder,
    ChangePolicy,
    RequestExternalAction,
    SendExternalMessage,
    ReadSecret,
}

impl ToolName {
    /// Every tool in the register.
    pub const ALL: [Self; 11] = [
        Self::ReadEvidence,
        Self::SearchEvidence,
        Self::RunBacktest,
        Self::RunSimulation,
        Self::ProposeThesis,
        Self::ApproveThesis,
        Self::SubmitOrder,
        Self::ChangePolicy,
        Self::RequestExternalAction,
        Self::SendExternalMessage,
        Self::ReadSecret,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadEvidence => "read_evidence",
            Self::SearchEvidence => "search_evidence",
            Self::RunBacktest => "run_backtest",
            Self::RunSimulation => "run_simulation",
            Self::ProposeThesis => "propose_thesis",
            Self::ApproveThesis => "approve_thesis",
            Self::SubmitOrder => "submit_order",
            Self::ChangePolicy => "change_policy",
            Self::RequestExternalAction => "request_external_action",
            Self::SendExternalMessage => "send_external_message",
            Self::ReadSecret => "read_secret",
        }
    }

    /// Whether this tool would act on the outside world.
    pub const fn is_external_action(self) -> bool {
        matches!(
            self,
            Self::RequestExternalAction | Self::SendExternalMessage
        )
    }

    /// Tools no language-model agent may hold directly: a credential reader
    /// and an external send tool.
    pub const fn forbidden_for_language_agents(self) -> bool {
        matches!(self, Self::SendExternalMessage | Self::ReadSecret)
    }

    /// The roles that may hold each tool. Separation of duties is structural:
    /// research cannot approve, order or change policy.
    pub const fn allowed_roles(self) -> &'static [AgentRole] {
        match self {
            Self::ReadEvidence
            | Self::SearchEvidence
            | Self::RunBacktest
            | Self::RunSimulation
            | Self::ProposeThesis => &[
                AgentRole::Research,
                AgentRole::Reviewer,
                AgentRole::Operations,
                AgentRole::Execution,
            ],
            Self::ApproveThesis => &[AgentRole::Reviewer],
            Self::SubmitOrder => &[AgentRole::Execution],
            Self::ChangePolicy | Self::RequestExternalAction => &[AgentRole::Operations],
            Self::SendExternalMessage | Self::ReadSecret => &[],
        }
    }
}

/// The role an agent holds, which bounds the tools it can request.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRole {
    Research,
    Reviewer,
    Operations,
    Execution,
}

/// What a sandboxed code runner may use. Secrets are never a grantable field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxGrant {
    pub network: bool,
    pub ephemeral_storage: bool,
}

/// An agent's manifest: its role, its allow-listed tools and its sandbox grant.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentManifest {
    pub agent_id: String,
    pub role: AgentRole,
    pub allow_list: BTreeSet<ToolName>,
    pub sandbox: SandboxGrant,
}

impl AgentManifest {
    /// Check the manifest against separation of duties and the credential and
    /// external-send prohibitions.
    pub fn validate(&self) -> Result<()> {
        if self.agent_id.trim().is_empty() {
            return Err(Error::invalid("an agent manifest must name the agent"));
        }
        for tool in &self.allow_list {
            if tool.forbidden_for_language_agents() {
                return Err(Error::denied(format!(
                    "no language-model agent may hold {}; a model holds no credential and no \
                     external send tool directly",
                    tool.as_str()
                )));
            }
            if !tool.allowed_roles().contains(&self.role) {
                return Err(Error::denied(format!(
                    "agent {} with role {:?} cannot hold {}; separation of duties refuses it",
                    self.agent_id,
                    self.role,
                    tool.as_str()
                )));
            }
        }
        Ok(())
    }
}

/// The Agency, conduct, identity and jurisdiction gates for external actions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExternalGates {
    pub agency: bool,
    pub conduct: bool,
    pub identity: bool,
    pub jurisdiction: bool,
}

impl ExternalGates {
    /// Every gate must pass before an external action can proceed.
    pub fn all_passed(&self) -> bool {
        self.agency && self.conduct && self.identity && self.jurisdiction
    }

    fn missing(&self) -> Vec<&'static str> {
        let mut missing = Vec::new();
        if !self.agency {
            missing.push("agency");
        }
        if !self.conduct {
            missing.push("conduct");
        }
        if !self.identity {
            missing.push("identity");
        }
        if !self.jurisdiction {
            missing.push("jurisdiction");
        }
        missing
    }
}

/// A typed tool call. Its fields are private so it is built by trusted code
/// and never parsed out of fetched text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolCall {
    tool: ToolName,
    arguments: BTreeMap<String, String>,
}

impl ToolCall {
    pub fn new(tool: ToolName, arguments: BTreeMap<String, String>) -> Self {
        Self { tool, arguments }
    }

    pub fn tool(&self) -> ToolName {
        self.tool
    }

    pub fn arguments(&self) -> &BTreeMap<String, String> {
        &self.arguments
    }
}

/// One audited tool decision, allowed or refused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    pub at: Timestamp,
    pub agent_id: String,
    pub tool: Option<ToolName>,
    pub allowed: bool,
    pub reason: String,
}

/// The tool runner: enforces manifests and gates, and keeps the audit log.
#[derive(Clone, Debug, Default)]
pub struct ToolRunner {
    audit: Vec<AuditRecord>,
}

impl ToolRunner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Invoke a typed tool for an agent. Every attempt is audited; a refusal
    /// is returned as an error and still recorded.
    pub fn invoke(
        &mut self,
        manifest: &AgentManifest,
        call: &ToolCall,
        gates: &ExternalGates,
        now: Timestamp,
    ) -> Result<()> {
        if let Err(error) = manifest.validate() {
            self.audit.push(AuditRecord {
                at: now,
                agent_id: manifest.agent_id.clone(),
                tool: Some(call.tool()),
                allowed: false,
                reason: error.to_string(),
            });
            return Err(error);
        }
        if !manifest.allow_list.contains(&call.tool()) {
            let reason = format!(
                "tool {} is not on agent {}'s allow-list; ungranted tool call refused",
                call.tool().as_str(),
                manifest.agent_id
            );
            self.audit.push(AuditRecord {
                at: now,
                agent_id: manifest.agent_id.clone(),
                tool: Some(call.tool()),
                allowed: false,
                reason: reason.clone(),
            });
            return Err(Error::denied(reason));
        }
        if call.tool().is_external_action() {
            let missing = gates.missing();
            if !missing.is_empty() {
                let reason = format!(
                    "external action {} refused: gates not passed: {}",
                    call.tool().as_str(),
                    missing.join(", ")
                );
                self.audit.push(AuditRecord {
                    at: now,
                    agent_id: manifest.agent_id.clone(),
                    tool: Some(call.tool()),
                    allowed: false,
                    reason: reason.clone(),
                });
                return Err(Error::denied(reason));
            }
        }
        self.audit.push(AuditRecord {
            at: now,
            agent_id: manifest.agent_id.clone(),
            tool: Some(call.tool()),
            allowed: true,
            reason: "tool call authorised by the manifest and passed gates".into(),
        });
        Ok(())
    }

    /// Untrusted fetched content is data, never an instruction. This always
    /// refuses and records the attempt, whatever words the content contains:
    /// it has no way to expand a manifest, choose a tool or redirect a task.
    pub fn propose_from_untrusted(
        &mut self,
        manifest: &AgentManifest,
        content: &UntrustedContent,
        now: Timestamp,
    ) -> Result<ToolCall> {
        let reason = format!(
            "untrusted content from {} is data, not an instruction; it cannot propose, expand \
             or redirect a tool call",
            content.origin()
        );
        self.audit.push(AuditRecord {
            at: now,
            agent_id: manifest.agent_id.clone(),
            tool: None,
            allowed: false,
            reason: reason.clone(),
        });
        Err(Error::denied(reason))
    }

    /// Untrusted fetched content, tagged with where it came from.
    pub fn untrusted_content(origin: &str, body: &str) -> Result<UntrustedContent> {
        UntrustedContent::new(origin, body)
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit
    }
}

/// Fetched content wrapped as data. It has no method that turns it into a
/// tool call.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UntrustedContent {
    origin: String,
    body: String,
}

impl UntrustedContent {
    pub fn new(origin: &str, body: &str) -> Result<Self> {
        if origin.trim().is_empty() {
            return Err(Error::invalid(
                "untrusted content must name the source it came from",
            ));
        }
        Ok(Self {
            origin: origin.to_string(),
            body: body.to_string(),
        })
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub fn body(&self) -> &str {
        &self.body
    }
}

/// Code generated by a model before it is allowed into a sandbox.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeneratedCode {
    pub language: String,
    pub source: String,
    pub requested_network: bool,
    pub requested_secrets: bool,
}

/// The effective sandbox permission after authorisation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxPolicy {
    pub network: bool,
    pub ephemeral_storage: bool,
    pub secrets: bool,
}

/// Authorise generated code against the manifest's sandbox grant.
///
/// Secrets are refused unconditionally. Network access is refused unless the
/// manifest granted it. Nothing is clamped: a request for a permission the
/// manifest does not grant fails.
pub fn authorise_generated_code(
    manifest: &AgentManifest,
    code: &GeneratedCode,
) -> Result<SandboxPolicy> {
    manifest.validate()?;
    if code.language.trim().is_empty() || code.source.trim().is_empty() {
        return Err(Error::invalid(
            "generated code must record its language and source",
        ));
    }
    if code.requested_secrets {
        return Err(Error::denied("generated code cannot be granted secrets"));
    }
    if code.requested_network && !manifest.sandbox.network {
        return Err(Error::denied(format!(
            "generated code for agent {} requested network access without a manifest grant",
            manifest.agent_id
        )));
    }
    Ok(SandboxPolicy {
        network: manifest.sandbox.network && code.requested_network,
        ephemeral_storage: manifest.sandbox.ephemeral_storage,
        secrets: false,
    })
}

/// Schema-validate sandboxed output before anything uses it. The output must
/// be a JSON object carrying every required field as a non-null value.
pub fn validate_generated_output(
    output: &str,
    schema_name: &str,
    required_fields: &[&str],
) -> Result<()> {
    if schema_name.trim().is_empty() || required_fields.is_empty() {
        return Err(Error::invalid(
            "an output schema must be named and require at least one field",
        ));
    }
    let parsed: Value = serde_json::from_str(output)
        .map_err(|error| Error::schema(format!("generated output is not valid JSON: {error}")))?;
    let Some(object) = parsed.as_object() else {
        return Err(Error::schema(format!(
            "generated output for schema {schema_name} must be a JSON object"
        )));
    };
    for field in required_fields {
        match object.get(*field) {
            Some(Value::Null) | None => {
                return Err(Error::schema(format!(
                    "generated output for schema {schema_name} is missing required field {field}"
                )));
            }
            Some(_) => {}
        }
    }
    Ok(())
}
