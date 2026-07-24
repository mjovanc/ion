use serde::{Deserialize, Serialize};
use std::fmt::{Display, Formatter};
use uuid::Uuid;

pub const CURRENT_PROTOCOL_VERSION: ProtocolVersion = ProtocolVersion(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProtocolVersion(pub u16);

impl Default for ProtocolVersion {
    fn default() -> Self {
        CURRENT_PROTOCOL_VERSION
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrivacyBoundary {
    DeviceOnly,
    WebAllowed,
    HybridModels,
    RemotePreferred,
}

impl PrivacyBoundary {
    pub const fn label(self) -> &'static str {
        match self {
            Self::DeviceOnly => "device only",
            Self::WebAllowed => "web allowed",
            Self::HybridModels => "hybrid models",
            Self::RemotePreferred => "remote preferred",
        }
    }
}

impl Default for PrivacyBoundary {
    fn default() -> Self {
        Self::DeviceOnly
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QualityEffort {
    Fast,
    Balanced,
    Thorough,
    Custom,
}

impl QualityEffort {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fast => "fast",
            Self::Balanced => "balanced",
            Self::Thorough => "thorough",
            Self::Custom => "custom",
        }
    }
}

impl Default for QualityEffort {
    fn default() -> Self {
        Self::Balanced
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityLimits {
    pub max_wall_clock_ms: u64,
    pub max_local_inference_calls: u32,
    pub max_remote_calls: u32,
    pub max_searches: u32,
    pub max_fetched_pages: u32,
    pub max_context_tokens: u32,
    pub verification_required: bool,
}

impl QualityLimits {
    pub const fn for_effort(effort: QualityEffort) -> Self {
        match effort {
            QualityEffort::Fast => Self {
                max_wall_clock_ms: 15_000,
                max_local_inference_calls: 1,
                max_remote_calls: 0,
                max_searches: 0,
                max_fetched_pages: 0,
                max_context_tokens: 4_096,
                verification_required: false,
            },
            QualityEffort::Balanced | QualityEffort::Custom => Self {
                max_wall_clock_ms: 60_000,
                max_local_inference_calls: 2,
                max_remote_calls: 0,
                max_searches: 2,
                max_fetched_pages: 4,
                max_context_tokens: 8_192,
                verification_required: true,
            },
            QualityEffort::Thorough => Self {
                max_wall_clock_ms: 180_000,
                max_local_inference_calls: 4,
                max_remote_calls: 0,
                max_searches: 6,
                max_fetched_pages: 12,
                max_context_tokens: 16_384,
                verification_required: true,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QualityPolicy {
    pub privacy_boundary: PrivacyBoundary,
    pub effort: QualityEffort,
    pub limits: QualityLimits,
}

impl QualityPolicy {
    pub const fn for_effort(privacy_boundary: PrivacyBoundary, effort: QualityEffort) -> Self {
        Self {
            privacy_boundary,
            effort,
            limits: QualityLimits::for_effort(effort),
        }
    }
}

impl Default for QualityPolicy {
    fn default() -> Self {
        Self::for_effort(PrivacyBoundary::DeviceOnly, QualityEffort::Balanced)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(Uuid);

impl RunId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Display for RunId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&self.0, formatter)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderLocality {
    Local,
    Remote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutboundOperationKind {
    Model,
    Search,
    Fetch,
    Update,
    Extension,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserRequest {
    pub protocol_version: ProtocolVersion,
    pub prompt: String,
}

impl UserRequest {
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            prompt: prompt.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartScaffoldRunRequest {
    pub request: UserRequest,
    pub policy: QualityPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartScaffoldRunResponse {
    pub run_id: RunId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelScaffoldRunResponse {
    pub cancelled: bool,
    pub run_id: Option<RunId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStep {
    CheckPolicy,
    ProduceScaffoldResponse,
}

impl RunStep {
    pub const fn label(self) -> &'static str {
        match self {
            Self::CheckPolicy => "check outbound policy",
            Self::ProduceScaffoldResponse => "produce deterministic scaffold response",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunPlan {
    protocol_version: ProtocolVersion,
    run_id: RunId,
    privacy_boundary: PrivacyBoundary,
    quality_effort: QualityEffort,
    steps: Vec<RunStep>,
}

impl RunPlan {
    pub fn scaffold(run_id: RunId, policy: &QualityPolicy) -> Self {
        Self {
            protocol_version: CURRENT_PROTOCOL_VERSION,
            run_id,
            privacy_boundary: policy.privacy_boundary,
            quality_effort: policy.effort,
            steps: vec![RunStep::CheckPolicy, RunStep::ProduceScaffoldResponse],
        }
    }

    pub const fn protocol_version(&self) -> ProtocolVersion {
        self.protocol_version
    }

    pub const fn run_id(&self) -> &RunId {
        &self.run_id
    }

    pub const fn privacy_boundary(&self) -> PrivacyBoundary {
        self.privacy_boundary
    }

    pub const fn quality_effort(&self) -> QualityEffort {
        self.quality_effort
    }

    pub fn steps(&self) -> &[RunStep] {
        &self.steps
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyCheckOutcome {
    NoOutboundOperationRequested,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyCheckSummary {
    pub privacy_boundary: PrivacyBoundary,
    pub outbound_operations_allowed: bool,
    pub outcome: PolicyCheckOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseKind {
    DeterministicScaffold,
}

impl ResponseKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::DeterministicScaffold => "scaffold response · deterministic",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScaffoldResponse {
    pub kind: ResponseKind,
    pub content: String,
}

impl ScaffoldResponse {
    pub fn deterministic() -> Self {
        Self {
            kind: ResponseKind::DeterministicScaffold,
            content: "This is the Milestone 0 deterministic scaffold response. cog created a typed run plan and emitted its execution events. No model, provider, search, network, filesystem, shell, browser automation, storage, telemetry, or inference operation was used.".to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSummary {
    pub protocol_version: ProtocolVersion,
    pub run_id: RunId,
    pub status: RunStatus,
    pub completed_steps: u8,
    pub response: Option<ScaffoldResponse>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunEventKind {
    RunStarted,
    PlanCreated,
    PolicyChecked,
    ScaffoldResponseProduced,
    RunCompleted,
    RunCancelled,
    RunFailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RunEvent {
    RunStarted {
        protocol_version: ProtocolVersion,
        run_id: RunId,
        privacy_boundary: PrivacyBoundary,
        quality_effort: QualityEffort,
    },
    PlanCreated {
        protocol_version: ProtocolVersion,
        run_id: RunId,
        plan: RunPlan,
    },
    PolicyChecked {
        protocol_version: ProtocolVersion,
        run_id: RunId,
        summary: PolicyCheckSummary,
    },
    ScaffoldResponseProduced {
        protocol_version: ProtocolVersion,
        run_id: RunId,
        response: ScaffoldResponse,
    },
    RunCompleted {
        protocol_version: ProtocolVersion,
        summary: RunSummary,
    },
    RunCancelled {
        protocol_version: ProtocolVersion,
        summary: RunSummary,
    },
    RunFailed {
        protocol_version: ProtocolVersion,
        run_id: RunId,
        error: ApplicationError,
    },
}

impl RunEvent {
    pub const fn kind(&self) -> RunEventKind {
        match self {
            Self::RunStarted { .. } => RunEventKind::RunStarted,
            Self::PlanCreated { .. } => RunEventKind::PlanCreated,
            Self::PolicyChecked { .. } => RunEventKind::PolicyChecked,
            Self::ScaffoldResponseProduced { .. } => RunEventKind::ScaffoldResponseProduced,
            Self::RunCompleted { .. } => RunEventKind::RunCompleted,
            Self::RunCancelled { .. } => RunEventKind::RunCancelled,
            Self::RunFailed { .. } => RunEventKind::RunFailed,
        }
    }

    pub fn run_id(&self) -> &RunId {
        match self {
            Self::RunStarted { run_id, .. }
            | Self::PlanCreated { run_id, .. }
            | Self::PolicyChecked { run_id, .. }
            | Self::ScaffoldResponseProduced { run_id, .. }
            | Self::RunFailed { run_id, .. } => run_id,
            Self::RunCompleted { summary, .. } | Self::RunCancelled { summary, .. } => {
                &summary.run_id
            }
        }
    }

    pub const fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::RunCompleted { .. } | Self::RunCancelled { .. } | Self::RunFailed { .. }
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ApplicationError {
    #[error("the request cannot be run: {message}")]
    InvalidRequest { message: String },
    #[error("protocol version {received:?} is unsupported")]
    UnsupportedProtocol { received: ProtocolVersion },
    #[error("outbound {operation:?} is denied under {privacy_boundary:?}")]
    OutboundDenied {
        operation: OutboundOperationKind,
        privacy_boundary: PrivacyBoundary,
    },
    #[error("a scaffold run is already active")]
    RunAlreadyActive,
    #[error("the run was cancelled")]
    Cancelled { run_id: RunId },
    #[error("{component} is unavailable")]
    Unavailable { component: String },
    #[error("an internal application error occurred")]
    Internal { safe_message: String },
}

pub type AppResult<T> = Result<T, ApplicationError>;
